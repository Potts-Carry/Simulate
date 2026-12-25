//! Four Hamilton Standard `54H60-77` 4-blade constant-speed full-feathering propellers
//! (`162 in` / `4.115 m` diameter, clockwise viewed from cockpit on all 4 engines),
//! long gloss-black spinners with black blade cuffs, classic NOAA
//! red-white-blue warning tip bands, and `/Wp3d/PropDisc1..4` motion-blur discs.

use std::f32::consts::TAU;

use glam::{DMat4, DVec3, Vec3};

use crate::articulated::WP3D_BLADE_REST_DEG;
use crate::drawing::{INCH_M, bl_to_x, fs_to_y, wl_to_z};
use crate::mesh::{
    Inside, MeshBuilder, Wp3dMaterial, Wp3dMeshPrim, Wp3dPartRole, circle_segments, part,
};
use crate::stations::{
    GUST_PROBE_RED, NACELLE_SPECS, NOAA_NAVY_BLUE, NOAA_WHITE, PROP_BLADE_GREY, PROP_BOOT_BLACK,
    PROP_RADIUS_M, RADOME_GLOSS_BLACK,
};

/// Chord-over-diameter stations: the outline from engine #1's upright blades in `ext_04` and
/// `ext_06`, the width from the four blades of engine #2 in `ext_05`, which face the camera;
/// uncertainty about `+-0.004`. The black cuff is wide at the spinner and necks in at its outer
/// end. The tip rounding is applied separately.
const CHORD_OVER_D: &[(f32, f32)] = &[
    (0.16, 0.1270),
    (0.19, 0.1230),
    (0.25, 0.1080),
    (0.32, 0.0990),
    (0.40, 0.0965),
    (0.46, 0.1020),
    (0.57, 0.1090),
    (0.68, 0.1115),
    (0.80, 0.1110),
    (0.90, 0.1085),
    (1.00, 0.1080),
];

/// Thickness-over-chord stations of `design/hamilton_standard_54h60_4b.json` (estimated).
const THICKNESS_OVER_C: &[(f32, f32)] = &[
    (0.18, 0.219),
    (0.25, 0.227),
    (0.35, 0.202),
    (0.45, 0.154),
    (0.55, 0.113),
    (0.65, 0.088),
    (0.75, 0.070),
    (0.85, 0.056),
    (0.95, 0.044),
    (1.00, 0.033),
];

/// Length of the rounded blade tip, inches: a half ellipse in outline (`ext_04`, `ext_06`).
const TIP_ROUNDING_IN: f32 = 10.5;
/// Outer end of the black cuff as a share of the radius (`ext_04`, `ext_06`).
const CUFF_END: f32 = 0.417;
/// Spinner length from its blunt nose to the base at the cowl, inches.
const SPINNER_LENGTH_IN: f32 = 47.5;
/// Widths of the red, white, and blue tip bands from the tip inwards, inches (`ext_04`, `ext_06`).
const TIP_BANDS_IN: [f32; 3] = [3.5, 4.3, 4.0];

/// Builds all 4 spinners, 16 pitchable paddle blades, and 4 motion-blur discs.
pub(super) fn build_propellers(prims: &mut Vec<Wp3dMeshPrim>) {
    for spec in &NACELLE_SPECS {
        let hub_pos = DVec3::new(
            f64::from(bl_to_x(spec.bl_in)),
            f64::from(fs_to_y(spec.prop_disk_fs_in)),
            f64::from(wl_to_z(spec.thrust_wl_in)),
        );
        let hub_rest = DMat4::from_translation(hub_pos);
        let nose_len = (spec.prop_disk_fs_in - spec.spinner_tip_fs_in) * INCH_M;
        build_spinner(prims, spec.prop_name, hub_rest, nose_len);
        build_four_blades(prims, spec.prop_name, hub_rest);
        build_prop_disc(prims, spec.engine_index.wrapping_add(1), hub_rest);
    }
}

