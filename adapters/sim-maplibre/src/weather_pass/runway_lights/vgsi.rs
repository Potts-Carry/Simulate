//! FAA AIM 2-1-2 / FAA AC 150/5340-30J / ICAO Annex 14 §5.3.5 VGSI optics and
//! layout for 4-light PAPI (`P4L`/`P4R`), 2-light APAPI (`P2L`/`P2R`), 2-/3-bar
//! VASI, Tri-Color, and Pulsating indicators.

use glam::DVec3;
use sim_scenery::{LandingRunwayGeometry, VgsiSide, VgsiSystem};

use super::{GpuRunwayLight, RunwayEnuFrame, push_light, smoothstep};

/// ICAO Annex 14 §5.3.5.32 red/white transition half-width (`0.025°`, total `0.05° = 3'`).
pub(crate) const VGSI_TRANSITION_HALF_DEG: f64 = 0.025;
/// Aviation red emission linear RGB for VGSI lenses.
pub(crate) const VGSI_RED: [f64; 3] = [1.00, 0.09, 0.05];
/// Aviation white emission linear RGB for VGSI lenses.
pub(crate) const VGSI_WHITE: [f64; 3] = [1.00, 0.98, 0.92];
/// Aviation amber emission linear RGB for Tri-Color high indication.
const VGSI_AMBER: [f64; 3] = [1.00, 0.66, 0.08];
/// Aviation green emission linear RGB for Tri-Color on-glideslope indication.
const VGSI_GREEN: [f64; 3] = [0.10, 1.00, 0.36];

/// Optical evaluation result for a single VGSI lamp housing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct VgsiUnitSample {
    /// Axial elevation angle above the lamp's horizontal optical axis, degrees.
    pub(crate) elevation_deg: f64,
    /// Fractional white color blend (`0.0` = pure red, `1.0` = pure white).
    pub(crate) white_fraction: f64,
    /// Effective beam visibility weight (`0.0..=1.0`, incorporating azimuth & range rolloff).
    pub(crate) beam_weight: f64,
}

/// Evaluates unidirectional VGSI visibility, azimuth sector cutoff, axial elevation angle,
/// `≤ 0.05°` sharp transition, and day/night visual range attenuation for one lamp unit.
#[must_use]
pub(crate) fn eval_vgsi_unit(
    light_enu: DVec3,
    approach_dir: DVec3,
    right_dir: DVec3,
    cutoff_deg: f64,
    az_sector_deg: [u8; 2],
    night_factor: f64,
) -> Option<VgsiUnitSample> {
    let to_obs = -light_enu;
    let along = to_obs.dot(approach_dir);
    // Strictly invisible abeam, behind, after overflight, or from reciprocal approach.
    if along <= 0.5 {
        return None;
    }
    let lateral = to_obs.dot(right_dir);
    let az_deg = lateral.atan2(along).to_degrees();
    let az_weight = azimuth_weight(az_deg, az_sector_deg);
    if az_weight <= 1e-4 {
        return None;
    }
    // Axial elevation angle along optical axis (NOT unsigned radial length(xy)).
    let elev_deg = to_obs.z.atan2(along).to_degrees();
    if elev_deg <= 0.0 || elev_deg >= 25.0 {
        return None;
    }
    let vert_fade = 1.0 - smoothstep(18.0, 25.0, elev_deg);
    let range_weight = day_night_range_weight(to_obs.length(), night_factor);
    let beam_weight = az_weight * vert_fade * range_weight;
    if beam_weight <= 1e-4 {
        return None;
    }
    let white_fraction = smoothstep(
        cutoff_deg - VGSI_TRANSITION_HALF_DEG,
        cutoff_deg + VGSI_TRANSITION_HALF_DEG,
        elev_deg,
    );
    Some(VgsiUnitSample {
        elevation_deg: elev_deg,
        white_fraction,
        beam_weight,
    })
}

