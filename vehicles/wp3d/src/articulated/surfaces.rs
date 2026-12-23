//! Cut-out articulated flight control surfaces for the Lockheed WP-3D Orion:
//! - 4-segment Lockheed-Fowler flaps (`BL 68..162`, `BL 212..383`, `u = 0.78`), sliding I-beam
//!   tracks, upper cove seal lips, and 8 streamlined underwing flap-track fairings ("canoes"),
//! - Cut-out ailerons (`BL 383..590`, `u = 0.74`) with inboard trim tabs & external hinges,
//! - Cut-out `8.5°`-dihedral elevators (`BL 32..256.8`, `FS 1230.0`) with inboard trim tabs,
//! - Cut-out vertical rudder (`WL 207..409`, `FS 1216.3`) with aerodynamic upper horn balance
//!   and trim tab.

use std::f32::consts::{PI, TAU};

use glam::{DMat4, DVec3, Vec3};

mod empennage;

use crate::drawing::bl_to_x;
use crate::mesh::{Inside, MeshBuilder, Wp3dControlJoint, Wp3dMeshPrim, Wp3dPartRole, fixed, part};
use crate::powerplant::GUNMETAL;
use crate::stations::{BARE_ALUMINUM, NOAA_GULL_GREY, wing_station, wing_surface_point};

use empennage::{build_elevators, build_rudder};

/// Synchronized wing cutout boundaries (matches `fuselage` wing trailing cutouts).
const INBD_FLAP_BL: (f32, f32) = (68.0, 162.0);
const OUTBD_FLAP_BL: (f32, f32) = (212.0, 383.0);
const AILERON_BL: (f32, f32) = (383.0, 590.0);
const FLAP_HINGE_U: f32 = 0.78;
const AILERON_HINGE_U: f32 = 0.74;
const GAP_M: f32 = 0.008;

/// Builds all flaps, flap canoes/rails, ailerons, elevators, rudder, trim tabs, and hinge hardware.
pub(super) fn build_control_surfaces(prims: &mut Vec<Wp3dMeshPrim>) {
    build_wing_flaps_and_ailerons(prims);
    build_fowler_canoes_and_coves(prims);
    build_elevators(prims);
    build_rudder(prims);
}

/// Builds a right-handed local frame whose origin is `pivot` and local `+X` aligns with `axis_x`
/// (pointing generally starboard) so `DMat4::from_rotation_x` hinges cleanly along dihedral/sweep.
fn hinge_frame(pivot: Vec3, axis_x: Vec3) -> (DMat4, DMat4) {
    let x = axis_x.normalize_or(Vec3::X);
    let y = (Vec3::Y - x * Vec3::Y.dot(x)).normalize_or(Vec3::Y);
    let z = x.cross(y).normalize_or(Vec3::Z);
    let rest = DMat4::from_cols(
        x.as_dvec3().extend(0.0),
        y.as_dvec3().extend(0.0),
        z.as_dvec3().extend(0.0),
        pivot.as_dvec3().extend(1.0),
    );
    (rest, rest.inverse())
}

fn to_local(inv: DMat4, p: Vec3) -> Vec3 {
    inv.transform_point3(p.as_dvec3()).as_vec3()
}

fn wing_panel_point(x: f32, hinge_u: f32, u: f32, upper: bool) -> Vec3 {
    let (le, te, ..) = wing_station(x);
    let h = hinge_u + GAP_M / (le - te).max(0.2);
    let t = (h + (1.0 - h) * u).clamp(0.0, 1.0);
    let skin = wing_surface_point(x, t, upper);
    let mid = skin.lerp(wing_surface_point(x, t, !upper), 0.5);
    // Smooth rounded leading nose inside the wing cove envelope.
    let r = (u / 0.10).min(1.0);
    mid.lerp(skin, (r * (2.0 - r)).sqrt())
}

struct WingSurfaceSpec {
    path: &'static str,
    role: Wp3dPartRole,
    side: f32,
    bl_range: (f32, f32),
    hinge_u: f32,
    tab_path: Option<&'static str>,
}

