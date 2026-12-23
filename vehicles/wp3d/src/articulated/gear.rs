//! Dual-wheel tricycle landing gear assemblies for the Lockheed WP-3D Orion:
//! - Nose leg (`FS 265`, `WL 43.2`): dual `28×7.7` grooved tires, gloss-white hubs,
//!   shock cylinder, steering collar & actuators, chrome oleo piston, torque scissor links,
//!   forward drag brace, hydraulic hoses, and twin strut-mounted taxi/landing lights.
//! - Main legs (`FS 621`, `BL ±187`, `WL 42.1`): dual `40×14` heavy grooved tires per leg,
//!   gloss-white hubs, multi-disc brake packs, heavy shock strut, chrome oleo piston,
//!   torque links, forward drag strut, lateral side stay, and hydraulic brake hoses.

use std::f32::consts::TAU;

use glam::{DMat4, Vec3};

mod wheels;

use crate::mesh::{MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, glowing, part};
use crate::powerplant::{CHROME_OLEO, GUNMETAL};
use crate::stations::{BARE_ALUMINUM, GEAR_STRUT_WHITE, PROP_BOOT_BLACK};

use super::motion::Leg;
use wheels::{
    MAIN_DUAL_HALF_SPACING_M, MAIN_TYRE_HALF_W_M, MAIN_TYRE_RADIUS_M, NOSE_DUAL_HALF_SPACING_M,
    NOSE_TYRE_HALF_W_M, NOSE_TYRE_RADIUS_M, build_dual_wheels,
};

/// Builds nose and left/right main landing-gear struts, dual wheels, brakes, and lights.
pub(super) fn build_tricycle_gear(prims: &mut Vec<Wp3dMeshPrim>) {
    build_nose_assembly(prims);
    build_main_assembly(prims, -1.0, Wp3dPartRole::WheelLeft);
    build_main_assembly(prims, 1.0, Wp3dPartRole::WheelRight);
}

fn build_nose_assembly(prims: &mut Vec<Wp3dMeshPrim>) {
    let leg = Leg::nose();
    build_leg_mechanism(prims, leg, true);
    build_nose_taxi_lights(prims, leg);
    build_dual_wheels(
        prims,
        "/Wp3d/Gear/NoseWheel",
        Wp3dPartRole::NoseWheel,
        leg.axle,
        NOSE_TYRE_RADIUS_M,
        NOSE_TYRE_HALF_W_M,
        NOSE_DUAL_HALF_SPACING_M,
        8,
    );
}

fn build_main_assembly(prims: &mut Vec<Wp3dMeshPrim>, side: f32, wheel_role: Wp3dPartRole) {
    let leg = Leg::main(side);
    build_leg_mechanism(prims, leg, false);
    build_dual_wheels(
        prims,
        &format!("/Wp3d/Gear/{}", leg.wheel),
        wheel_role,
        leg.axle,
        MAIN_TYRE_RADIUS_M,
        MAIN_TYRE_HALF_W_M,
        MAIN_DUAL_HALF_SPACING_M,
        12,
    );
}

fn build_leg_mechanism(prims: &mut Vec<Wp3dMeshPrim>, leg: Leg, nose: bool) {
    let rest = DMat4::from_translation(leg.pivot.as_dvec3());
    let mut add = |suffix: &str, mesh: MeshBuilder, mat| {
        prims.push(part(
            &format!("/Wp3d/Gear/{}{suffix}", leg.name),
            Wp3dPartRole::GearStruts,
            mat,
            rest,
            mesh,
        ));
    };
    let end = leg.tube_end();
    let shoe = leg.shoe();
    let dir = leg.axis().normalize();
    let axle = leg.axle - leg.pivot;
    let [a, k, b] = leg.pins();

    let cylinder = build_shock_cylinder(leg, end, dir, a, nose);
    let piston = build_oleo_piston(end, shoe, dir, b, nose);
    let truck = build_axle_truck(shoe, axle, nose);
    let (drag_barrel, drag_rod) = build_drag_brace(leg, nose);

    add("Strut", cylinder, GEAR_STRUT_WHITE);
    add("Piston", piston, CHROME_OLEO);
    add("Truck", truck, GEAR_STRUT_WHITE);
    add(
        "UpperLink",
        build_scissor_link(a, k, true, nose),
        GEAR_STRUT_WHITE,
    );
    add(
        "LowerLink",
        build_scissor_link(b, k, false, nose),
        GEAR_STRUT_WHITE,
    );
    add("DragBarrel", drag_barrel, GEAR_STRUT_WHITE);
    add("DragRod", drag_rod, CHROME_OLEO);
    add(
        "HydLine",
        build_hydraulic_hose(leg, a, k, b, axle, nose),
        PROP_BOOT_BLACK,
    );
    if !nose {
        add("Brakes", build_main_brake_packs(axle), GUNMETAL);
        add("SideStay", build_main_side_stay(leg), GEAR_STRUT_WHITE);
    }
}

