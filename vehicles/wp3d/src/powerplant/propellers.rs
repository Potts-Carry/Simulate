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

/// Chord-over-diameter station table from `design/hamilton_standard_54h60_4b.json`.
const CHORD_OVER_D: &[(f32, f32)] = &[
    (0.18, 0.068),
    (0.25, 0.088),
    (0.35, 0.105),
    (0.45, 0.114),
    (0.55, 0.116),
    (0.65, 0.115),
    (0.75, 0.112),
    (0.85, 0.106),
    (0.95, 0.095),
    (1.00, 0.080),
];

/// Thickness-over-chord station table from `design/hamilton_standard_54h60_4b.json`.
const THICKNESS_OVER_C: &[(f32, f32)] = &[
    (0.18, 0.340),
    (0.25, 0.240),
    (0.35, 0.165),
    (0.45, 0.120),
    (0.55, 0.092),
    (0.65, 0.075),
    (0.75, 0.062),
    (0.85, 0.052),
    (0.95, 0.045),
    (1.00, 0.040),
];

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

/// Long straight-sided gloss-black spinner that fills the round front of the cowl: `57 in`
/// from tip to base and `31 in` across (`ext_09` close-up).
fn build_spinner(prims: &mut Vec<Wp3dMeshPrim>, prop_name: &str, hub_rest: DMat4, nose_len: f32) {
    let segs = circle_segments(0.40).max(48);
    // `(distance aft of the tip, radius)`, inches.
    let profile = [
        (0.0_f32, 0.25_f32),
        (0.7, 1.05),
        (2.0, 1.90),
        (6.0, 3.75),
        (12.0, 6.35),
        (20.0, 9.55),
        (27.0, 12.00),
        (33.0, 13.65),
        (40.0, 14.95),
        (47.0, 15.60),
        (54.5, 15.75),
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
    let base = nose_len - 54.5 * INCH_M;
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
    // Tip bands verified in `ext_05` & `wp3d_equipment_and_livery_spec.json`:
    // inner navy blue (3 in) -> white (5 in) -> outer red cap (3 in).
    let r_red0 = PROP_RADIUS_M - 3.0 * INCH_M;
    let r_white0 = r_red0 - 5.0 * INCH_M;
    let r_blue0 = r_white0 - 3.0 * INCH_M;
    let r_boot_end = 0.43 * PROP_RADIUS_M;

    let boot_rs = [0.16_f32, 0.19, 0.22, 0.26, 0.31, 0.37, 0.43].map(|x| x * PROP_RADIUS_M);
    let mut boot = MeshBuilder::new();
    let boot_rings: Vec<Vec<Vec3>> = boot_rs.iter().map(|&r| blade_ring(r, 1.0)).collect();
    boot.loft(&boot_rings, false, Inside::Axis);

    let mut body = MeshBuilder::new();
    let body_rings: Vec<Vec<Vec3>> = (0..=16_usize)
        .map(|i| {
            let r = r_boot_end + (r_blue0 - r_boot_end) * (i as f32 / 16.0);
            blade_ring(r, 1.0)
        })
        .collect();
    body.loft(&body_rings, false, Inside::Axis);

    let tip_blue = loft_blade_band(r_blue0, r_white0, 4, false);
    let tip_white = loft_blade_band(r_white0, r_red0, 5, false);
    let tip_red = loft_blade_band(r_red0, PROP_RADIUS_M, 6, true);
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
            let r = r0 + (r1 - r0) * t;
            let scale = if cap_tip && t > 0.55 {
                let u = (t - 0.55) / 0.45;
                1.0 - 0.28 * u * u
            } else {
                1.0
            };
            blade_ring(r, scale)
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

/// Evaluates one cross-section ring of the clockwise-rotating `54H60-77` paddle blade at radius `r_m`.
fn blade_ring(r_m: f32, chord_scale: f32) -> Vec<Vec3> {
    let x = (r_m / PROP_RADIUS_M).clamp(0.16, 1.0);
    let chord = interp_table(CHORD_OVER_D, x) * (2.0 * PROP_RADIUS_M) * chord_scale;
    let half_t = 0.5 * interp_table(THICKNESS_OVER_C, x) * chord;
    // Constant-pitch twist matched to design advance ratio J = 2.35 at 0.75R.
    let pitch = 2.35 / std::f32::consts::PI;
    let twist = (pitch / x).atan() - (pitch / 0.75).atan();
    let beta = WP3D_BLADE_REST_DEG.to_radians() + twist;
    let (sb, cb) = beta.sin_cos();
    // Clockwise viewed from cockpit (+Y): at +X the leading edge sweeps downward (-Z) and forward (+Y).
    let front = Vec3::new(0.0, sb, -cb);
    let normal = Vec3::new(0.0, cb, sb);
    let blend = ((x - 0.18) / 0.10).clamp(0.0, 1.0);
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
    use crate::powerplant::powerplant_prims;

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
}