fn build_wing_flaps_and_ailerons(prims: &mut Vec<Wp3dMeshPrim>) {
    use Wp3dPartRole::{AileronLeft, AileronRight, FlapLeft, FlapRight};
    let specs = [
        WingSurfaceSpec {
            path: "/Wp3d/Wing/FlapInboardLeft",
            role: FlapLeft,
            side: -1.0,
            bl_range: INBD_FLAP_BL,
            hinge_u: FLAP_HINGE_U,
            tab_path: None,
        },
        WingSurfaceSpec {
            path: "/Wp3d/Wing/FlapOutboardLeft",
            role: FlapLeft,
            side: -1.0,
            bl_range: OUTBD_FLAP_BL,
            hinge_u: FLAP_HINGE_U,
            tab_path: None,
        },
        WingSurfaceSpec {
            path: "/Wp3d/Wing/FlapInboardRight",
            role: FlapRight,
            side: 1.0,
            bl_range: INBD_FLAP_BL,
            hinge_u: FLAP_HINGE_U,
            tab_path: None,
        },
        WingSurfaceSpec {
            path: "/Wp3d/Wing/FlapOutboardRight",
            role: FlapRight,
            side: 1.0,
            bl_range: OUTBD_FLAP_BL,
            hinge_u: FLAP_HINGE_U,
            tab_path: None,
        },
        WingSurfaceSpec {
            path: "/Wp3d/Wing/AileronLeft",
            role: AileronLeft,
            side: -1.0,
            bl_range: AILERON_BL,
            hinge_u: AILERON_HINGE_U,
            tab_path: Some("/Wp3d/Wing/AileronTrimTabLeft"),
        },
        WingSurfaceSpec {
            path: "/Wp3d/Wing/AileronRight",
            role: AileronRight,
            side: 1.0,
            bl_range: AILERON_BL,
            hinge_u: AILERON_HINGE_U,
            tab_path: Some("/Wp3d/Wing/AileronTrimTabRight"),
        },
    ];
    for spec in specs {
        let (bl0, bl1) = spec.bl_range;
        let x_a = (spec.side * bl_to_x(bl0)).min(spec.side * bl_to_x(bl1)) + GAP_M;
        let x_b = (spec.side * bl_to_x(bl0)).max(spec.side * bl_to_x(bl1)) - GAP_M;
        let x_mid = 0.5 * (x_a + x_b);
        let p_a = wing_panel_point(x_a, spec.hinge_u, 0.0, true);
        let p_b = wing_panel_point(x_b, spec.hinge_u, 0.0, true);
        let pivot = wing_panel_point(x_mid, spec.hinge_u, 0.0, true);
        let (rest, inv) = hinge_frame(pivot, p_b - p_a);
        if let Some(tpath) = spec.tab_path {
            build_aileron_with_tab(
                prims, spec.path, tpath, spec.role, spec.side, x_a, x_b, rest, inv,
            );
        } else {
            build_slotted_flap(prims, spec.path, spec.role, x_a, x_b, rest, inv);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_slotted_flap(
    prims: &mut Vec<Wp3dMeshPrim>,
    path: &str,
    role: Wp3dPartRole,
    x_a: f32,
    x_b: f32,
    rest: DMat4,
    inv: DMat4,
) {
    let xs = lin_space(x_a, x_b, 8);
    let mut mesh = MeshBuilder::new();
    loft_airfoil_strip(&mut mesh, &xs, 0.0, 1.0, |x, u, up| {
        to_local(inv, wing_panel_point(x, FLAP_HINGE_U, u, up))
    });
    let mut p = part(path, role, NOAA_GULL_GREY, rest, mesh);
    p.custom_hinge_axis = Some(DVec3::X);
    prims.push(p);

    // Twin sliding Fowler I-beam track carriages carried along the flap's hinge line.
    let mut rails = MeshBuilder::new();
    let half = 0.5 * (x_b - x_a);
    for frac in [-0.72_f32, 0.72] {
        let lx = frac * half;
        rails.slab(
            Vec3::new(lx, 0.24, -0.045),
            Vec3::X * 0.010,
            Vec3::Y * 0.28,
            Vec3::Z * 0.022,
        );
        for dz in [-0.022_f32, 0.022] {
            rails.slab(
                Vec3::new(lx, 0.24, -0.045 + dz),
                Vec3::X * 0.026,
                Vec3::Y * 0.28,
                Vec3::Z * 0.005,
            );
        }
        rails.tube(
            Vec3::new(lx - 0.032, 0.0, -0.02),
            Vec3::new(lx + 0.032, 0.0, -0.02),
            0.024,
            0.024,
            16,
        );
    }
    let mut rail_prim = part(
        &path.replace("/Wing/Flap", "/Wing/FowlerRail"),
        Wp3dPartRole::CabinExterior,
        BARE_ALUMINUM,
        rest,
        rails,
    );
    rail_prim.custom_hinge_axis = Some(DVec3::X);
    prims.push(rail_prim);
}

#[allow(clippy::too_many_arguments)]
fn build_aileron_with_tab(
    prims: &mut Vec<Wp3dMeshPrim>,
    path: &str,
    tab_path: &str,
    role: Wp3dPartRole,
    side: f32,
    x_a: f32,
    x_b: f32,
    rest: DMat4,
    inv: DMat4,
) {
    // Inboard trim tab occupies 30% of the inboard half of the aileron (`7.85 in` chord).
    let (tab_lo, tab_hi) = if side < 0.0 {
        (x_b - 1.45, x_b - 0.22)
    } else {
        (x_a + 0.22, x_a + 1.45)
    };
    let sample =
        |x: f32, u: f32, up: bool| to_local(inv, wing_panel_point(x, AILERON_HINGE_U, u, up));
    let mut main = MeshBuilder::new();
    let mut tab = MeshBuilder::new();
    let tab_u = 0.72_f32;
    for (s0, s1, has_tab) in [
        (x_a, tab_lo, false),
        (tab_lo, tab_hi, true),
        (tab_hi, x_b, false),
    ] {
        let xs = lin_space(s0, s1, 5);
        if has_tab {
            loft_airfoil_strip(&mut main, &xs, 0.0, tab_u - 0.007, sample);
            loft_airfoil_strip(
                &mut tab,
                &lin_space(s0 + GAP_M, s1 - GAP_M, 4),
                tab_u,
                1.0,
                sample,
            );
        } else {
            loft_airfoil_strip(&mut main, &xs, 0.0, 1.0, sample);
        }
    }
    let mut aileron = part(path, role, NOAA_GULL_GREY, rest, main);
    aileron.custom_hinge_axis = Some(DVec3::X);
    prims.push(aileron);

    let t0 = sample(tab_lo, tab_u, true).lerp(sample(tab_lo, tab_u, false), 0.5);
    let t1 = sample(tab_hi, tab_u, true).lerp(sample(tab_hi, tab_u, false), 0.5);
    let mut tab_prim = part(
        tab_path,
        Wp3dPartRole::CabinExterior,
        NOAA_GULL_GREY,
        rest,
        tab,
    );
    tab_prim.custom_hinge_axis = Some(DVec3::X);
    tab_prim.control_joints.push(Wp3dControlJoint {
        channel: "trim_aileron",
        origin_m: t0.to_array(),
        axis: (t1 - t0).normalize_or(Vec3::X).to_array(),
        per_unit: side * 0.35,
        rest: 0.0,
        slides: false,
    });
    prims.push(tab_prim);
    push_aileron_trim_hardware(prims, path, role, rest, t0, t1);
}

fn push_aileron_trim_hardware(
    prims: &mut Vec<Wp3dMeshPrim>,
    path: &str,
    role: Wp3dPartRole,
    rest: DMat4,
    t0: Vec3,
    t1: Vec3,
) {
    let mut hw = MeshBuilder::new();
    let tm = 0.5 * (t0 + t1);
    hw.tube(t0 - Vec3::Z * 0.016, t1 - Vec3::Z * 0.016, 0.005, 0.005, 8);
    hw.ellipsoid(
        tm + Vec3::new(0.0, 0.08, -0.032),
        Vec3::new(0.018, 0.065, 0.016),
        10,
        6,
    );
    hw.tube(
        tm + Vec3::new(0.0, 0.04, -0.036),
        tm + Vec3::new(0.0, -0.05, -0.030),
        0.006,
        0.006,
        8,
    );
    let mut hw_prim = part(&format!("{path}Hardware"), role, GUNMETAL, rest, hw);
    hw_prim.custom_hinge_axis = Some(DVec3::X);
    prims.push(hw_prim);
}

/// 8 underwing streamlined Lockheed-Fowler flap-track fairings ("canoes"), cove seals & hinges.
fn build_fowler_canoes_and_coves(prims: &mut Vec<Wp3dMeshPrim>) {
    let mut canoes = MeshBuilder::new();
    let mut coves = MeshBuilder::new();
    let mut hinges = MeshBuilder::new();

    for side in [-1.0_f32, 1.0] {
        for (bl0, bl1) in [INBD_FLAP_BL, OUTBD_FLAP_BL] {
            let x0 = side * bl_to_x(bl0);
            let x1 = side * bl_to_x(bl1);
            for frac in [0.16_f32, 0.84] {
                let x = x0 + (x1 - x0) * frac;
                add_flap_track_canoe(&mut canoes, x);
            }
            add_cove_seal_lip(&mut coves, x0.min(x1), x0.max(x1), FLAP_HINGE_U);
        }
        let ax0 = side * bl_to_x(AILERON_BL.0);
        let ax1 = side * bl_to_x(AILERON_BL.1);
        add_cove_seal_lip(&mut coves, ax0.min(ax1), ax0.max(ax1), AILERON_HINGE_U);
        for frac in [0.15_f32, 0.50, 0.85] {
            let hx = ax0 + (ax1 - ax0) * frac;
            let p_lo = wing_surface_point(hx, AILERON_HINGE_U - 0.01, false);
            for dx in [-0.016_f32, 0.016] {
                hinges.slab(
                    p_lo + Vec3::new(dx, -0.02, -0.02),
                    Vec3::X * 0.006,
                    Vec3::Y * 0.036,
                    Vec3::Z * 0.024,
                );
            }
            hinges.tube(
                p_lo + Vec3::new(-0.026, -0.03, -0.026),
                p_lo + Vec3::new(0.026, -0.03, -0.026),
                0.007,
                0.007,
                8,
            );
        }
    }
    prims.push(fixed(
        "/Wp3d/Wing/FowlerCanoes",
        Wp3dPartRole::WingStrut,
        NOAA_GULL_GREY,
        canoes,
    ));
    prims.push(fixed(
        "/Wp3d/Wing/CoveSeals",
        Wp3dPartRole::WingStructure,
        NOAA_GULL_GREY,
        coves,
    ));
    prims.push(fixed(
        "/Wp3d/Wing/AileronHingesHardware",
        Wp3dPartRole::WingStrut,
        GUNMETAL,
        hinges,
    ));
}

fn add_flap_track_canoe(canoes: &mut MeshBuilder, x: f32) {
    let p_fwd = wing_surface_point(x, 0.62, false);
    let p_aft = wing_surface_point(x, 0.96, false);
    let len = (p_fwd.y - p_aft.y).max(0.95) + 0.32;
    let rings: Vec<Vec<Vec3>> = [
        (0.00_f32, 0.008_f32, 0.010_f32, 0.00_f32),
        (0.14, 0.044, 0.058, -0.045),
        (0.45, 0.056, 0.088, -0.078),
        (0.76, 0.048, 0.074, -0.068),
        (0.92, 0.026, 0.040, -0.036),
        (1.00, 0.008, 0.012, -0.010),
    ]
    .into_iter()
    .map(|(t, rx, rz, dz)| {
        let y = p_fwd.y - t * len;
        let z = p_fwd.z + (p_aft.z - p_fwd.z) * t.min(1.0) + dz;
        (0..14_u32)
            .map(|i| {
                let a = TAU * i as f32 / 14.0;
                Vec3::new(x + rx * a.cos(), y, z + rz * a.sin())
            })
            .collect()
    })
    .collect();
    canoes.loft(&rings, true, Inside::Axis);
}

fn add_cove_seal_lip(coves: &mut MeshBuilder, x_lo: f32, x_hi: f32, h_u: f32) {
    let rows: Vec<Vec<Vec3>> = lin_space(x_lo, x_hi, 8)
        .into_iter()
        .map(|x| {
            let p0 = wing_surface_point(x, (h_u - 0.015).max(0.55), true) + Vec3::Z * 0.003;
            let p1 = wing_surface_point(x, (h_u + 0.006).min(0.98), true) + Vec3::Z * 0.002;
            vec![p0, p1]
        })
        .collect();
    coves.loft_open(
        &rows,
        Inside::Point(Vec3::new(0.5 * (x_lo + x_hi), -1.0, -5.0)),
    );
}

fn loft_airfoil_strip(
    mesh: &mut MeshBuilder,
    xs: &[f32],
    u0: f32,
    u1: f32,
    sample: impl Fn(f32, f32, bool) -> Vec3,
) {
    let us: Vec<f32> = (0..=12_usize)
        .map(|i| {
            let f = 0.5 - 0.5 * (PI * i as f32 / 12.0).cos();
            u0 + (u1 - u0) * f
        })
        .collect();
    let hi: Vec<Vec<Vec3>> = xs
        .iter()
        .map(|&x| us.iter().map(|&u| sample(x, u, true)).collect())
        .collect();
    let lo: Vec<Vec<Vec3>> = xs
        .iter()
        .map(|&x| us.iter().map(|&u| sample(x, u, false)).collect())
        .collect();
    mesh.loft_open(&hi, Inside::Point(Vec3::new(0.0, -0.4, -10.0)));
    mesh.loft_open(&lo, Inside::Point(Vec3::new(0.0, -0.4, 10.0)));
    cap_strip_ends(mesh, &hi, &lo, Vec3::X);
}

fn loft_vertical_strip(
    mesh: &mut MeshBuilder,
    zs: &[f32],
    u0: f32,
    u1: f32,
    sample: impl Fn(f32, f32, bool) -> Vec3,
) {
    let us: Vec<f32> = (0..=12_usize)
        .map(|i| {
            let f = 0.5 - 0.5 * (PI * i as f32 / 12.0).cos();
            u0 + (u1 - u0) * f
        })
        .collect();
    let rt: Vec<Vec<Vec3>> = zs
        .iter()
        .map(|&z| us.iter().map(|&u| sample(z, u, true)).collect())
        .collect();
    let lt: Vec<Vec<Vec3>> = zs
        .iter()
        .map(|&z| us.iter().map(|&u| sample(z, u, false)).collect())
        .collect();
    mesh.loft_open(&rt, Inside::Point(Vec3::new(-10.0, -0.4, 0.0)));
    mesh.loft_open(&lt, Inside::Point(Vec3::new(10.0, -0.4, 0.0)));
    cap_strip_ends(mesh, &rt, &lt, Vec3::Z);
}

fn cap_strip_ends(mesh: &mut MeshBuilder, hi: &[Vec<Vec3>], lo: &[Vec<Vec3>], span_axis: Vec3) {
    for (pair, dir) in [
        (hi.first().zip(lo.first()), -span_axis),
        (hi.last().zip(lo.last()), span_axis),
    ] {
        if let Some((h, l)) = pair {
            let ring: Vec<Vec3> = h.iter().chain(l.iter().rev()).copied().collect();
            mesh.polygon(&ring, dir);
        }
    }
}

fn lin_space(a: f32, b: f32, steps: usize) -> Vec<f32> {
    (0..=steps)
        .map(|i| a + (b - a) * (i as f32 / steps.max(1) as f32))
        .collect()
}
