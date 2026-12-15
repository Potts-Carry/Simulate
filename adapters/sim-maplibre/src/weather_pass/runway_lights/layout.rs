//! FAA AC 150/5340-30J / ICAO Annex 14 physical spacing, zoning, and optical
//! beam patterns for runway edge, threshold/end, RCLL, TDZL, ALS, and REIL lights.

use glam::DVec3;
use sim_scenery::{ApproachLightSystem, LandingRunwayGeometry, RunwayEdgeLightIntensity};

use super::{
    GpuRunwayLight, RunwayEnuFrame,
    fixture::{AMBER, Fixture, GREEN, RED, STROBE, WHITE, push_light},
    smoothstep,
};

/// Maximum FAA/ICAO runway edge light longitudinal spacing (`200 ft ≈ 60 m`).
pub(crate) const MAX_EDGE_SPACING_M: f64 = 60.0;
/// Standard RCLL centerline spacing (`50 ft ≈ 15 m`).
pub(crate) const RCLL_SPACING_M: f64 = 15.0;
/// Standard TDZL longitudinal barrette spacing (`100 ft ≈ 30 m`).
pub(crate) const TDZL_SPACING_M: f64 = 30.0;

/// Directional horizontal beam attenuation facing `beam_dir` (`full_deg` flat top, `cut_deg` zero).
fn directional_beam(light_enu: DVec3, beam_dir: DVec3, full_deg: f64, cut_deg: f64) -> f64 {
    let to_obs = -light_enu;
    let along = to_obs.dot(beam_dir);
    if along <= 0.1 {
        return 0.0;
    }
    let horiz = DVec3::new(to_obs.x, to_obs.y, 0.0).length().max(0.1);
    let cos_az = (along / horiz).clamp(-1.0, 1.0);
    let az_deg = cos_az.acos().to_degrees();
    if az_deg >= cut_deg {
        return 0.0;
    }
    let az_wt = 1.0 - smoothstep(full_deg, cut_deg, az_deg);
    let elev_deg = to_obs.z.atan2(horiz).to_degrees();
    if elev_deg < -2.0 {
        return 0.0;
    }
    let elev_wt = 1.0 - smoothstep(25.0, 50.0, elev_deg);
    az_wt * elev_wt
}

/// Intensity class scaling for `HIRL` / `MIRL` / `LIRL` / `NSTD`.
fn edge_class_scale(kind: RunwayEdgeLightIntensity) -> f64 {
    match kind {
        RunwayEdgeLightIntensity::High => 1.00,
        RunwayEdgeLightIntensity::Medium => 0.62,
        RunwayEdgeLightIntensity::Low => 0.32,
        RunwayEdgeLightIntensity::NonStandard => 0.48,
        RunwayEdgeLightIntensity::None => 0.0,
    }
}

/// Emits HIRL/MIRL/LIRL edge lights spaced `<= 60 m` with far-end amber caution zone
/// (`min(600 m, landing_len / 2)`) and red/white displaced-threshold lead-in.
pub(crate) fn emit_edge_lights(
    frame: &RunwayEnuFrame,
    rwy: &LandingRunwayGeometry,
    level: f64,
    out: &mut Vec<GpuRunwayLight>,
) {
    let scale = edge_class_scale(rwy.edge_lights);
    if scale <= 0.0 {
        return;
    }
    let spans = (frame.full_length_m / MAX_EDGE_SPACING_M).ceil().max(2.0) as u32;
    let step = frame.full_length_m / f64::from(spans);
    let caution_len = 600.0_f64.min(frame.landing_length_m * 0.5);
    let caution_start_s = frame.full_length_m - caution_len;
    let reverse_caution = 600.0_f64.min((frame.full_length_m - frame.reciprocal_displaced_m) * 0.5);
    let lat_offset = frame.half_w + 2.0;
    let aperture = match rwy.edge_lights {
        RunwayEdgeLightIntensity::High => 0.25,
        RunwayEdgeLightIntensity::Low => 0.18,
        _ => 0.21,
    };
    let edge = Fixture::new(aperture, 0.0, step as f32);

    for idx in 0..=spans {
        let s = f64::from(idx) * step;
        for &side in &[-1.0_f64, 1.0_f64] {
            let pos = frame.point_from_start(s, side * lat_offset, 0.45);
            let facing_primary_approach = (-pos).dot(frame.approach_dir) >= 0.0;
            let before_threshold = if facing_primary_approach {
                s < frame.displaced_m - 1.0
            } else {
                s > frame.full_length_m - frame.reciprocal_displaced_m + 1.0
            };
            let caution = if facing_primary_approach {
                s >= caution_start_s
            } else {
                s <= reverse_caution
            };
            let color = if before_threshold {
                RED
            } else if caution {
                AMBER
            } else {
                WHITE
            };
            push_light(out, pos, edge, color, level * scale);
        }
    }
}

