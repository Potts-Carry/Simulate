//! Control-surface external hardware: under-wing Fowler flap track fairings ("canoes"),
//! fixed hinge clevis brackets, moving under-aileron external mass-balance horns &
//! teardrop weights, and trim-tab actuator rods/fairings on ailerons, elevator, and rudders.

use glam::{DMat4, DVec3, Vec3};

use super::{AILERON, GAP, INNER, OUTER, hinge, wing_edge};
use crate::drawing::{ELEVATOR_CHORD_IN, INCH_M};
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, aerofoil, fixed, part};
use crate::stations::{
    BOOM_X, ELEVATOR_HINGE_Y, GUNMETAL, HTAIL_Z, NEUTRAL_GRAY, RUDDER_HINGE_Y, interpolate_fin,
    wing_station, wing_surface_point,
};

pub(super) fn build(prims: &mut Vec<P38MeshPrim>) {
    build_fowler_canoes(prims);
    build_cove_gap_seals(prims);
    build_aileron_hardware(prims);
    build_empennage_hardware(prims);
}

/// Thin upper wing-cove shroud lip along the fixed rear-spar edge ahead of the 4 Fowler
/// flaps and 2 ailerons so macro closeups show a crisp sheet-metal cove seal.
fn build_cove_gap_seals(prims: &mut Vec<P38MeshPrim>) {
    let mut seals = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        for ((lo, hi), is_aileron) in [(INNER, false), (OUTER, false), (AILERON, true)] {
            const STEPS: usize = 8;
            let rows: Vec<Vec<Vec3>> = (0..=STEPS)
                .map(|i| {
                    let x = side * (lo + (hi - lo) * (i as f32 / STEPS as f32));
                    let h = hinge(x, is_aileron);
                    let p0 = wing_surface_point(x, (h - 0.014).max(0.55), true);
                    let p1 = wing_surface_point(x, (h + 0.004).min(0.98), true);
                    vec![p0 + Vec3::Z * 0.0018, p1 + Vec3::Z * 0.0012]
                })
                .collect();
            seals.loft_open(&rows, Inside::Point(Vec3::new(0.0, -0.4, -4.0)));
        }
    }
    prims.push(fixed(
        "/P38g/Wing/CoveSeals",
        P38PartRole::WingStructure,
        crate::stations::OLIVE_DRAB,
        seals,
    ));
}

fn build_fowler_canoes(prims: &mut Vec<P38MeshPrim>) {
    let mut canoes = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        for (lo, hi) in [INNER, OUTER] {
            let x_mid = 0.5 * (lo + hi) * side;
            let half = 0.5 * (hi - lo) - GAP;
            for s in [-1.0_f32, 1.0] {
                let x = x_mid + s * (half - 0.105);
                let u_h = hinge(x, false);
                let p_front = wing_surface_point(x, (u_h - 0.18).max(0.35), false);
                let p_hinge = wing_surface_point(x, u_h, false);
                let len = (p_front.y - p_hinge.y).max(0.36) + 0.16;
                // Streamlined teardrop track fairing canoe hugging the lower wing skin.
                let rings: Vec<Vec<Vec3>> = [
                    (0.0_f32, 0.004_f32, 0.004_f32, 0.0_f32),
                    (0.14, 0.022, 0.026, -0.018),
                    (0.45, 0.028, 0.036, -0.026),
                    (0.75, 0.024, 0.032, -0.022),
                    (0.92, 0.014, 0.018, -0.012),
                    (1.00, 0.004, 0.005, -0.004),
                ]
                .into_iter()
                .map(|(t, rx, rz, dz)| {
                    let y = p_front.y - t * len;
                    let z = p_front.z + (p_hinge.z - p_front.z) * t.min(1.0) + dz;
                    (0..12)
                        .map(|i| {
                            let a = std::f32::consts::TAU * i as f32 / 12.0;
                            Vec3::new(x + rx * a.cos(), y, z + rz * a.sin())
                        })
                        .collect()
                })
                .collect();
                canoes.loft(&rings, true, Inside::Axis);
            }
        }
    }
    prims.push(fixed(
        "/P38g/Wing/FowlerCanoes",
        P38PartRole::WingStrut,
        NEUTRAL_GRAY,
        canoes,
    ));
}