fn build_shock_cylinder(
    leg: Leg,
    end: Vec3,
    dir: Vec3,
    upper_pin: Vec3,
    nose: bool,
) -> MeshBuilder {
    let (rad, cross_half) = if nose {
        (0.072_f32, 0.24_f32)
    } else {
        (0.095_f32, 0.34_f32)
    };
    let mut cyl = MeshBuilder::new();
    // Main upper oleo cylinder barrel & forged trunnion cross-beam.
    cyl.tube(Vec3::ZERO, end, rad * 1.06, rad, 28);
    cyl.tube(
        -Vec3::X * cross_half,
        Vec3::X * cross_half,
        rad * 0.92,
        rad * 0.92,
        24,
    );
    for (s, t, k) in [
        (0.00_f32, 0.04, 1.22_f32),
        (0.06, 0.09, 1.12),
        (0.14, 0.17, 1.08),
    ] {
        cyl.tube(end - dir * s, end - dir * t, rad * k, rad * k, 28);
    }
    cyl.tube(end, upper_pin, rad * 0.48, rad * 0.36, 16);
    if nose {
        // Dual hydraulic steering actuator cylinders & steering collar flanking nose barrel.
        let steer_z = end * 0.72;
        for sx in [-1.0_f32, 1.0] {
            let p0 = steer_z + Vec3::new(sx * 0.115, 0.04, 0.14);
            let p1 = steer_z + Vec3::new(sx * 0.088, 0.08, -0.08);
            cyl.tube(p0, p1, 0.026, 0.026, 14);
            cyl.tube(
                p1,
                end + Vec3::new(sx * 0.075, 0.055, 0.02),
                0.015,
                0.015,
                12,
            );
        }
        cyl.tube(
            end - dir * 0.12 - Vec3::X * 0.11,
            end - dir * 0.12 + Vec3::X * 0.11,
            0.032,
            0.032,
            16,
        );
    } else {
        // Jacking pad boss & hydraulic brake-line clamp bands on heavy main cylinder.
        for frac in [0.22_f32, 0.44, 0.68] {
            let p = end * frac;
            cyl.tube(p - dir * 0.012, p + dir * 0.012, rad * 1.10, rad * 1.10, 20);
        }
        let lug = end - dir * 0.08 + Vec3::Y * 0.10;
        cyl.tube(end - dir * 0.08, lug, 0.030, 0.024, 12);
        cyl.tube(
            lug - Vec3::Z * 0.022,
            lug + Vec3::Z * 0.022,
            0.022,
            0.022,
            12,
        );
        let _ = leg;
    }
    cyl
}

fn build_oleo_piston(end: Vec3, shoe: Vec3, dir: Vec3, lower_pin: Vec3, nose: bool) -> MeshBuilder {
    let stem = if nose { 0.050_f32 } else { 0.068_f32 };
    let mut piston = MeshBuilder::new();
    piston.tube(end - dir * 0.04, shoe, stem, stem, 28);
    piston.tube(
        shoe - dir * 0.045,
        shoe + dir * 0.035,
        stem + 0.022,
        stem + 0.022,
        24,
    );
    piston.tube(shoe, lower_pin, stem * 0.56, stem * 0.40, 16);
    piston
}