/// Straight-sided gloss-black spinner that fills the round front of the cowl, `31 in` across.
///
/// The nose is cut off square at a `4.3 in` ring. Its station (`+-2 in`) is measured in `ext_02`,
/// `ext_03`, and `ext_04`, and the taper in a Defense Department photograph of `N43RF` (7943727).
fn build_spinner(prims: &mut Vec<Wp3dMeshPrim>, prop_name: &str, hub_rest: DMat4, nose_len: f32) {
    let segs = circle_segments(0.40).max(48);
    // `(distance aft of the tip, radius)`, inches.
    let profile = [
        (0.0_f32, 1.60_f32),
        (0.1, 2.00),
        (0.5, 2.30),
        (4.0, 3.80),
        (9.0, 5.70),
        (15.0, 8.30),
        (21.0, 10.60),
        (27.0, 12.60),
        (33.0, 14.25),
        (39.0, 15.35),
        (SPINNER_LENGTH_IN, 15.75),
    ];
    let rings: Vec<Vec<Vec3>> = profile
        .iter()
        .map(|&(aft, r)| circle_xz(nose_len - aft * INCH_M, r * INCH_M, segs))
        .collect();
    let mut cone = MeshBuilder::new();
    cone.loft(&rings, true, Inside::Axis);
    prims.push(part(
        &format!("/Wp3d/{prop_name}/SpinnerCone"),
        Wp3dPartRole::PropellerSpinner,
        RADOME_GLOSS_BLACK,
        hub_rest,
        cone,
    ));

    // Rear bulkhead band and the four rubber-sealed blade cut-outs, all black.
    let mut seals = MeshBuilder::new();
    let base = nose_len - SPINNER_LENGTH_IN * INCH_M;
    let band = [
        circle_xz(base - 0.012, 15.2 * INCH_M, segs),
        circle_xz(base, 15.9 * INCH_M, segs),
        circle_xz(base + 0.012, 15.7 * INCH_M, segs),
    ];
    seals.loft(&band, true, Inside::Axis);
    for b in 0..4_u32 {
        let a = TAU * b as f32 / 4.0;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        seals.tube(dir * 0.300, dir * 0.362, 0.112, 0.104, 24);
    }
    prims.push(part(
        &format!("/Wp3d/{prop_name}/SpinnerBackplate"),
        Wp3dPartRole::PropellerSpinner,
        PROP_BOOT_BLACK,
        hub_rest,
        seals,
    ));
}

fn build_four_blades(prims: &mut Vec<Wp3dMeshPrim>, prop_name: &str, hub_rest: DMat4) {
    let zones = build_54h60_blade_zones();
    for b in 0..4_u32 {
        let blade_rest =
            hub_rest * DMat4::from_rotation_y(f64::from(b) * (std::f64::consts::TAU / 4.0));
        for (suffix, material, mesh) in [
            ("BladeBoot", PROP_BOOT_BLACK, &zones.boot),
            ("BladeBody", PROP_BLADE_GREY, &zones.body),
            ("BladeTipBlue", NOAA_NAVY_BLUE, &zones.tip_blue),
            ("BladeTipWhite", NOAA_WHITE, &zones.tip_white),
            ("BladeTipRed", GUST_PROBE_RED, &zones.tip_red),
        ] {
            let mut p = part(
                &format!("/Wp3d/{prop_name}/{suffix}{b}"),
                Wp3dPartRole::PropellerBlades,
                material,
                blade_rest,
                mesh.clone(),
            );
            p.custom_hinge_axis = Some(DVec3::X);
            prims.push(p);
        }
    }
}

fn build_prop_disc(prims: &mut Vec<Wp3dMeshPrim>, engine_num: usize, hub_rest: DMat4) {
    // Smoky grey blade sweep; the emissive slot carries the averaged tip-band paint.
    let disc_mat = Wp3dMaterial {
        diffuse_rgb: [0.22, 0.23, 0.24],
        emissive_rgb: [0.34, 0.20, 0.22],
        metallic: 0.10,
        roughness: 0.45,
        opacity: 0.24,
    };
    let mut disc = MeshBuilder::new();
    disc.disc_xz(PROP_RADIUS_M, 128);
    let mut p = part(
        &format!("/Wp3d/PropDisc{engine_num}"),
        Wp3dPartRole::PropellerDisc,
        disc_mat,
        hub_rest,
        disc,
    );
    p.double_sided = true;
    prims.push(p);
}

struct BladeZones {
    boot: MeshBuilder,
    body: MeshBuilder,
    tip_blue: MeshBuilder,
    tip_white: MeshBuilder,
    tip_red: MeshBuilder,
}

fn build_54h60_blade_zones() -> BladeZones {
    let [red, white, blue] = TIP_BANDS_IN;
    let r_red0 = PROP_RADIUS_M - red * INCH_M;
    let r_white0 = r_red0 - white * INCH_M;
    let r_blue0 = r_white0 - blue * INCH_M;
    let r_boot_end = CUFF_END * PROP_RADIUS_M;

    let boot_rs = [0.16_f32, 0.19, 0.22, 0.26, 0.31, 0.37, CUFF_END].map(|x| x * PROP_RADIUS_M);
    let mut boot = MeshBuilder::new();
    let boot_rings: Vec<Vec<Vec3>> = boot_rs.iter().map(|&r| blade_ring(r)).collect();
    boot.loft(&boot_rings, false, Inside::Axis);

    let mut body = MeshBuilder::new();
    let body_rings: Vec<Vec<Vec3>> = (0..=16_usize)
        .map(|i| {
            let r = r_boot_end + (r_blue0 - r_boot_end) * (i as f32 / 16.0);
            blade_ring(r)
        })
        .collect();
    body.loft(&body_rings, false, Inside::Axis);

    let tip_blue = loft_blade_band(r_blue0, r_white0, 4, false);
    let tip_white = loft_blade_band(r_white0, r_red0, 5, false);
    let tip_red = loft_blade_band(r_red0, PROP_RADIUS_M, 9, true);
    BladeZones {
        boot,
        body,
        tip_blue,
        tip_white,
        tip_red,
    }
}