fn azimuth_weight(az_deg: f64, sector_deg: [u8; 2]) -> f64 {
    let (abs_az, limit_raw) = if az_deg < 0.0 {
        (-az_deg, f64::from(sector_deg[0]))
    } else {
        (az_deg, f64::from(sector_deg[1]))
    };
    let limit = limit_raw.clamp(1.0, 15.0);
    let hard_cut = if limit < 10.0 {
        (limit + 2.0).min(15.0)
    } else {
        15.0
    };
    if abs_az >= hard_cut {
        return 0.0;
    }
    1.0 - smoothstep(limit, hard_cut, abs_az)
}

fn day_night_range_weight(dist_m: f64, night_factor: f64) -> f64 {
    let nf = night_factor.clamp(0.0, 1.0);
    // Daytime ~3-5 NM (5.5-9.5 km), Nighttime ~20 NM (37 km)
    let full_m = 5_500.0 + (24_000.0 - 5_500.0) * nf;
    let max_m = 10_000.0 + (37_040.0 - 10_000.0) * nf;
    if dist_m >= max_m {
        return 0.0;
    }
    1.0 - smoothstep(full_m, max_m, dist_m)
}

/// Emits VGSI units for the primary landing runway end.
pub(crate) fn emit_primary_vgsi(
    frame: &RunwayEnuFrame,
    rwy: &LandingRunwayGeometry,
    level: f64,
    sim_time_s: f64,
    night_factor: f64,
    out: &mut Vec<GpuRunwayLight>,
) {
    let ctx = VgsiEmitContext {
        approach_dir: frame.approach_dir,
        right_dir: frame.right,
        glidepath_deg: rwy.glidepath_rad.to_degrees(),
        width_m: frame.width_m,
        half_w: frame.half_w,
        landing_len_m: frame.landing_length_m,
        az_sector_deg: rwy.vgsi_azimuth_deg,
        level,
        sim_time_s,
        night_factor,
    };
    emit_vgsi_system(
        &ctx,
        rwy.vgsi,
        |s, lat, lift| frame.point_from_threshold(s, lat, lift),
        out,
    );
}

/// Emits VGSI units for the reciprocal runway end (strictly facing the reciprocal approach).
pub(crate) fn emit_reciprocal_vgsi(
    frame: &RunwayEnuFrame,
    rwy: &LandingRunwayGeometry,
    level: f64,
    sim_time_s: f64,
    night_factor: f64,
    out: &mut Vec<GpuRunwayLight>,
) {
    let recip_landing = (frame.full_length_m - frame.reciprocal_displaced_m).max(100.0);
    let ctx = VgsiEmitContext {
        approach_dir: frame.fwd_h,
        right_dir: -frame.right,
        glidepath_deg: 3.0,
        width_m: frame.width_m,
        half_w: frame.half_w,
        landing_len_m: recip_landing,
        az_sector_deg: rwy.reciprocal_vgsi_azimuth_deg,
        level,
        sim_time_s,
        night_factor,
    };
    emit_vgsi_system(
        &ctx,
        rwy.reciprocal_vgsi,
        |s_from_recip_thr, lat_right, lift| {
            let s_from_start =
                frame.full_length_m - frame.reciprocal_displaced_m - s_from_recip_thr;
            frame.point_from_start(s_from_start, -lat_right, lift)
        },
        out,
    );
}

struct VgsiEmitContext {
    approach_dir: DVec3,
    right_dir: DVec3,
    glidepath_deg: f64,
    width_m: f64,
    half_w: f64,
    landing_len_m: f64,
    az_sector_deg: [u8; 2],
    level: f64,
    sim_time_s: f64,
    night_factor: f64,
}

fn emit_vgsi_system(
    ctx: &VgsiEmitContext,
    vgsi: VgsiSystem,
    place: impl Fn(f64, f64, f64) -> DVec3,
    out: &mut Vec<GpuRunwayLight>,
) {
    match vgsi {
        VgsiSystem::None => {}
        VgsiSystem::Papi4 { side } => emit_papi4(ctx, side, &place, out),
        VgsiSystem::Apapi2 { side } => emit_apapi2(ctx, side, &place, out),
        VgsiSystem::Vasi { bars, side } => emit_vasi(ctx, bars, side, &place, out),
        VgsiSystem::TriColor { side } => emit_tricolor(ctx, side, &place, out),
        VgsiSystem::Pulsating { side } => emit_pulsating(ctx, side, &place, out),
    }
}

