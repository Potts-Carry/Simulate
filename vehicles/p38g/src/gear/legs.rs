//! AN 01-75FF-2 figures 79 and 88 for the main and nose leg topology.
//! Diameters, collars and link profiles estimated from USMC 127-GR-8-72001.
use super::{NOSE_TYRE_HALF_WIDTH_M, motion::Leg, nose_fork};
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, part};
use crate::stations::{CHROME_OLEO, GEAR_ALUMINIUM, PANEL_BLACK};
use glam::{DMat4, Vec3};

pub(super) fn build(prims: &mut Vec<P38MeshPrim>, leg: Leg) {
    let rest = DMat4::from_translation(leg.pivot.as_dvec3());
    let mut add = |leaf: &str, mesh: MeshBuilder, material| {
        prims.push(part(
            &format!("/P38g/Gear/{}{leaf}", leg.name),
            P38PartRole::GearStruts,
            material,
            rest,
            mesh,
        ))
    };
    let end = leg.tube_end();
    let shoe = leg.shoe();
    let dir = leg.axis().normalize();
    let nose = leg.side == 0.0;
    let (radius, stem) = if nose { (0.055, 0.036) } else { (0.066, 0.045) };
    let [a, k, b] = leg.pins();
    let mut cylinder = MeshBuilder::new();
    cylinder.tube(Vec3::ZERO, end, radius, radius, 32);
    for (s, t, r) in [
        (0.00, 0.026, 1.18),
        (0.038, 0.055, 1.07),
        (0.083, 0.095, 1.055),
    ] {
        cylinder.tube(end - dir * s, end - dir * t, r * radius, r * radius, 32);
    }
    cylinder.tube(end, a, 0.030, 0.022, 20);
    cylinder.tube(-Vec3::X * 0.085, Vec3::X * 0.085, radius, radius, 24);
    add_cylinder_fittings(&mut cylinder, leg, end, dir, radius, nose);
    let mut piston = MeshBuilder::new();
    piston.tube(end - dir * 0.025, shoe, stem, stem, 32);
    let mut truck = MeshBuilder::new();
    piston.tube(shoe, b, 0.028, 0.019, 16);
    piston.tube(
        shoe - dir * 0.037,
        shoe + dir * 0.026,
        stem + 0.016,
        stem + 0.016,
        32,
    );
    let axle = leg.axle - leg.pivot;
    if nose {
        nose_fork(&mut truck, shoe, axle, -(NOSE_TYRE_HALF_WIDTH_M + 0.055));
    } else {
        let x = Vec3::X * leg.side;
        truck.tube(shoe - x * 0.033, axle + x * 0.02, 0.043, 0.043, 24);
        truck.tube(shoe - x * 0.042, shoe - x * 0.033, 0.024, 0.024, 6);
        let brake = axle - x * 0.139;
        truck.tube(brake - x * 0.027, brake + x * 0.008, 0.105, 0.118, 40);
        truck.tube(brake - x * 0.038, brake - x * 0.027, 0.069, 0.080, 32);
        // Hydraulic brake inlet manifold fitting on the aft face of the backing plate.
        let port = brake - x * 0.035 - Vec3::Y * 0.075 + Vec3::Z * 0.045;
        truck.tube(port - x * 0.014, port + x * 0.012, 0.011, 0.011, 10);
        truck.tube(port - x * 0.014, port - x * 0.026, 0.008, 0.008, 6);
    }
    let (barrel, rod) = drag(leg);
    add("Strut", cylinder, GEAR_ALUMINIUM);
    add("Truck", truck, GEAR_ALUMINIUM);
    add("Piston", piston, CHROME_OLEO);
    add("UpperLink", link(a, k, true), GEAR_ALUMINIUM);
    add("LowerLink", link(b, k, false), GEAR_ALUMINIUM);
    add("DragBarrel", barrel, GEAR_ALUMINIUM);
    add("DragRod", rod, CHROME_OLEO);
    if !nose {
        add("BrakeLine", brake_hose(leg, a, k, b, axle), PANEL_BLACK);
    }
}

