//! Sculpted Allison `T56-A-14` overwing turboprop nacelle bodies, upper compressor intake
//! fairings, chin oil-cooler scoops, and open ventral main-gear wheel-bay cutouts on inboard
//! nacelles `#2` and `#3`.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};

mod fairing;
pub(super) mod intakes;
mod sections;

use crate::drawing::{INCH_M, bl_to_x, fs_to_y, wl_to_z, x_to_bl, y_to_fs, z_to_wl};
use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed};
use crate::stations::{NACELLE_SPECS, NOAA_GULL_GREY, NacelleSpec};

use super::DARK_BORE;
use fairing::{STEP_GAP_IN, add_mouth_faces, chin_step_fs, cowl_front_fs, faired_offset};
use intakes::{add_compressor_mouth, add_oil_cooler_mouth};
use sections::{INBOARD_SECTIONS, OUTBOARD_SECTIONS, interpolate_section, table_front_fs};

/// Main landing-gear bay longitudinal extent inside inboard nacelles `#2`/`#3`, factory inches.
pub(crate) const MAIN_BAY_FS_IN: (f32, f32) = (515.0, 635.0);
/// Main landing-gear bay lateral half-width inside inboard nacelles `#2`/`#3`, metres.
pub(crate) const MAIN_BAY_HALF_WIDTH_M: f32 = 21.2 * INCH_M;
/// Main landing-gear bay ceiling waterline inside inboard nacelles `#2`/`#3`, inches.
pub(crate) const MAIN_BAY_ROOF_WL_IN: f32 = 126.5;

/// Evaluates a point on nacelle `spec`'s outer mould line at `fs_in` and azimuth `theta`
/// (`theta = 0` top crown `+Z`, `+PI/2` starboard `+X`, `PI` belly `-Z`, `-PI/2` port `-X`).
pub(crate) fn nacelle_point(spec: &NacelleSpec, fs_in: f32, theta: f32) -> Vec3 {
    let sec = interpolate_section(spec.houses_main_gear, fs_in);
    let (s, c) = theta.sin_cos();
    let exp = cheek_exponent(spec.houses_main_gear, fs_in, c);
    let sx = s.signum() * s.abs().powf(exp);
    let cz = c.signum() * c.abs().powf(exp);
    let rz = if cz >= 0.0 {
        sec.top_wl_in - sec.mid_wl_in
    } else {
        sec.mid_wl_in - sec.bot_wl_in
    };
    let cowl = Vec2::new(sec.half_w_in * sx, rz * cz) * INCH_M;
    let skin = faired_offset(spec, fs_in, sec.mid_wl_in, cowl);
    Vec3::new(
        bl_to_x(spec.bl_in) + skin.x,
        fs_to_y(fs_in),
        wl_to_z(sec.mid_wl_in) + skin.y,
    )
}

/// Evaluates the surface point, outward normal, circumferential tangent, and aft tangent on a nacelle.
pub(crate) fn nacelle_frame(
    spec: &NacelleSpec,
    fs_in: f32,
    theta: f32,
) -> (Vec3, Vec3, Vec3, Vec3) {
    let p = nacelle_point(spec, fs_in, theta);
    let pt = nacelle_point(spec, fs_in, theta + 0.03);
    // Ahead of the oil-cooler step the slope is taken forwards, so it never spans the step.
    let step = chin_step_fs(spec) - 0.5 * STEP_GAP_IN;
    let run = if fs_in < step && fs_in + 1.2 >= step {
        -1.2
    } else {
        1.2_f32
    };
    let py = nacelle_point(spec, fs_in + run, theta);
    let t_theta = (pt - p).normalize_or(Vec3::X);
    let t_aft = ((py - p) * run.signum()).normalize_or(Vec3::NEG_Y);
    let sec = interpolate_section(spec.houses_main_gear, fs_in);
    let centre = Vec3::new(bl_to_x(spec.bl_in), fs_to_y(fs_in), wl_to_z(sec.mid_wl_in));
    let mut n = t_theta.cross(t_aft).normalize_or(Vec3::Z);
    if n.dot(p - centre) < 0.0 {
        n = -n;
    }
    let t_aft_o = (t_aft - n * t_aft.dot(n)).normalize_or(Vec3::NEG_Y);
    let t_theta_o = n.cross(t_aft_o).normalize_or(Vec3::X);
    (p, n, t_theta_o, t_aft_o)
}