/// Emits bidirectional green/red landing threshold and far runway end bars.
pub(crate) fn emit_threshold_and_end_bars(
    frame: &RunwayEnuFrame,
    class: RunwayEdgeLightIntensity,
    level: f64,
    out: &mut Vec<GpuRunwayLight>,
) {
    let lamps = ((frame.width_m / 3.5).round() as u32).clamp(6, 16);
    let span = frame.half_w + 1.5;
    let pitch = 2.0 * span / f64::from(lamps.saturating_sub(1));
    let bar = Fixture::new(0.23, pitch as f32, 0.0);
    let intensity = level * edge_class_scale(class);
    let length = frame.full_length_m;
    // Displacing a landing threshold moves its green face, while the red
    // stop lights still mark the physical end seen on the opposite rollout.
    for (s, dir, color, gain) in [
        (frame.displaced_m, frame.approach_dir, GREEN, 1.15),
        (length, frame.approach_dir, RED, 1.10),
        (
            length - frame.reciprocal_displaced_m,
            frame.fwd_h,
            GREEN,
            1.15,
        ),
        (0.0, frame.fwd_h, RED, 1.10),
    ] {
        for i in 0..lamps {
            let lat = -span + f64::from(i) * pitch;
            let pos = frame.point_from_start(s, lat, 0.55);
            let beam = directional_beam(pos, dir, 55.0, 72.0);
            if beam > 1e-4 {
                push_light(out, pos, bar, color, intensity * gain * beam);
            }
        }
    }
}

/// Emits Runway Centerline Lights (`RCLL`) every `15 m` with FAA/ICAO color zones:
/// white → alternating red/white (last `900..300 m`) → solid red (final `300 m`).
pub(crate) fn emit_centerline_lights(
    frame: &RunwayEnuFrame,
    level: f64,
    out: &mut Vec<GpuRunwayLight>,
) {
    let fixture = Fixture::new(0.18, 0.0, RCLL_SPACING_M as f32);
    let usable = frame.landing_length_m;
    let red_zone = 300.0_f64.min(usable * 0.25);
    let alt_zone = if usable >= 1_800.0 {
        900.0
    } else {
        (usable * 0.5).max(red_zone)
    };
    let count = ((usable - RCLL_SPACING_M) / RCLL_SPACING_M)
        .floor()
        .max(0.0) as u32;
    for idx in 1..=count {
        let s_thr = f64::from(idx) * RCLL_SPACING_M;
        let rem = usable - s_thr;
        let pos = frame.point_from_threshold(s_thr, 0.0, 0.14);
        let beam = directional_beam(pos, frame.approach_dir, 20.0, 32.0);
        if beam <= 1e-4 {
            continue;
        }
        let color = if rem <= red_zone || (rem <= alt_zone && idx % 2 == 1) {
            RED
        } else {
            WHITE
        };
        push_light(out, pos, fixture, color, level * 0.58 * beam);
    }
}