fn build_aileron_hardware(prims: &mut Vec<P38MeshPrim>) {
    let mut fixed_hinges = MeshBuilder::new();
    for (name, side) in [
        ("AileronLeftHardware", -1.0_f32),
        ("AileronRightHardware", 1.0),
    ] {
        let (lo, hi) = AILERON;
        let x_mid = 0.5 * (lo + hi) * side;
        let half = 0.5 * (hi - lo) - GAP;
        for frac in [-0.72_f32, 0.0, 0.72] {
            let hx = x_mid + frac * half;
            let p_lo = wing_surface_point(hx, 0.69, false);
            for dx in [-0.012_f32, 0.012] {
                fixed_hinges.slab(
                    p_lo + Vec3::new(dx, -0.014, -0.014),
                    Vec3::X * 0.004,
                    Vec3::Y * 0.024,
                    Vec3::Z * 0.016,
                );
            }
            fixed_hinges.tube(
                p_lo + Vec3::new(-0.018, -0.020, -0.018),
                p_lo + Vec3::new(0.018, -0.020, -0.018),
                0.0045,
                0.0045,
                8,
            );
        }
        prims.push(build_aileron_moving_hw(name, x_mid, half));
    }
    prims.push(fixed(
        "/P38g/Wing/AileronHinges",
        P38PartRole::WingStrut,
        GUNMETAL,
        fixed_hinges,
    ));
}

fn build_aileron_moving_hw(name: &str, x_mid: f32, half: f32) -> P38MeshPrim {
    let nose = |x| wing_edge(x, true, 0.0, true);
    let pivot = nose(x_mid);
    let axis = (nose(x_mid + half) - nose(x_mid - half)).normalize();
    let mut moving = MeshBuilder::new();
    // Two external under-aileron aerodynamic mass-balance arms & streamlined weights.
    for frac in [-0.46_f32, 0.46] {
        let bx = x_mid + frac * half;
        let base = wing_edge(bx, true, 0.14, false) - pivot;
        let arm_tip = base + Vec3::new(0.0, 0.105, -0.088);
        let arm_sections: Vec<Vec<Vec3>> = [0.0_f32, 0.5, 1.0]
            .into_iter()
            .map(|t| {
                let p = base.lerp(arm_tip, t);
                aerofoil(
                    p + Vec3::Y * 0.024,
                    Vec3::new(0.0, -0.048 * (1.0 - 0.25 * t), 0.0),
                    Vec3::new(0.0055, 0.0, 0.0),
                )
            })
            .collect();
        moving.loft(&arm_sections, true, Inside::Axis);
        moving.ellipsoid(arm_tip, Vec3::new(0.016, 0.072, 0.016), 14, 8);
    }
    // Aileron trim-tab actuator fairing & pushrod bridging to the trim tab underside.
    let (_, te, ..) = wing_station(x_mid);
    let tab_hinge_y = te + 0.10 - pivot.y;
    let under_z = wing_edge(x_mid, true, 0.72, false).z - pivot.z;
    moving.ellipsoid(
        Vec3::new(0.0, tab_hinge_y + 0.045, under_z - 0.006),
        Vec3::new(0.012, 0.042, 0.010),
        10,
        6,
    );
    moving.tube(
        Vec3::new(0.0, tab_hinge_y + 0.025, under_z - 0.011),
        Vec3::new(0.0, tab_hinge_y - 0.036, under_z - 0.014),
        0.0038,
        0.0038,
        8,
    );
    moving.slab(
        Vec3::new(0.0, tab_hinge_y - 0.038, under_z - 0.006),
        Vec3::X * 0.004,
        Vec3::Y * 0.010,
        Vec3::Z * 0.012,
    );
    // Piano hinge barrel along the swept aileron trim-tab hinge line (`x = x_mid ± 0.24`).
    let h0 = Vec3::new(
        -0.235,
        wing_station(x_mid - 0.235).1 + 0.10 - pivot.y,
        wing_edge(x_mid - 0.235, true, 0.72, false).z - pivot.z - 0.002,
    );
    let h1 = Vec3::new(
        0.235,
        wing_station(x_mid + 0.235).1 + 0.10 - pivot.y,
        wing_edge(x_mid + 0.235, true, 0.72, false).z - pivot.z - 0.002,
    );
    moving.tube(h0, h1, 0.0032, 0.0032, 8);
    let mut prim = part(
        &format!("/P38g/Wing/{name}"),
        P38PartRole::CabinExterior,
        GUNMETAL,
        DMat4::from_translation(pivot.as_dvec3()),
        moving,
    );
    prim.custom_hinge_axis = Some(axis.as_dvec3());
    prim
}