fn loft_blade_band(r0: f32, r1: f32, steps: usize, cap_tip: bool) -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let rings: Vec<Vec<Vec3>> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            // Rings crowd toward the tip, where the outline turns fastest.
            let t = if cap_tip { t * (2.0 - t) } else { t };
            blade_ring(r0 + (r1 - r0) * t)
        })
        .collect();
    mesh.loft(&rings, false, Inside::Axis);
    if cap_tip && let Some(end) = rings.last() {
        // A fan would fold over itself across the camber: bridge the two faces instead.
        let half = end.len() / 2;
        let face: Vec<Vec3> = end.iter().take(half.wrapping_add(1)).copied().collect();
        let back: Vec<Vec3> = end
            .iter()
            .skip(half)
            .chain(end.first())
            .rev()
            .copied()
            .collect();
        mesh.loft_open(&[face, back], Inside::Point(Vec3::X * r0));
    }
    mesh
}

fn interp_table(table: &[(f32, f32)], x: f32) -> f32 {
    let first = table.first().copied().unwrap_or((0.18, 0.08));
    let last = table.last().copied().unwrap_or(first);
    if x <= first.0 {
        return first.1;
    }
    if x >= last.0 {
        return last.1;
    }
    for pair in table.windows(2) {
        if let &[(x0, v0), (x1, v1)] = pair
            && x >= x0
            && x <= x1
        {
            let t = ((x - x0) / (x1 - x0).max(1e-4)).clamp(0.0, 1.0);
            return v0 + (v1 - v0) * t;
        }
    }
    last.1
}

/// Share of the full chord left at radius `r_m` by the rounded tip; a small flat stays at the end.
fn tip_outline(r_m: f32) -> f32 {
    let from_tip = (PROP_RADIUS_M - r_m) / (TIP_ROUNDING_IN * INCH_M);
    let inward = 1.0 - from_tip.clamp(0.0, 1.0);
    (1.0 - inward * inward).sqrt().max(0.10)
}

/// Evaluates one cross-section ring of the clockwise-rotating `54H60-77` paddle blade at radius `r_m`.
fn blade_ring(r_m: f32) -> Vec<Vec3> {
    let x = (r_m / PROP_RADIUS_M).clamp(0.16, 1.0);
    let chord = interp_table(CHORD_OVER_D, x) * (2.0 * PROP_RADIUS_M) * tip_outline(r_m);
    let half_t = 0.5 * interp_table(THICKNESS_OVER_C, x) * chord;
    // Constant-pitch twist matched to design advance ratio J = 2.35 at 0.75R.
    let pitch = 2.35 / std::f32::consts::PI;
    let twist = (pitch / x).atan() - (pitch / 0.75).atan();
    let beta = WP3D_BLADE_REST_DEG.to_radians() + twist;
    let (sb, cb) = beta.sin_cos();
    // Clockwise viewed from cockpit (+Y): at +X the leading edge sweeps downward (-Z) and forward (+Y).
    let front = Vec3::new(0.0, sb, -cb);
    let normal = Vec3::new(0.0, cb, sb);
    let blend = ((x - 0.155) / 0.035).clamp(0.0, 1.0);
    let blend = blend * blend * (3.0 - 2.0 * blend);
    (0..40_u32)
        .map(|i| {
            let a = TAU * i as f32 / 40.0;
            let u = 0.5 * (1.0 - a.cos());
            let side = a.sin().signum();
            let camber = 0.022 * 4.0 * u * (1.0 - u) * chord;
            let thick = 10.0
                * (0.2969 * u.sqrt() - 0.126 * u - 0.3516 * u * u + 0.2843 * u.powi(3)
                    - 0.1036 * u.powi(4));
            let airfoil = front * ((0.46 - u) * chord) + normal * (camber + side * thick * half_t);
            let shank = (front * a.cos() + normal * a.sin()) * 0.088;
            Vec3::X * r_m + shank.lerp(airfoil, blend)
        })
        .collect()
}