/// Returns the exact lower-belly grid covering the open main wheel well on inboard nacelle `spec`
/// (rows ordered forward to aft, columns ordered port to starboard across `±MAIN_BAY_HALF_WIDTH_M`).
pub(crate) fn main_bay_opening_grid(spec: &NacelleSpec) -> Vec<Vec<Vec3>> {
    const ROWS: usize = 16;
    const COLS: usize = 14;
    let x_c = bl_to_x(spec.bl_in);
    let (fs0, fs1) = MAIN_BAY_FS_IN;
    (0..=ROWS)
        .map(|ir| {
            let fs = fs0 + (fs1 - fs0) * (ir as f32 / ROWS as f32);
            let sec = interpolate_section(true, fs);
            let half_w = (sec.half_w_in * INCH_M).max(MAIN_BAY_HALF_WIDTH_M + 0.01);
            let y = fs_to_y(fs);
            (0..=COLS)
                .map(|ic| {
                    let frac = (ic as f32 / COLS as f32) * 2.0 - 1.0;
                    let dx = frac * MAIN_BAY_HALF_WIDTH_M;
                    let u = (dx.abs() / half_w).clamp(0.0, 0.99);
                    let exp = cheek_exponent(true, fs, -1.0);
                    let sin_t = u.powf(1.0 / exp);
                    let cos_t = (1.0 - sin_t * sin_t).max(0.0).sqrt();
                    let rz = (sec.mid_wl_in - sec.bot_wl_in) * INCH_M;
                    let z = wl_to_z(sec.mid_wl_in) - rz * cos_t.powf(exp);
                    Vec3::new(x_c + dx, y, z)
                })
                .collect()
        })
        .collect()
}

/// Builds all four Allison `T56-A-14` nacelle shells, upper compressor intake cowls, and chin oil-cooler scoops.
pub(super) fn build_nacelles(prims: &mut Vec<Wp3dMeshPrim>) {
    let mut intake_lips = MeshBuilder::new();
    let mut intake_ducts = MeshBuilder::new();

    for spec in &NACELLE_SPECS {
        let mut cowl = MeshBuilder::new();
        add_nacelle_shell(&mut cowl, spec);
        smooth_shell_normals(&mut cowl, spec);
        add_flat_faces(&mut cowl, spec);
        add_compressor_mouth(&mut intake_lips, &mut intake_ducts, spec);
        add_oil_cooler_mouth(&mut intake_lips, &mut intake_ducts, spec);
        let idx = spec.engine_index.wrapping_add(1);
        prims.push(fixed(
            &format!("/Wp3d/Nacelles/Nacelle{idx}"),
            Wp3dPartRole::CabinExterior,
            NOAA_GULL_GREY,
            cowl,
        ));
    }

    prims.push(fixed(
        "/Wp3d/Powerplant/IntakeLips",
        Wp3dPartRole::CabinExterior,
        NOAA_GULL_GREY,
        intake_lips,
    ));
    prims.push(fixed(
        "/Wp3d/Powerplant/IntakeDucts",
        Wp3dPartRole::CabinExterior,
        DARK_BORE,
        intake_ducts,
    ));
}