/// Emits Touchdown Zone Lights (`TDZL`) every `30 m` over the first `min(900 m, len / 2)`.
pub(crate) fn emit_tdz_lights(frame: &RunwayEnuFrame, level: f64, out: &mut Vec<GpuRunwayLight>) {
    let extent = 900.0_f64.min(frame.landing_length_m * 0.5);
    let rows = (extent / TDZL_SPACING_M).floor().max(0.0) as u32;
    let inner_lat = (frame.half_w * 0.42).clamp(5.0, 9.0);
    let lamp_gap = 1.5;
    let fixture = Fixture::new(0.18, lamp_gap as f32, TDZL_SPACING_M as f32);

    for row in 1..=rows {
        let s_thr = f64::from(row) * TDZL_SPACING_M;
        for &side in &[-1.0_f64, 1.0_f64] {
            for k in 0..3_u8 {
                let lat = side * (inner_lat + f64::from(k) * lamp_gap);
                if lat.abs() >= frame.half_w - 1.5 {
                    continue;
                }
                let pos = frame.point_from_threshold(s_thr, lat, 0.14);
                let beam = directional_beam(pos, frame.approach_dir, 20.0, 32.0);
                if beam > 1e-4 {
                    push_light(out, pos, fixture, WHITE, level * 0.47 * beam);
                }
            }
        }
    }
}

/// Emits Approach Lighting System (`ALSF2`, `ALSF1`, `MALSR`, `MALSF`, `MALS`,
/// `SSALR`, `SSALF`, `SSALS`, `ODALS`, `SALS`, `SALSF`, `Other`).
pub(crate) fn emit_approach_lights(
    frame: &RunwayEnuFrame,
    als: ApproachLightSystem,
    steady_level: f64,
    flasher_level: f64,
    sim_time_s: f64,
    out: &mut Vec<GpuRunwayLight>,
) {
    match als {
        ApproachLightSystem::None => {}
        ApproachLightSystem::Alsf2 => {
            emit_alsf(frame, true, steady_level, flasher_level, sim_time_s, out);
        }
        ApproachLightSystem::Alsf1 => {
            emit_alsf(frame, false, steady_level, flasher_level, sim_time_s, out);
        }
        ApproachLightSystem::Malsr | ApproachLightSystem::Ssalr => {
            emit_mals_family(
                frame,
                true,
                true,
                steady_level,
                flasher_level,
                sim_time_s,
                out,
            );
        }
        ApproachLightSystem::Malsf | ApproachLightSystem::Ssalf | ApproachLightSystem::Salsf => {
            emit_mals_family(
                frame,
                false,
                true,
                steady_level,
                flasher_level,
                sim_time_s,
                out,
            );
        }
        ApproachLightSystem::Mals
        | ApproachLightSystem::Ssals
        | ApproachLightSystem::Sals
        | ApproachLightSystem::Other => {
            emit_mals_family(frame, false, false, steady_level, 0.0, sim_time_s, out);
        }
        ApproachLightSystem::Odals => {
            emit_odals(frame, steady_level.max(flasher_level), sim_time_s, out);
        }
    }
}