fn build_axle_truck(shoe: Vec3, axle: Vec3, nose: bool) -> MeshBuilder {
    let mut truck = MeshBuilder::new();
    let (half_span, axle_r) = if nose {
        (NOSE_DUAL_HALF_SPACING_M + 0.035, 0.038_f32)
    } else {
        (MAIN_DUAL_HALF_SPACING_M + 0.045, 0.056_f32)
    };
    // Central forged lower yoke dropping from oleo shoe to dual-wheel axle beam.
    truck.tube(shoe, axle, axle_r * 1.45, axle_r * 1.35, 24);
    truck.tube(
        axle - Vec3::X * half_span,
        axle + Vec3::X * half_span,
        axle_r,
        axle_r,
        24,
    );
    // Forged gusset webs bracing the axle beam to the lower oleo collar.
    for sx in [-1.0_f32, 1.0] {
        truck.tube(
            shoe + Vec3::X * (sx * axle_r * 0.7),
            axle + Vec3::X * (sx * half_span * 0.52),
            axle_r * 0.52,
            axle_r * 0.42,
            14,
        );
    }
    // Tow-bar attachment lugs on nose axle yoke (clearly visible in `ext_05`).
    if nose {
        for sx in [-1.0_f32, 1.0] {
            let lug = axle + Vec3::new(sx * 0.065, 0.085, 0.015);
            truck.tube(axle + Vec3::X * (sx * 0.065), lug, 0.018, 0.014, 10);
        }
    }
    truck
}

fn build_main_brake_packs(axle: Vec3) -> MeshBuilder {
    let mut brakes = MeshBuilder::new();
    for sx in [-1.0_f32, 1.0] {
        // Multi-disc heavy hydraulic brake stack tucked against inner face of each 40x14 wheel.
        let inner_x = sx * (MAIN_DUAL_HALF_SPACING_M - MAIN_TYRE_HALF_W_M * 0.85);
        let p0 = axle + Vec3::X * (inner_x - sx * 0.085);
        let p1 = axle + Vec3::X * (inner_x + sx * 0.015);
        brakes.tube(p0, p1, 0.215, 0.228, 32);
        brakes.tube(p0 - Vec3::X * (sx * 0.025), p0, 0.145, 0.165, 24);
        // 4 circumferential hydraulic brake piston housings around the torque plate.
        for k in 0..4_u32 {
            let a = TAU * (k as f32 + 0.5) / 4.0;
            let c = p0 + Vec3::new(0.0, a.cos() * 0.17, a.sin() * 0.17);
            brakes.tube(
                c - Vec3::X * (sx * 0.032),
                c + Vec3::X * (sx * 0.012),
                0.028,
                0.028,
                12,
            );
        }
    }
    brakes
}

fn build_main_side_stay(leg: Leg) -> MeshBuilder {
    let mut stay = MeshBuilder::new();
    let anchor = Vec3::new(-leg.side * 0.42, 0.18, 0.08);
    let knee = leg.axis() * 0.46 + Vec3::new(-leg.side * 0.14, 0.05, 0.0);
    let attach = leg.axis() * 0.50;
    stay.tube(anchor, knee, 0.026, 0.024, 14);
    stay.tube(knee, attach, 0.024, 0.028, 14);
    stay.tube(
        knee - Vec3::Y * 0.028,
        knee + Vec3::Y * 0.028,
        0.032,
        0.032,
        14,
    );
    stay
}

fn build_scissor_link(at: Vec3, knee: Vec3, outer: bool, nose: bool) -> MeshBuilder {
    let mut m = MeshBuilder::new();
    let half_w = if nose { 0.034_f32 } else { 0.048_f32 };
    let r_arm = if nose { 0.016_f32 } else { 0.022_f32 };
    for side in [-1.0_f32, 1.0] {
        let x = Vec3::X * side;
        let start = at + x * half_w;
        let end = knee + x * if outer { half_w * 1.15 } else { half_w * 0.55 };
        m.tube(start, end, r_arm, r_arm * 0.72, 12);
        for p in [start, end] {
            m.tube(p - x * 0.012, p + x * 0.012, r_arm * 1.32, r_arm * 1.32, 16);
        }
    }
    for p in [at, knee].into_iter().take(if outer { 2 } else { 1 }) {
        m.tube(
            p - Vec3::X * (half_w * 1.45),
            p + Vec3::X * (half_w * 1.45),
            r_arm * 0.75,
            r_arm * 0.75,
            14,
        );
    }
    m
}

