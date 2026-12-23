//! Concave aerodynamic Karman wing-to-fuselage root fillets (upper, lower, and aft
//! trailing-edge root fairing canoes), horizontal-tail-to-fuselage fillets, and vertical
//! fin root fillets for the WP-3D Orion.

use std::f32::consts::PI;

use glam::Vec3;

use super::fin::fin_half_thickness_m;
use super::windshield_spec::{
    fuselage_half_width_m, in_m, sculpted_fuselage_point, sculpted_fuselage_section,
};
use super::wing_empennage::WING_CHORD_STEPS;
use crate::drawing::{ELEVATOR_HINGE_FS_IN, bl_to_x, fs_to_y, wl_to_z, y_to_fs, z_to_wl};
use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed};
use crate::stations::{
    NOAA_GULL_GREY, NOAA_WHITE, htail_station, htail_surface_point, wing_surface_point,
};

const CURVE_STEPS: usize = 8;

/// Builds the wing Karman root fillets and empennage root fillets.
pub(crate) fn fillet_prims() -> Vec<Wp3dMeshPrim> {
    let mut wing_fillets = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        build_wing_karman_fillet(&mut wing_fillets, side, true);
        build_wing_karman_fillet(&mut wing_fillets, side, false);
        build_wing_aft_canoe(&mut wing_fillets, side);
    }

    let mut tail_fillets = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        build_htail_fillet(&mut tail_fillets, side, true);
        build_htail_fillet(&mut tail_fillets, side, false);
        build_vtail_root_fillet(&mut tail_fillets, side);
    }

    vec![
        fixed(
            "/Wp3d/Wing/KarmanFillets",
            Wp3dPartRole::WingStructure,
            NOAA_GULL_GREY,
            wing_fillets,
        ),
        fixed(
            "/Wp3d/Empennage/TailFillets",
            Wp3dPartRole::CabinExterior,
            NOAA_WHITE,
            tail_fillets,
        ),
    ]
}

fn build_wing_karman_fillet(mesh: &mut MeshBuilder, side: f32, upper: bool) {
    let steps = WING_CHORD_STEPS;
    let z_sign = if upper { 1.0_f32 } else { -1.0 };
    let mut rows = Vec::with_capacity(steps.wrapping_add(1));
    let mut inside_sum = Vec3::ZERO;

    for i in 0..=steps {
        let u = (0.5 * (1.0 - (PI * i as f32 / steps as f32).cos())).clamp(0.015, 0.985);
        let guess = wing_surface_point(side * in_m(66.0), u, upper);
        let fs = y_to_fs(guess.y);
        let wl = z_to_wl(guess.z);
        let half_w = fuselage_half_width_m(fs, wl).max(in_m(40.0));
        let corner_x = side * half_w;
        let corner = wing_surface_point(corner_x, u, upper);

        let r = if upper {
            0.14 + 0.24 * u
        } else {
            0.09 + 0.14 * u
        };
        let on_wing =
            wing_surface_point(corner_x + side * r, u, upper) + Vec3::new(0.0, 0.0, z_sign * 0.004);
        let wall_z = corner.z + z_sign * r;
        let wall_hw = fuselage_half_width_m(fs, z_to_wl(wall_z)).max(in_m(26.0));
        let on_body = Vec3::new(side * (wall_hw + 0.003), corner.y, wall_z);
        let ctrl = Vec3::new(corner_x, corner.y, corner.z);

        rows.push(bezier_curve(on_body, ctrl, on_wing));
        inside_sum += ctrl - Vec3::new(side * 0.12, 0.0, z_sign * 0.12);
    }
    let n = rows.len().max(1) as f32;
    mesh.loft_open(&rows, Inside::Point(inside_sum / n));
}

/// Streamlined Karman fairing cone tapering behind the wing-root trailing edge (`FS 748..798`).
fn build_wing_aft_canoe(mesh: &mut MeshBuilder, side: f32) {
    let te_pt = wing_surface_point(side * in_m(67.5), 0.98, true);
    let te_fs = y_to_fs(te_pt.y);
    let aft_fs = te_fs + 48.0;
    let steps = 8_usize;
    let mut rows = Vec::with_capacity(steps.wrapping_add(1));

    for i in 0..=steps {
        let s = i as f32 / steps as f32;
        let fs = te_fs + (aft_fs - te_fs) * s;
        let taper = (1.0 - s * s).max(0.05);
        let bulge = 0.24 * taper;
        let y = fs_to_y(fs);
        let z_mid = te_pt.z + 0.06 * s;
        let row: Vec<Vec3> = (0..=8)
            .map(|k| {
                let a = -0.5 * PI + PI * (k as f32 / 8.0);
                let z = z_mid + 0.26 * taper * a.sin();
                let hw = fuselage_half_width_m(fs, z_to_wl(z));
                Vec3::new(side * (hw + bulge * a.cos().max(0.0)), y, z)
            })
            .collect();
        rows.push(row);
    }
    mesh.loft_open(
        &rows,
        Inside::Point(Vec3::new(-side * 0.4, fs_to_y(te_fs + 20.0), te_pt.z)),
    );
}