fn emit_alsf(
    frame: &RunwayEnuFrame,
    is_alsf2: bool,
    steady: f64,
    flasher: f64,
    sim_time_s: f64,
    out: &mut Vec<GpuRunwayLight>,
) {
    if steady > 0.0 {
        // 2,400 ft (720 m) centerline 5-light white barrettes every 30 m (100 ft)
        // ALSF-1 terminates in red. Superimposing white bars here turns them pink.
        let first = if is_alsf2 { 1 } else { 3 };
        for st in first..=24_u32 {
            let s = -30.0 * f64::from(st);
            emit_barrette(frame, (s, 0.0), 5, (1.4, 30.0), WHITE, steady * 1.10, out);
        }
        // 1,000 ft (-300 m) white decision crossbar
        for &side in &[-1.0_f64, 1.0_f64] {
            for k in 1..=8_u32 {
                let lat = side * (2.8 + f64::from(k) * 1.5);
                emit_als_lamp(frame, -300.0, lat, WHITE, steady * 1.12, (1.5, 0.0), out);
            }
        }
        if is_alsf2 {
            // 500 ft (-150 m) crossbar + red side-row barrettes (-30..-270 m)
            for &side in &[-1.0_f64, 1.0_f64] {
                for k in 1..=4_u32 {
                    let lat = side * (2.8 + f64::from(k) * 1.35);
                    emit_als_lamp(frame, -150.0, lat, WHITE, steady * 1.08, (1.35, 0.0), out);
                }
                for st in 1..=9_u32 {
                    let s = -30.0 * f64::from(st);
                    emit_barrette(
                        frame,
                        (s, side * 11.0),
                        3,
                        (1.4, 30.0),
                        RED,
                        steady * 1.08,
                        out,
                    );
                }
            }
        } else {
            // ALSF-1: red terminating bar (-60 m) + red wing bars (-30 m)
            emit_barrette(frame, (-60.0, 0.0), 11, (1.5, 0.0), RED, steady * 1.10, out);
            for &side in &[-1.0_f64, 1.0_f64] {
                emit_barrette(
                    frame,
                    (-30.0, side * 12.0),
                    3,
                    (1.6, 0.0),
                    RED,
                    steady * 1.10,
                    out,
                );
            }
        }
    }
    if flasher > 0.0 {
        emit_sequenced_rabbit(frame, -300.0, -30.0, 15, flasher, sim_time_s, out);
    }
}

fn emit_mals_family(
    frame: &RunwayEnuFrame,
    has_rail: bool,
    has_flashers: bool,
    steady: f64,
    flasher: f64,
    sim_time_s: f64,
    out: &mut Vec<GpuRunwayLight>,
) {
    if steady > 0.0 {
        // 1,400 ft (420 m) steady centerline 5-light barrettes every 60 m (200 ft)
        for st in 1..=7_u32 {
            let s = -60.0 * f64::from(st);
            emit_barrette(frame, (s, 0.0), 5, (1.5, 60.0), WHITE, steady * 0.80, out);
        }
        // 1,000 ft (-300 m) crossbar wing bars
        for &side in &[-1.0_f64, 1.0_f64] {
            emit_barrette(
                frame,
                (-300.0, side * 9.0),
                5,
                (1.5, 0.0),
                WHITE,
                steady * 0.80,
                out,
            );
        }
    }
    if has_flashers && flasher > 0.0 {
        if has_rail {
            // 1,000 ft RAIL: 5 sequenced flashers from -480 m to -720 m
            emit_sequenced_rabbit(frame, -480.0, -60.0, 5, flasher, sim_time_s, out);
        } else {
            // MALSF/SSALF/SALSF: 3 sequenced flashers at outer stations (-300..-420 m)
            emit_sequenced_rabbit(frame, -300.0, -60.0, 3, flasher, sim_time_s, out);
        }
    }
}

fn emit_odals(frame: &RunwayEnuFrame, level: f64, sim_time_s: f64, out: &mut Vec<GpuRunwayLight>) {
    if level <= 0.0 {
        return;
    }
    // 5 omnidirectional centerline strobes (-90..-450 m) + 2 threshold wing strobes at s=0
    let phase = (1.0 - (sim_time_s * 2.0).fract()) * 6.0;
    for idx in 0..5_u32 {
        let s = -90.0 * f64::from(idx + 1);
        let pos = frame.point_from_threshold(s, 0.0, 1.1);
        let step_idx = f64::from(idx + 1);
        let flash = (-((step_idx - phase).powi(2)) * 2.3).exp();
        let inten = level * 3.2 * flash;
        push_light(out, pos, Fixture::FLASHER, STROBE, inten);
    }
    let wing_flash = (-(phase.powi(2)) * 2.3).exp();
    let wing_inten = level * 3.2 * wing_flash;
    for &side in &[-1.0_f64, 1.0_f64] {
        let pos = frame.point_from_threshold(0.0, side * (frame.half_w + 12.0), 1.0);
        push_light(out, pos, Fixture::FLASHER, STROBE, wing_inten);
    }
}