fn add_cylinder_fittings(
    cylinder: &mut MeshBuilder,
    leg: Leg,
    end: Vec3,
    dir: Vec3,
    radius: f32,
    nose: bool,
) {
    if nose {
        // Transverse shimmy damper, projecting piston, and mounting boss.
        let at = end + Vec3::new(0.0, 0.066, 0.034);
        cylinder.tube(at - Vec3::X * 0.045, at + Vec3::X * 0.099, 0.026, 0.026, 24);
        cylinder.tube(at + Vec3::X * 0.099, at + Vec3::X * 0.161, 0.012, 0.012, 16);
        cylinder.tube(at + Vec3::X * 0.159, at + Vec3::X * 0.172, 0.018, 0.018, 12);
        cylinder.tube(end + Vec3::new(0.0, 0.042, 0.034), at, 0.016, 0.016, 12);
        // Steering linkage rod down to the collar lug.
        cylinder.tube(
            at + Vec3::X * 0.155,
            end + Vec3::new(0.062, 0.018, -0.020),
            0.007,
            0.007,
            10,
        );
    } else {
        cylinder.tube(
            -Vec3::X * leg.side * 0.092,
            0.40 * leg.axis(),
            0.024,
            0.024,
            16,
        );
        // Hydraulic brake-line clamp bands along the main oleo barrel.
        for frac in [0.18_f32, 0.42, 0.56] {
            let p = leg.axis() * frac;
            cylinder.tube(
                p - dir * 0.008,
                p + dir * 0.008,
                radius * 1.08,
                radius * 1.08,
                20,
            );
        }
        // Jacking pad lug boss at the lower end of the main oleo cylinder.
        let lug = end - dir * 0.06 + Vec3::Y * 0.065;
        cylinder.tube(end - dir * 0.06, lug, 0.020, 0.016, 12);
        cylinder.tube(
            lug - Vec3::Z * 0.014,
            lug + Vec3::Z * 0.014,
            0.014,
            0.014,
            12,
        );
    }
}

fn brake_hose(leg: Leg, a: Vec3, k: Vec3, b: Vec3, axle: Vec3) -> MeshBuilder {
    let mut hose = MeshBuilder::new();
    let x = Vec3::X * leg.side;
    let path = [
        -x * 0.052 - Vec3::Y * 0.048,
        leg.axis() * 0.28 - x * 0.050 - Vec3::Y * 0.056,
        a - x * 0.036 - Vec3::Y * 0.014,
        k - x * 0.040 - Vec3::Y * 0.018,
        b - x * 0.036 - Vec3::Y * 0.012,
        axle - x * 0.178 - Vec3::Y * 0.075 + Vec3::Z * 0.045,
    ];
    crate::cockpit_controls::sweep(&mut hose, &path, 0.0065, Vec3::Y, 10);
    hose
}

fn link(at: Vec3, knee: Vec3, outer: bool) -> MeshBuilder {
    let mut m = MeshBuilder::new();
    for side in [-1.0, 1.0] {
        let x = Vec3::X * side;
        let start = at + x * 0.026;
        let end = knee + x * if outer { 0.031 } else { 0.012 };
        m.tube(start, end, 0.014, 0.009, 12);
        for p in [start, end] {
            m.tube(p - x * 0.009, p + x * 0.009, 0.018, 0.018, 20);
        }
    }
    for p in [at, knee].into_iter().take(if outer { 2 } else { 1 }) {
        m.tube(p - Vec3::X * 0.041, p + Vec3::X * 0.041, 0.010, 0.010, 16);
        for side in [-1.0, 1.0] {
            let x = Vec3::X * side;
            m.tube(p + x * 0.040, p + x * 0.048, 0.013, 0.013, 6);
        }
    }
    m
}

fn drag(leg: Leg) -> (MeshBuilder, MeshBuilder) {
    let mut barrel = MeshBuilder::new();
    let mut rod = MeshBuilder::new();
    let [anchor, shoe] = leg.drag();
    let mid = anchor.lerp(shoe, 0.50);
    let dir = (shoe - anchor).normalize();
    for side in [-1.0, 1.0] {
        let offset = Vec3::X * side * 0.043;
        barrel.tube(anchor + offset, mid + offset, 0.026, 0.026, 20);
        barrel.tube(mid + offset - dir * 0.040, mid + offset, 0.031, 0.031, 20);
        rod.tube(mid + offset - dir * 0.018, shoe + offset, 0.016, 0.016, 16);
    }
    for (m, p) in [(&mut barrel, anchor), (&mut rod, shoe)] {
        m.tube(p - Vec3::X * 0.076, p + Vec3::X * 0.076, 0.030, 0.030, 20);
    }
    (barrel, rod)
}