fn build_htail_fillet(mesh: &mut MeshBuilder, side: f32, upper: bool) {
    let steps = 16_usize;
    let z_sign = if upper { 1.0_f32 } else { -1.0 };
    let mut rows = Vec::with_capacity(steps.wrapping_add(1));
    let mut inside_sum = Vec3::ZERO;

    for i in 0..=steps {
        let frac = 0.5 * (1.0 - (PI * i as f32 / steps as f32).cos());
        let root_x = side * in_m(32.0);
        let (le_y, te_y, ..) = htail_station(root_x);
        let h_u = ((ELEVATOR_HINGE_FS_IN - y_to_fs(le_y))
            / (y_to_fs(te_y) - y_to_fs(le_y)).max(1.0))
        .clamp(0.4, 0.92);
        let u = (frac * h_u).clamp(0.02, h_u);
        let guess = htail_surface_point(root_x, u, upper);
        let fs = y_to_fs(guess.y);
        let hw = fuselage_half_width_m(fs, z_to_wl(guess.z)).max(in_m(18.0));
        let corner_x = side * hw;
        let corner = htail_surface_point(corner_x, u, upper);
        let r = 0.08 + 0.08 * frac;
        let on_stab = htail_surface_point(corner_x + side * r, u, upper)
            + Vec3::new(0.0, 0.0, z_sign * 0.003);
        let wall_z = corner.z + z_sign * r;
        let wall_hw = fuselage_half_width_m(fs, z_to_wl(wall_z)).max(in_m(12.0));
        let on_body = Vec3::new(side * (wall_hw + 0.002), corner.y, wall_z);
        let ctrl = Vec3::new(corner_x, corner.y, corner.z);

        rows.push(bezier_curve(on_body, ctrl, on_stab));
        inside_sum += ctrl - Vec3::new(side * 0.06, 0.0, z_sign * 0.06);
    }
    let n = rows.len().max(1) as f32;
    mesh.loft_open(&rows, Inside::Point(inside_sum / n));
}

fn build_vtail_root_fillet(mesh: &mut MeshBuilder, side: f32) {
    let steps = 30_usize;
    let mut rows = Vec::with_capacity(steps.wrapping_add(1));
    let mut inside_sum = Vec3::ZERO;
    let (fs0, fs1) = (938.0_f32, 1216.0_f32);

    for i in 0..=steps {
        let s = i as f32 / steps as f32;
        let fs = fs0 + (fs1 - fs0) * s;
        let st = sculpted_fuselage_section(fs);
        let crown_wl = st.upper_wl_in;
        // The fillet opens out from nothing where the dorsal ridge leaves the cabin roof.
        let r_in = 6.0 * (s * 4.0).min(1.0) + 1.0;
        let fin_x = fin_half_thickness_m(fs, crown_wl + r_in);
        let on_fin = Vec3::new(
            side * (fin_x + 0.002),
            fs_to_y(fs),
            wl_to_z(crown_wl + r_in),
        );
        let foot_x = fin_half_thickness_m(fs, crown_wl);
        let ctrl = Vec3::new(side * foot_x, fs_to_y(fs), wl_to_z(crown_wl));
        let spread = foot_x / bl_to_x(st.half_width_in).max(0.2) + 0.13;
        let on_body = sculpted_fuselage_point(fs, side * spread.min(0.9))
            + Vec3::new(side * 0.002, 0.0, 0.002);

        rows.push(bezier_curve(on_fin, ctrl, on_body));
        inside_sum += ctrl - Vec3::new(side * 0.05, 0.0, 0.05);
    }
    let n = rows.len().max(1) as f32;
    mesh.loft_open(&rows, Inside::Point(inside_sum / n));
}

fn bezier_curve(a: Vec3, ctrl: Vec3, b: Vec3) -> Vec<Vec3> {
    (0..=CURVE_STEPS)
        .map(|k| {
            let t = k as f32 / CURVE_STEPS as f32;
            let inv = 1.0 - t;
            a * (inv * inv) + ctrl * (2.0 * t * inv) + b * (t * t)
        })
        .collect()
}