/// Replaces the per-sheet normals with the mould line's own, so the separately lofted upper cowl
/// and belly sheets shade as one skin.
fn smooth_shell_normals(cowl: &mut MeshBuilder, spec: &NacelleSpec) {
    for vertex in &mut cowl.vertices {
        let p = Vec3::from_array(vertex.position);
        let fs = y_to_fs(p.y);
        let sec = interpolate_section(spec.houses_main_gear, fs);
        let up = z_to_wl(p.z) - sec.mid_wl_in;
        let reach = if up >= 0.0 {
            sec.top_wl_in - sec.mid_wl_in
        } else {
            sec.mid_wl_in - sec.bot_wl_in
        };
        let unshape = |v: f32| {
            v.signum()
                * v.abs()
                    .powf(1.0 / cheek_exponent(spec.houses_main_gear, fs, up))
        };
        let across = unshape((x_to_bl(p.x) - spec.bl_in) / sec.half_w_in.max(0.1));
        let theta = across.atan2(unshape(up / reach.max(0.1)));
        let (_, n, _, _) = nacelle_frame(spec, fs, theta);
        vertex.normal = n.to_array();
    }
}

/// Super-ellipse exponent of the cowl section: round behind the spinner, flat-cheeked over the
/// engine (`up >= 0`) and wheel well (`up < 0`).
fn cheek_exponent(inboard: bool, fs_in: f32, up: f32) -> f32 {
    let cheek = ((fs_in - table_front_fs(inboard)) / 40.0).clamp(0.0, 1.0);
    let round = 1.0 - cheek * if up >= 0.0 { 0.14 } else { 0.18 };
    if !inboard || up >= 0.0 {
        return round;
    }
    let ramp = |from: f32, to: f32| {
        let t = ((fs_in - from) / (to - from)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let over_bay = ramp(480.0, MAIN_BAY_FS_IN.0) * ramp(690.0, MAIN_BAY_FS_IN.1);
    round + (BAY_BELLY_EXPONENT - round) * over_bay
}

/// Belly exponent over the main wheel bay. The section there is nearly square: the door hinges
/// are seen at `WL 90` in `ext_06`, and a rounder one would not close over the tyres.
const BAY_BELLY_EXPONENT: f32 = 0.48;

/// Column angles of the skin at `fs_in`: evenly spaced on the outboard cowls, and split at the
/// wheel-bay edges on the inboard ones.
fn column_angles(spec: &NacelleSpec, fs_in: f32) -> (Vec<f32>, Vec<f32>) {
    let spread = |from: f32, to: f32, steps: u32| -> Vec<f32> {
        (0..=steps)
            .map(|i| from + (to - from) * (i as f32 / steps as f32))
            .collect()
    };
    if !spec.houses_main_gear {
        return (spread(-PI, PI, 144), Vec::new());
    }
    let sec = interpolate_section(true, fs_in);
    let u = (MAIN_BAY_HALF_WIDTH_M / (sec.half_w_in * INCH_M).max(0.05)).clamp(0.2, 0.98);
    let exp = cheek_exponent(true, fs_in, -1.0);
    let edge = PI - u.powf(1.0 / exp).clamp(0.0, 1.0).asin();
    (spread(-edge, edge, 100), spread(edge, TAU - edge, 44))
}

/// Lofts the skin in two lengths, ahead of and behind the step at the oil-cooler mouth.
fn add_nacelle_shell(cowl: &mut MeshBuilder, spec: &NacelleSpec) {
    let stations = sample_nacelle_stations(spec);
    let step = chin_step_fs(spec) - 0.5 * STEP_GAP_IN;
    let (ahead, behind): (Vec<f32>, Vec<f32>) = stations.iter().partition(|&&fs| fs < step);
    for length in [ahead, behind] {
        let upper: Vec<Vec<Vec3>> = length
            .iter()
            .map(|&fs| skin_row(spec, fs, &column_angles(spec, fs).0))
            .collect();
        cowl.loft_open(&upper, Inside::Axis);
        if !spec.houses_main_gear {
            continue;
        }
        let (bay_fwd, bay_aft) = MAIN_BAY_FS_IN;
        let (fwd, rest): (Vec<f32>, Vec<f32>) =
            length.iter().partition(|&&fs| fs <= bay_fwd + 0.05);
        let aft: Vec<f32> = rest
            .into_iter()
            .filter(|&fs| fs >= bay_aft - 0.05)
            .collect();
        for run in [fwd, aft] {
            let belly: Vec<Vec<Vec3>> = run.iter().map(|&fs| belly_row(spec, fs)).collect();
            let inside = run.first().zip(run.last()).map_or(Vec3::ZERO, |(a, b)| {
                let fs = 0.5 * (a + b);
                let mid_wl = interpolate_section(true, fs).mid_wl_in;
                Vec3::new(bl_to_x(spec.bl_in), fs_to_y(fs), wl_to_z(mid_wl))
            });
            cowl.loft_open(&belly, Inside::Point(inside));
        }
    }
}

fn skin_row(spec: &NacelleSpec, fs_in: f32, angles: &[f32]) -> Vec<Vec3> {
    let mut row: Vec<Vec3> = angles
        .iter()
        .map(|&theta| nacelle_point(spec, fs_in, theta))
        .collect();
    // A closed ring must end exactly where it starts, or the seam opens by a rounding error.
    let first = row.first().copied();
    if !spec.houses_main_gear
        && let (Some(first), Some(last)) = (first, row.last_mut())
    {
        *last = first;
    }
    row
}

/// Belly row whose two ends are the very same points as the ends of the upper row.
fn belly_row(spec: &NacelleSpec, fs_in: f32) -> Vec<Vec3> {
    let (upper, belly) = column_angles(spec, fs_in);
    let mut row = skin_row(spec, fs_in, &belly);
    let rim = skin_row(spec, fs_in, &upper);
    if let (Some(slot), Some(&edge)) = (row.first_mut(), rim.last()) {
        *slot = edge;
    }
    if let (Some(slot), Some(&edge)) = (row.last_mut(), rim.first()) {
        *slot = edge;
    }
    row
}

fn sample_nacelle_stations(spec: &NacelleSpec) -> Vec<f32> {
    let inboard = spec.houses_main_gear;
    let table = if inboard {
        INBOARD_SECTIONS
    } else {
        OUTBOARD_SECTIONS
    };
    let (front, step) = (cowl_front_fs(spec), chin_step_fs(spec));
    let mut stations = vec![front, front + 1.0, front + 2.0, step - STEP_GAP_IN, step];
    for pair in table.windows(2) {
        if let &[a, b] = pair {
            // Close rows over the intake fairings, coarser behind them.
            let spacing = if a.fs_in < front + 55.0 { 1.5 } else { 7.0_f32 };
            let steps = ((b.fs_in - a.fs_in) / spacing).ceil().max(1.0);
            stations.extend(
                (0..steps as u32).map(|i| a.fs_in + (b.fs_in - a.fs_in) * (i as f32 / steps)),
            );
        }
    }
    stations.extend(table.last().map(|s| s.fs_in));
    stations.sort_by(f32::total_cmp);
    stations.dedup_by(|a, b| (*a - *b).abs() < 0.5 * STEP_GAP_IN);
    stations
}

/// Closes the front around the two mouths and the flat aft end.
fn add_flat_faces(cowl: &mut MeshBuilder, spec: &NacelleSpec) {
    let ring = |fs: f32| -> Vec<f32> {
        let (upper, belly) = column_angles(spec, fs);
        upper.into_iter().chain(belly).collect()
    };
    let (front, step) = (cowl_front_fs(spec), chin_step_fs(spec));
    add_mouth_faces(cowl, spec, &ring(front), &ring(step));
    if let Some(&aft) = sample_nacelle_stations(spec).last() {
        let mut edge = skin_row(spec, aft, &column_angles(spec, aft).0);
        if spec.houses_main_gear {
            edge.extend(belly_row(spec, aft).into_iter().skip(1));
        }
        edge.pop();
        cowl.polygon(&edge, Vec3::NEG_Y);
    }
}