fn build_drag_brace(leg: Leg, nose: bool) -> (MeshBuilder, MeshBuilder) {
    let mut barrel = MeshBuilder::new();
    let mut rod = MeshBuilder::new();
    let [anchor, collar] = leg.drag();
    let mid = anchor.lerp(collar, 0.52);
    let dir = (collar - anchor).normalize();
    let (half_x, r_b, r_r) = if nose {
        (0.068_f32, 0.028_f32, 0.018_f32)
    } else {
        (0.095, 0.038, 0.025)
    };
    for sx in [-1.0_f32, 1.0] {
        let off = Vec3::X * (sx * half_x);
        barrel.tube(anchor + off, mid + off, r_b, r_b, 16);
        barrel.tube(
            mid + off - dir * 0.045,
            mid + off,
            r_b * 1.18,
            r_b * 1.18,
            16,
        );
        rod.tube(mid + off - dir * 0.025, collar + off, r_r, r_r, 14);
    }
    barrel.tube(
        anchor - Vec3::X * (half_x * 1.5),
        anchor + Vec3::X * (half_x * 1.5),
        r_b * 1.15,
        r_b * 1.15,
        16,
    );
    rod.tube(
        collar - Vec3::X * (half_x * 1.4),
        collar + Vec3::X * (half_x * 1.4),
        r_b,
        r_b,
        16,
    );
    (barrel, rod)
}

fn build_hydraulic_hose(
    leg: Leg,
    a: Vec3,
    k: Vec3,
    b: Vec3,
    axle: Vec3,
    nose: bool,
) -> MeshBuilder {
    let mut hose = MeshBuilder::new();
    let sx = if nose { 1.0_f32 } else { -leg.side };
    let path = [
        Vec3::new(sx * 0.06, -0.05, -0.05),
        leg.axis() * 0.30 + Vec3::new(sx * 0.075, -0.06, 0.0),
        a + Vec3::new(sx * 0.055, 0.0, 0.0),
        k + Vec3::new(sx * 0.060, 0.0, 0.0),
        b + Vec3::new(sx * 0.055, 0.0, 0.0),
        axle + Vec3::new(sx * if nose { 0.05 } else { 0.22 }, -0.04, 0.05),
    ];
    hose.conduit(&path, 0.009, 8);
    hose
}

/// Twin strut-mounted taxi and landing lights on the nose gear shock cylinder (`ext_05`).
fn build_nose_taxi_lights(prims: &mut Vec<Wp3dMeshPrim>, leg: Leg) {
    let rest = DMat4::from_translation(leg.pivot.as_dvec3());
    let base = leg.axis() * 0.34 + Vec3::Y * 0.115;
    let mut housings = MeshBuilder::new();
    let mut lenses = MeshBuilder::new();
    // Cross-bar mounting bracket clamped to the nose shock cylinder.
    housings.tube(
        base - Vec3::X * 0.135,
        base + Vec3::X * 0.135,
        0.014,
        0.014,
        12,
    );
    housings.tube(leg.axis() * 0.34, base, 0.022, 0.018, 12);
    for sx in [-1.0_f32, 1.0] {
        let lamp = base + Vec3::X * (sx * 0.115);
        housings.revolve(
            lamp,
            Vec3::Y,
            &[
                [-0.075, 0.020],
                [-0.045, 0.064],
                [0.015, 0.072],
                [0.022, 0.066],
                [0.015, 0.060],
            ],
            20,
        );
        lenses.revolve(
            lamp,
            Vec3::Y,
            &[[0.015, 0.060], [0.026, 0.036], [0.030, 0.0]],
            20,
        );
    }
    prims.push(part(
        "/Wp3d/Gear/NoseTaxiLightHousing",
        Wp3dPartRole::GearStruts,
        BARE_ALUMINUM,
        rest,
        housings,
    ));
    prims.push(part(
        "/Wp3d/Gear/NoseTaxiLightLenses",
        Wp3dPartRole::LandingLight,
        glowing([1.0, 0.96, 0.86], [2.4, 2.2, 1.8]),
        rest,
        lenses,
    ));
}