fn build_empennage_hardware(prims: &mut Vec<P38MeshPrim>) {
    let mut fixed_hinges = MeshBuilder::new();
    for hx in [-2.85_f32, -1.75, -0.55, 0.55, 1.75, 2.85] {
        for dx in [-0.010_f32, 0.010] {
            fixed_hinges.slab(
                Vec3::new(hx + dx, ELEVATOR_HINGE_Y + 0.004, HTAIL_Z - 0.022),
                Vec3::X * 0.004,
                Vec3::Y * 0.022,
                Vec3::Z * 0.014,
            );
        }
        fixed_hinges.tube(
            Vec3::new(hx - 0.016, ELEVATOR_HINGE_Y - 0.002, HTAIL_Z - 0.024),
            Vec3::new(hx + 0.016, ELEVATOR_HINGE_Y - 0.002, HTAIL_Z - 0.024),
            0.004,
            0.004,
            8,
        );
    }
    prims.push(build_elevator_trim_hardware());
    for (name, side) in [
        ("RudderLeftHardware", -1.0_f32),
        ("RudderRightHardware", 1.0),
    ] {
        let bx = side * BOOM_X;
        for hz in [0.05_f32, 0.72, 1.38] {
            let (_, _, half_t) = interpolate_fin(hz);
            let off_x = half_t * 0.35;
            for face in [-1.0_f32, 1.0] {
                for dz in [-0.011_f32, 0.011] {
                    fixed_hinges.slab(
                        Vec3::new(bx + face * off_x, RUDDER_HINGE_Y + 0.006, hz + dz),
                        Vec3::X * 0.012,
                        Vec3::Y * 0.020,
                        Vec3::Z * 0.004,
                    );
                }
            }
            // Vertical rudder hinge pin bridging the upper and lower clevis lugs.
            fixed_hinges.tube(
                Vec3::new(bx, RUDDER_HINGE_Y, hz - 0.018),
                Vec3::new(bx, RUDDER_HINGE_Y, hz + 0.018),
                0.0045,
                0.0045,
                8,
            );
        }
        prims.push(build_rudder_trim_hardware(name, side, bx));
    }
    prims.push(fixed(
        "/P38g/Empennage/ControlHinges",
        P38PartRole::CabinExterior,
        GUNMETAL,
        fixed_hinges,
    ));
}

fn build_elevator_trim_hardware() -> P38MeshPrim {
    let mut elev_hw = MeshBuilder::new();
    let tab_y = -(ELEVATOR_CHORD_IN - 5.25) * INCH_M;
    for tx in [-0.36_f32, 0.36] {
        elev_hw.ellipsoid(
            Vec3::new(tx, tab_y + 0.048, -0.018),
            Vec3::new(0.012, 0.044, 0.010),
            10,
            6,
        );
        elev_hw.tube(
            Vec3::new(tx, tab_y + 0.026, -0.022),
            Vec3::new(tx, tab_y - 0.036, -0.020),
            0.0038,
            0.0038,
            8,
        );
        elev_hw.slab(
            Vec3::new(tx, tab_y - 0.038, -0.012),
            Vec3::X * 0.004,
            Vec3::Y * 0.010,
            Vec3::Z * 0.011,
        );
    }
    // Piano hinge barrel along the central 47.7-in elevator trim tab hinge line.
    elev_hw.tube(
        Vec3::new(-0.59, tab_y, -0.014),
        Vec3::new(0.59, tab_y, -0.014),
        0.0034,
        0.0034,
        8,
    );
    let mut elev_prim = part(
        "/P38g/Empennage/ElevatorHardware",
        P38PartRole::CabinExterior,
        GUNMETAL,
        DMat4::from_translation(Vec3::new(0.0, ELEVATOR_HINGE_Y, HTAIL_Z).as_dvec3()),
        elev_hw,
    );
    elev_prim.custom_hinge_axis = Some(DVec3::X);
    elev_prim
}

fn build_rudder_trim_hardware(name: &str, side: f32, bx: f32) -> P38MeshPrim {
    let mut rud_hw = MeshBuilder::new();
    let face = -side;
    rud_hw.ellipsoid(
        Vec3::new(face * 0.022, -0.43, 0.02),
        Vec3::new(0.010, 0.040, 0.012),
        10,
        6,
    );
    rud_hw.tube(
        Vec3::new(face * 0.026, -0.45, 0.02),
        Vec3::new(face * 0.022, -0.52, 0.02),
        0.0038,
        0.0038,
        8,
    );
    rud_hw.slab(
        Vec3::new(face * 0.014, -0.522, 0.02),
        Vec3::X * 0.010,
        Vec3::Y * 0.010,
        Vec3::Z * 0.004,
    );
    // Vertical piano hinge barrel along the rudder trim tab (`z_world = 0.22..0.62`, local `-0.18..+0.22`).
    rud_hw.tube(
        Vec3::new(face * 0.012, -0.48, -0.175),
        Vec3::new(face * 0.012, -0.48, 0.215),
        0.0032,
        0.0032,
        8,
    );
    let mut rud_prim = part(
        &format!("/P38g/Empennage/{name}"),
        P38PartRole::CabinExterior,
        GUNMETAL,
        DMat4::from_translation(Vec3::new(bx, RUDDER_HINGE_Y, 0.40).as_dvec3()),
        rud_hw,
    );
    rud_prim.custom_hinge_axis = Some(DVec3::Z);
    rud_prim
}