fn circle_xz(y: f32, r: f32, segs: u32) -> Vec<Vec3> {
    (0..segs)
        .map(|i| {
            let (s, c) = (TAU * i as f32 / segs as f32).sin_cos();
            Vec3::new(c * r, y, s * r)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::drawing::{
        INBOARD_NACELLE_BL_IN, INBOARD_PROP_FS_IN, INBOARD_THRUST_WL_IN, bl_to_x, fs_to_y, wl_to_z,
    };
    use crate::drawing::{INCH_M, PROP_DIAMETER_IN};
    use crate::powerplant::powerplant_prims;

    use super::{
        CHORD_OVER_D, PROP_RADIUS_M, THICKNESS_OVER_C, blade_ring, interp_table, tip_outline,
    };

    /// Blade widths read off engine #1 in `ext_04` and `ext_06`. The former blade had a cuff
    /// `11 in` wide at the spinner and a square tip.
    #[test]
    fn blade_outline_matches_the_photographs() {
        let radius_in = 0.5 * PROP_DIAMETER_IN;
        for (from_tip_in, width_in, tolerance_in) in [
            (3.3_f32, 13.5_f32, 1.0_f32),
            (7.5, 17.2, 1.5),
            (16.2, 19.0, 1.5),
            (48.6, 16.2, 1.5),
            (65.6, 20.7, 2.0),
        ] {
            let ring = blade_ring((radius_in - from_tip_in) * INCH_M);
            let width = ring
                .iter()
                .flat_map(|a| ring.iter().map(move |b| a.distance(*b)))
                .fold(0.0_f32, f32::max)
                / INCH_M;
            assert!(
                (width - width_in).abs() < tolerance_in,
                "{from_tip_in} in from the tip: model {width:.1} in, photographs {width_in} in"
            );
        }
        assert!(tip_outline(radius_in * INCH_M) <= 0.101);
    }

    #[test]
    fn powerplant_exports_four_prop_discs_and_valid_meshes() {
        let prims = powerplant_prims();
        assert!(
            prims.len() >= 90,
            "expected rich 4-engine powerplant prims, got {}",
            prims.len()
        );
        for idx in 1..=4 {
            let disc_path = format!("/Wp3d/PropDisc{idx}");
            assert!(
                prims.iter().any(|p| p.prim_path == disc_path),
                "missing {disc_path}"
            );
        }
        let disc2 = prims.iter().find(|p| p.prim_path == "/Wp3d/PropDisc2");
        assert!(disc2.is_some());
        if let Some(disc2) = disc2 {
            let t = disc2.rest_to_aircraft.w_axis.truncate();
            assert!((t.x as f32 - bl_to_x(-INBOARD_NACELLE_BL_IN)).abs() < 1e-4);
            assert!((t.y as f32 - fs_to_y(INBOARD_PROP_FS_IN)).abs() < 1e-4);
            assert!((t.z as f32 - wl_to_z(INBOARD_THRUST_WL_IN)).abs() < 1e-4);
        }
        for p in &prims {
            assert!(!p.vertices.is_empty(), "{} empty vertices", p.prim_path);
            assert!(!p.indices.is_empty(), "{} empty indices", p.prim_path);
            assert_eq!(p.indices.len() % 3, 0, "{} non-tri indices", p.prim_path);
            let n = p.vertices.len() as u32;
            assert!(
                p.indices.iter().all(|&i| i < n),
                "{} OOB index",
                p.prim_path
            );
            assert!(
                p.vertices
                    .iter()
                    .all(|v| v.position.iter().all(|c| c.is_finite())),
                "{} non-finite vertex",
                p.prim_path
            );
        }
    }

    fn design_table(name: &str) -> Vec<(f32, f32)> {
        let text = include_str!("../../design/hamilton_standard_54h60_4b.json");
        let design: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
        let rows: Vec<[f32; 2]> = serde_json::from_value(design[name].clone()).unwrap_or_default();
        rows.into_iter().map(|[x, value]| (x, value)).collect()
    }

    /// The flight model's propeller maps formerly came from a wider blade than the one drawn.
    #[test]
    fn the_drawn_blade_is_the_blade_the_propeller_maps_are_computed_from() {
        let [chord, thickness] = ["chord_over_diameter", "thickness_over_chord"].map(design_table);
        assert!(chord.len() > 9 && thickness.len() > 9);
        for (x, design) in chord {
            let drawn = interp_table(CHORD_OVER_D, x) * tip_outline(x * PROP_RADIUS_M);
            assert!(
                (drawn - design).abs() < 5e-4,
                "chord at {x}: {drawn} against {design}"
            );
        }
        for (x, design) in thickness {
            let drawn = interp_table(THICKNESS_OVER_C, x);
            assert!(
                (drawn - design).abs() < 5e-4,
                "thickness at {x}: {drawn} against {design}"
            );
        }
    }
}
