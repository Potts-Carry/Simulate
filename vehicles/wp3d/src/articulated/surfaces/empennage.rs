//! Cut-out empennage control surfaces for the Lockheed WP-3D Orion:
//! - `8.5°`-dihedral port & starboard elevators (`BL 32..256.8`, `FS 1230.0`) with inboard trim tabs,
//! - Vertical fin rudder (`WL 207..409`, `FS 1216.3`) with upper horn balance and trim tab.

use glam::{DMat4, DVec3, Vec3};

use crate::drawing::{
    ELEVATOR_HINGE_FS_IN, ELEVATOR_INBOARD_BL_IN, HTAIL_SPAN_IN, INCH_M, RUDDER_HINGE_FS_IN,
    VTAIL_ROOT_WL_IN, VTAIL_TIP_THEO_WL_IN, bl_to_x, fs_to_y, wl_to_z,
};
use crate::mesh::{MeshBuilder, Wp3dControlJoint, Wp3dMeshPrim, Wp3dPartRole, fixed, part};
use crate::powerplant::GUNMETAL;
use crate::stations::{
    NOAA_GULL_GREY, NOAA_WHITE, htail_station, htail_surface_point, vtail_station,
    vtail_surface_point,
};

use super::{GAP_M, hinge_frame, lin_space, loft_airfoil_strip, loft_vertical_strip, to_local};

/// Port and starboard `8.5°`-dihedral elevators (`FS 1230.0`, `BL 32..256.8`) & inboard trim tabs.
pub(super) fn build_elevators(prims: &mut Vec<Wp3dMeshPrim>) {
    let mut fixed_hinges = MeshBuilder::new();
    for (label, side) in [("Left", -1.0_f32), ("Right", 1.0_f32)] {
        build_elevator_side(prims, &mut fixed_hinges, label, side);
    }
    prims.push(fixed(
        "/Wp3d/Empennage/ElevatorHingesHardware",
        Wp3dPartRole::CabinExterior,
        GUNMETAL,
        fixed_hinges,
    ));
}