fn longitudinal_vgsi_station_m(ctx: &VgsiEmitContext, is_apapi: bool) -> f64 {
    let meht = if is_apapi || ctx.width_m < 23.0 || ctx.landing_len_m < 1_200.0 {
        12.0
    } else {
        15.0
    };
    let tan_gp = ctx.glidepath_deg.clamp(2.0, 6.5).to_radians().tan();
    let max_s = (ctx.landing_len_m * 0.35).clamp(120.0, 420.0);
    (meht / tan_gp).clamp(120.0, max_s)
}

fn side_signs(side: VgsiSide) -> &'static [f64] {
    match side {
        VgsiSide::Left => &[-1.0],
        VgsiSide::Right => &[1.0],
        VgsiSide::Both => &[-1.0, 1.0],
    }
}

fn emit_papi4(
    ctx: &VgsiEmitContext,
    side: VgsiSide,
    place: &impl Fn(f64, f64, f64) -> DVec3,
    out: &mut Vec<GpuRunwayLight>,
) {
    let s = longitudinal_vgsi_station_m(ctx, false);
    let inner_clear = if ctx.width_m < 23.0 { 10.0 } else { 15.0 };
    let step_m = if ctx.width_m < 23.0 { 6.0 } else { 9.0 };
    // Invariant: innermost (i=0) ALWAYS has highest cutoff (+30'), outermost (i=3) lowest (-30').
    let offsets_deg = [0.50, 1.0 / 6.0, -1.0 / 6.0, -0.50];
    for &sign in side_signs(side) {
        for (i, &delta_deg) in offsets_deg.iter().enumerate() {
            let lat = sign * (ctx.half_w + inner_clear + (i as f64) * step_m);
            let pos = place(s, lat, 1.0);
            emit_bicolor_unit(ctx, pos, ctx.glidepath_deg + delta_deg, 1.35, out);
        }
    }
}

fn emit_apapi2(
    ctx: &VgsiEmitContext,
    side: VgsiSide,
    place: &impl Fn(f64, f64, f64) -> DVec3,
    out: &mut Vec<GpuRunwayLight>,
) {
    let s = longitudinal_vgsi_station_m(ctx, true);
    let inner_clear = if ctx.width_m >= 30.0 { 15.0 } else { 10.0 };
    let step_m = if ctx.width_m >= 30.0 { 9.0 } else { 6.0 };
    // APAPI uses +/-15' (+/-0.25 deg); innermost (i=0) highest (+0.25 deg), outermost lowest (-0.25 deg).
    let offsets_deg = [0.25, -0.25];
    for &sign in side_signs(side) {
        for (i, &delta_deg) in offsets_deg.iter().enumerate() {
            let lat = sign * (ctx.half_w + inner_clear + (i as f64) * step_m);
            let pos = place(s, lat, 1.0);
            emit_bicolor_unit(ctx, pos, ctx.glidepath_deg + delta_deg, 1.35, out);
        }
    }
}

fn emit_vasi(
    ctx: &VgsiEmitContext,
    bars: u8,
    side: VgsiSide,
    place: &impl Fn(f64, f64, f64) -> DVec3,
    out: &mut Vec<GpuRunwayLight>,
) {
    let s_mid = longitudinal_vgsi_station_m(ctx, false);
    let sep = 210.0_f64.min((ctx.landing_len_m * 0.25).max(100.0));
    let s_near = (s_mid - 0.5 * sep).clamp(90.0, (ctx.landing_len_m * 0.30).max(90.0));
    let s_far = (s_near + sep).min((ctx.landing_len_m * 0.62).max(s_near + 80.0));
    // Near bar lower cutoff (shows White on GS), Far bar higher cutoff (shows Red on GS) -> Red over White.
    let mut bar_specs = Vec::with_capacity(3);
    bar_specs.push((s_near, ctx.glidepath_deg - 0.25));
    bar_specs.push((s_far, ctx.glidepath_deg + 0.25));
    if bars >= 3 {
        let s_third = (s_far + sep).min((ctx.landing_len_m * 0.80).max(s_far + 80.0));
        bar_specs.push((s_third, ctx.glidepath_deg + 0.50));
    }
    let inner_clear = if ctx.width_m < 23.0 { 10.0 } else { 15.0 };
    for &sign in side_signs(side) {
        for &(s_bar, cutoff_deg) in &bar_specs {
            for box_idx in 0..2_u8 {
                let lat = sign * (ctx.half_w + inner_clear + f64::from(box_idx) * 5.0);
                let pos = place(s_bar, lat, 1.0);
                emit_bicolor_unit(ctx, pos, cutoff_deg, 1.30, out);
            }
        }
    }
}