fn emit_barrette(
    frame: &RunwayEnuFrame,
    (s_thr, center_lat): (f64, f64),
    lamps: u32,
    pitch: (f64, f64),
    color: [f64; 3],
    level: f64,
    out: &mut Vec<GpuRunwayLight>,
) {
    let half = 0.5 * f64::from(lamps.saturating_sub(1));
    for i in 0..lamps {
        let lat = center_lat + (f64::from(i) - half) * pitch.0;
        emit_als_lamp(frame, s_thr, lat, color, level, pitch, out);
    }
}

fn emit_als_lamp(
    frame: &RunwayEnuFrame,
    s_thr: f64,
    lat: f64,
    color: [f64; 3],
    level: f64,
    (across, along): (f64, f64),
    out: &mut Vec<GpuRunwayLight>,
) {
    let pos = frame.point_from_threshold(s_thr, lat, 0.95);
    let beam = directional_beam(pos, frame.approach_dir, 25.0, 38.0);
    if beam > 1e-4 {
        let lamp = Fixture::new(0.26, across as f32, along as f32);
        push_light(out, pos, lamp, color, level * beam);
    }
}

fn emit_sequenced_rabbit(
    frame: &RunwayEnuFrame,
    start_s: f64,
    step_s: f64,
    count: u32,
    level: f64,
    sim_time_s: f64,
    out: &mut Vec<GpuRunwayLight>,
) {
    let span = f64::from(count.saturating_sub(1).max(1));
    // Flashes race inward from outermost (idx = count-1) toward threshold (idx = 0) at 2 Hz.
    let phase = (1.0 - (sim_time_s * 2.0).fract()) * span;
    for idx in 0..count {
        let s = start_s + f64::from(idx) * step_s;
        let pos = frame.point_from_threshold(s, 0.0, 1.25);
        let beam = directional_beam(pos, frame.approach_dir, 25.0, 38.0);
        if beam <= 1e-4 {
            continue;
        }
        let flash = (-((f64::from(idx) - phase).powi(2)) * 3.5).exp();
        if flash <= 0.02 {
            continue;
        }
        push_light(
            out,
            pos,
            Fixture::FLASHER,
            STROBE,
            level * 3.6 * flash * beam,
        );
    }
}

/// Emits synchronized 2 Hz high-intensity white Runway End Identifier Lights (`REIL`).
pub(crate) fn emit_reil(
    frame: &RunwayEnuFrame,
    primary_end: bool,
    level: f64,
    sim_time_s: f64,
    out: &mut Vec<GpuRunwayLight>,
) {
    // 2 Hz synchronized xenon strobe pulse (~16% duty cycle)
    let frac = (sim_time_s * 2.0).fract();
    let flash = if frac < 0.16 {
        1.0 - (frac / 0.16).powi(2) * 0.45
    } else {
        0.0
    };
    if flash <= 0.01 {
        return;
    }
    let beam_dir = if primary_end {
        frame.approach_dir
    } else {
        frame.fwd_h
    };
    let lat_offset = frame.half_w + 12.0;
    for &side in &[-1.0_f64, 1.0_f64] {
        let pos = if primary_end {
            frame.point_from_threshold(0.0, side * lat_offset, 0.85)
        } else {
            let s = frame.full_length_m - frame.reciprocal_displaced_m;
            frame.point_from_start(s, side * lat_offset, 0.85)
        };
        let beam = directional_beam(pos, beam_dir, 30.0, 45.0);
        if beam > 1e-4 {
            push_light(
                out,
                pos,
                Fixture::FLASHER,
                STROBE,
                level * 3.3 * flash * beam,
            );
        }
    }
}