fn build_elevator_side(
    prims: &mut Vec<Wp3dMeshPrim>,
    fixed_hinges: &mut MeshBuilder,
    label: &str,
    side: f32,
) {
    let half_span_m = bl_to_x(0.5 * HTAIL_SPAN_IN - 0.4);
    let inbd_m = bl_to_x(ELEVATOR_INBOARD_BL_IN);
    let tab_span_m = 75.5 * INCH_M;
    let x_a = (side * inbd_m).min(side * half_span_m) + GAP_M;
    let x_b = (side * inbd_m).max(side * half_span_m) - GAP_M;
    let x_mid = 0.5 * (x_a + x_b);
    let (rest, inv) = hinge_frame(
        htail_edge(x_mid, 0.0, true),
        htail_edge(x_b, 0.0, true) - htail_edge(x_a, 0.0, true),
    );
    let (tab_lo, tab_hi) = if side < 0.0 {
        (x_b - tab_span_m - 0.12, x_b - 0.12)
    } else {
        (x_a + 0.12, x_a + tab_span_m + 0.12)
    };
    let sample = |x: f32, u: f32, up: bool| to_local(inv, htail_edge(x, u, up));
    let mut elev = MeshBuilder::new();
    let mut tab = MeshBuilder::new();
    let tab_u = 0.72_f32;
    for (s0, s1, has_tab) in [
        (x_a, tab_lo, false),
        (tab_lo, tab_hi, true),
        (tab_hi, x_b, false),
    ] {
        let xs = lin_space(s0, s1, 5);
        if has_tab {
            loft_airfoil_strip(&mut elev, &xs, 0.0, tab_u - 0.007, sample);
            loft_airfoil_strip(
                &mut tab,
                &lin_space(s0 + GAP_M, s1 - GAP_M, 4),
                tab_u,
                1.0,
                sample,
            );
        } else {
            loft_airfoil_strip(&mut elev, &xs, 0.0, 1.0, sample);
        }
    }
    let mut ep = part(
        &format!("/Wp3d/Empennage/Elevator{label}"),
        Wp3dPartRole::Elevator,
        NOAA_GULL_GREY,
        rest,
        elev,
    );
    ep.custom_hinge_axis = Some(DVec3::X);
    prims.push(ep);
    push_elevator_tab(prims, label, rest, tab, tab_lo, tab_hi, tab_u, sample);
    for frac in [0.16_f32, 0.50, 0.84] {
        let p_lo = htail_surface_point(x_a + (x_b - x_a) * frac, 0.69, false);
        fixed_hinges.slab(
            p_lo + Vec3::new(0.0, -0.02, -0.02),
            Vec3::X * 0.018,
            Vec3::Y * 0.032,
            Vec3::Z * 0.020,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn push_elevator_tab(
    prims: &mut Vec<Wp3dMeshPrim>,
    label: &str,
    rest: DMat4,
    tab: MeshBuilder,
    tab_lo: f32,
    tab_hi: f32,
    tab_u: f32,
    sample: impl Fn(f32, f32, bool) -> Vec3,
) {
    let t0 = sample(tab_lo, tab_u, true).lerp(sample(tab_lo, tab_u, false), 0.5);
    let t1 = sample(tab_hi, tab_u, true).lerp(sample(tab_hi, tab_u, false), 0.5);
    let mut tp = part(
        &format!("/Wp3d/Empennage/ElevatorTrimTab{label}"),
        Wp3dPartRole::Elevator,
        NOAA_GULL_GREY,
        rest,
        tab,
    );
    tp.custom_hinge_axis = Some(DVec3::X);
    tp.control_joints.push(Wp3dControlJoint {
        channel: "trim_elevator",
        origin_m: t0.to_array(),
        axis: (t1 - t0).normalize_or(Vec3::X).to_array(),
        per_unit: -0.35,
        rest: 0.0,
        slides: false,
    });
    prims.push(tp);
}

fn htail_edge(x: f32, u: f32, upper: bool) -> Vec3 {
    let (le, te, ..) = htail_station(x);
    let h_y = fs_to_y(ELEVATOR_HINGE_FS_IN) - GAP_M;
    let h_u = ((le - h_y) / (le - te).max(0.2)).clamp(0.55, 0.85);
    let t = (h_u + (1.0 - h_u) * u).clamp(0.0, 1.0);
    let skin = htail_surface_point(x, t, upper);
    let mid = skin.lerp(htail_surface_point(x, t, !upper), 0.5);
    let r = (u / 0.045).min(1.0);
    mid.lerp(skin, (r * (2.0 - r)).sqrt())
}

/// Vertical fin rudder (`WL 207..409`, `FS 1216.3`) with upper horn balance and trim tab.
pub(super) fn build_rudder(prims: &mut Vec<Wp3dMeshPrim>) {
    let z_lo = wl_to_z(VTAIL_ROOT_WL_IN) + 0.02;
    let z_hi = wl_to_z(VTAIL_TIP_THEO_WL_IN) - 0.02;
    let hinge_y = fs_to_y(RUDDER_HINGE_FS_IN);
    let pivot = Vec3::new(0.0, hinge_y, 0.5 * (z_lo + z_hi));
    let rest = DMat4::from_translation(pivot.as_dvec3());

    let tab_z0 = z_lo + 0.68;
    let tab_z1 = tab_z0 + 70.44 * INCH_M;
    let tab_u = 0.75_f32;
    let sample = |z: f32, u: f32, right: bool| rudder_edge(z, u, right) - pivot;
    let mut rud = MeshBuilder::new();
    let mut tab = MeshBuilder::new();
    for (s0, s1, has_tab) in [
        (z_lo, tab_z0, false),
        (tab_z0, tab_z1, true),
        (tab_z1, z_hi, false),
    ] {
        let zs = lin_space(s0, s1, 6);
        if has_tab {
            loft_vertical_strip(&mut rud, &zs, 0.0, tab_u - 0.007, sample);
            loft_vertical_strip(
                &mut tab,
                &lin_space(s0 + GAP_M, s1 - GAP_M, 5),
                tab_u,
                1.0,
                sample,
            );
        } else {
            loft_vertical_strip(&mut rud, &zs, 0.0, 1.0, sample);
        }
    }
    let mut rud_prim = part(
        "/Wp3d/Empennage/Rudder",
        Wp3dPartRole::Rudder,
        NOAA_WHITE,
        rest,
        rud,
    );
    rud_prim.custom_hinge_axis = Some(DVec3::Z);
    prims.push(rud_prim);

    let t0 = sample(tab_z0, tab_u, true).lerp(sample(tab_z0, tab_u, false), 0.5);
    let mut tab_prim = part(
        "/Wp3d/Empennage/RudderTrimTab",
        Wp3dPartRole::CabinExterior,
        NOAA_WHITE,
        rest,
        tab,
    );
    tab_prim.custom_hinge_axis = Some(DVec3::Z);
    tab_prim.control_joints.push(Wp3dControlJoint {
        channel: "trim_rudder",
        origin_m: t0.to_array(),
        axis: [0.0, 0.0, 1.0],
        per_unit: 0.40,
        rest: 0.0,
        slides: false,
    });
    prims.push(tab_prim);
    push_rudder_hinges(prims, z_lo, z_hi, hinge_y);
}

fn push_rudder_hinges(prims: &mut Vec<Wp3dMeshPrim>, z_lo: f32, z_hi: f32, hinge_y: f32) {
    let mut hw = MeshBuilder::new();
    for frac in [0.12_f32, 0.44, 0.76, 0.94] {
        let hz = z_lo + (z_hi - z_lo) * frac;
        hw.tube(
            Vec3::new(0.0, hinge_y, hz - 0.032),
            Vec3::new(0.0, hinge_y, hz + 0.032),
            0.014,
            0.014,
            10,
        );
    }
    prims.push(fixed(
        "/Wp3d/Empennage/RudderHingesHardware",
        Wp3dPartRole::CabinExterior,
        GUNMETAL,
        hw,
    ));
}

fn rudder_edge(z: f32, u: f32, right: bool) -> Vec3 {
    let (le, te, _) = vtail_station(z);
    let hinge_y = fs_to_y(RUDDER_HINGE_FS_IN);
    // Upper aerodynamic horn balance projects forward of the hinge above `WL 386 in`.
    let horn_z0 = wl_to_z(386.0);
    let horn_fwd = if z > horn_z0 {
        0.24 * ((z - horn_z0) / 0.55).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let y0 = hinge_y + horn_fwd - GAP_M;
    let h_u = ((le - y0) / (le - te).max(0.2)).clamp(0.35, 0.85);
    let t = (h_u + (1.0 - h_u) * u).clamp(0.0, 1.0);
    let side = if right { 1.0_f32 } else { -1.0_f32 };
    let skin = vtail_surface_point(z, t, side);
    let mid = skin.with_x(0.0);
    let r = (u / 0.045).min(1.0);
    mid.lerp(skin, (r * (2.0 - r)).sqrt())
}