fn emit_tricolor(
    ctx: &VgsiEmitContext,
    side: VgsiSide,
    place: &impl Fn(f64, f64, f64) -> DVec3,
    out: &mut Vec<GpuRunwayLight>,
) {
    let s = longitudinal_vgsi_station_m(ctx, true);
    let lo = ctx.glidepath_deg - 0.25;
    let hi = ctx.glidepath_deg + 0.25;
    for &sign in side_signs(side) {
        let pos = place(s, sign * (ctx.half_w + 12.0), 1.0);
        let Some(sample) = eval_vgsi_unit(
            pos,
            ctx.approach_dir,
            ctx.right_dir,
            ctx.glidepath_deg,
            ctx.az_sector_deg,
            ctx.night_factor,
        ) else {
            continue;
        };
        let t_green = smoothstep(
            lo - VGSI_TRANSITION_HALF_DEG,
            lo + VGSI_TRANSITION_HALF_DEG,
            sample.elevation_deg,
        );
        let t_amber = smoothstep(
            hi - VGSI_TRANSITION_HALF_DEG,
            hi + VGSI_TRANSITION_HALF_DEG,
            sample.elevation_deg,
        );
        let rg = lerp_rgb(VGSI_RED, VGSI_GREEN, t_green);
        let col = lerp_rgb(rg, VGSI_AMBER, t_amber);
        push_light(out, pos, 1.40, col, ctx.level * sample.beam_weight);
    }
}

fn emit_pulsating(
    ctx: &VgsiEmitContext,
    side: VgsiSide,
    place: &impl Fn(f64, f64, f64) -> DVec3,
    out: &mut Vec<GpuRunwayLight>,
) {
    let s = longitudinal_vgsi_station_m(ctx, true);
    let lo = ctx.glidepath_deg - 0.25;
    let hi = ctx.glidepath_deg + 0.25;
    let pulse = if (ctx.sim_time_s * 2.0).fract() < 0.55 {
        1.0
    } else {
        0.18
    };
    for &sign in side_signs(side) {
        let pos = place(s, sign * (ctx.half_w + 12.0), 1.0);
        let Some(sample) = eval_vgsi_unit(
            pos,
            ctx.approach_dir,
            ctx.right_dir,
            lo,
            ctx.az_sector_deg,
            ctx.night_factor,
        ) else {
            continue;
        };
        let is_high = sample.elevation_deg > hi;
        let is_low = sample.elevation_deg < lo;
        let mod_factor = if is_high || is_low { pulse } else { 1.0 };
        let col = lerp_rgb(VGSI_RED, VGSI_WHITE, sample.white_fraction);
        push_light(
            out,
            pos,
            1.40,
            col,
            ctx.level * sample.beam_weight * mod_factor,
        );
    }
}

fn emit_bicolor_unit(
    ctx: &VgsiEmitContext,
    pos: DVec3,
    cutoff_deg: f64,
    radius_scale: f64,
    out: &mut Vec<GpuRunwayLight>,
) {
    let Some(sample) = eval_vgsi_unit(
        pos,
        ctx.approach_dir,
        ctx.right_dir,
        cutoff_deg,
        ctx.az_sector_deg,
        ctx.night_factor,
    ) else {
        return;
    };
    let color = lerp_rgb(VGSI_RED, VGSI_WHITE, sample.white_fraction);
    push_light(
        out,
        pos,
        radius_scale,
        color,
        ctx.level * sample.beam_weight,
    );
}

fn lerp_rgb(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}
