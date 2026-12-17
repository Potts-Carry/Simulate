//! Windscreen bow hardware. The two wing views constrain the pin spacing,
//! the washers below the brow pad and the heat control. Sections hidden
//! against the extrusion and the positions of individual screws are inferred.

mod brace;
mod crown;
mod heater;
mod release;

use glam::Vec3;
pub(crate) use heater::HEAT;

use super::bow_section;
use crate::cockpit_controls::turn;
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fair_curve, fixed, mat};
use crate::stations::CANOPY_FRAME_INTERIOR;

struct Hardware {
    alloy: MeshBuilder,
    cast: MeshBuilder,
    steel: MeshBuilder,
    rubber: MeshBuilder,
    cable: MeshBuilder,
}

pub(super) fn prims(y: f32) -> Vec<P38MeshPrim> {
    let mut parts = Hardware {
        alloy: MeshBuilder::new(),
        cast: MeshBuilder::new(),
        steel: MeshBuilder::new(),
        rubber: MeshBuilder::new(),
        cable: MeshBuilder::new(),
    };
    let mut moving = Vec::new();
    for side in [-1., 1.] {
        fasteners(&mut parts, y, side);
        moving.push(handle(&mut parts, side));
        release::build(&mut parts, y, side);
        crown::arms(&mut parts, y, side);
    }
    heater::build(&mut parts);
    moving.extend(brace::prims(&mut parts));
    [
        (
            "BowHardware",
            mat([0.38, 0.37, 0.33], 0.78, 0.31),
            parts.alloy,
        ),
        (
            "CrownPull",
            mat([0.41, 0.39, 0.35], 0.78, 0.265),
            crown::loop_grip(),
        ),
        ("Castings", CANOPY_FRAME_INTERIOR, parts.cast),
        (
            "HeaterLegend",
            crate::stations::INSIGNIA_WHITE,
            heater::legend(),
        ),
        ("Linkage", mat([0.25, 0.24, 0.22], 0.86, 0.28), parts.steel),
        (
            "Grommets",
            mat([0.017, 0.016, 0.015], 0., 0.40),
            parts.rubber,
        ),
        (
            "HeatCable",
            mat([0.53, 0.49, 0.37], 0.06, 0.56),
            parts.cable,
        ),
    ]
    .into_iter()
    .map(|(name, finish, b)| {
        fixed(
            &format!("/P38g/Canopy/{name}"),
            P38PartRole::CabinInterior,
            finish,
            b,
        )
    })
    .chain([release::tabs()])
    .chain(moving)
    .collect()
}

fn fasteners(h: &mut Hardware, y: f32, side: f32) {
    for i in 0..=17 {
        let a = side * (0.042 + 1.47 * i as f32 / 17.);
        let (p, _, n) = bow_section(y, a);
        let head = p + n * 0.012 - Vec3::Y * 0.0148;
        h.alloy.screw(head, Vec3::NEG_Y, 0.0038, 39. * a);
    }
    for a in [0.39, 1.16, 1.31, 1.47, 1.54] {
        let (p, t, n) = bow_section(y, side * a);
        let centre = p + n * 0.025 - Vec3::Y * 0.015;
        h.cast
            .casting(centre, t * 0.011, n * 0.014, Vec3::Y * 0.0038, 0.0045);
        let nut = centre - Vec3::Y * 0.0037;
        h.steel
            .tube(nut, nut - Vec3::Y * 0.0015, 0.0065, 0.0065, 16);
        h.alloy.tube(
            nut - Vec3::Y * 0.0015,
            nut - Vec3::Y * 0.005,
            0.0052,
            0.005,
            6,
        );
    }
}

// Both wing photographs constrain the pivot and the stowed grip.
// The sweep axis and end travels are inferred from the two different
// handle angles in Z-4986. The pivot hardware remains on the bow.
fn handle(h: &mut Hardware, side: f32) -> P38MeshPrim {
    let (label, token, pin) = if side < 0. {
        ("Left", "latch_left", Vec3::new(-0.2798, 0.3177, 0.7548))
    } else {
        ("Right", "latch_right", Vec3::new(0.2747, 0.3168, 0.7615))
    };
    let axis = Vec3::new(-0.024 * side, -0.9997, 0.001).normalize();
    let out = Vec3::X * side;
    let mut arm = MeshBuilder::new();
    clevis(h, pin, axis, out, side);
    arm.revolve(
        pin,
        axis,
        &[
            [-0.0052, 0.0043],
            [-0.0052, 0.0077],
            [-0.0042, 0.009],
            [0.0042, 0.009],
            [0.0052, 0.0077],
            [0.0052, 0.0043],
            [-0.0052, 0.0043],
        ],
        32,
    );
    let at = |d, y, z| pin - out * d + Vec3::new(0., y, z);
    let guide = [
        at(0.0052, -0.0004, 0.0037),
        at(0.014, -0.0015, 0.0095),
        at(0.024, -0.002, 0.018),
        at(0.0392, -0.0021, 0.0338),
        at(0.050, -0.0020, 0.053),
        at(0.0534, -0.0017, 0.065),
        at(0.0535, -0.0019, 0.070),
    ];
    grip(&mut arm, &guide, axis);
    let end = at(0.0565, -0.0022, 0.0713);
    arm.casting(end, out * 0.0085, Vec3::Z * 0.0057, axis * 0.0046, 0.0055);
    let mut part = fixed(
        &format!("/P38g/Canopy/Latch{label}/Handle"),
        P38PartRole::CockpitControl,
        mat([0.57, 0.54, 0.46], 0.39, 0.31),
        arm,
    );
    part.control_joints
        .push(turn(token, pin, axis, 2.892 * side, 0.));
    part
}

fn clevis(h: &mut Hardware, pin: Vec3, axis: Vec3, out: Vec3, side: f32) {
    // Parallel cheeks keep the full width of the handle free at both stops.
    let tip = out * 0.0102 + Vec3::Z * 0.0022;
    let support = tip.reject_from_normalized(axis) * 0.5;
    let web = support.cross(axis).normalize_or(Vec3::Z) * 0.0040;
    let back = pin + support * 2.;
    h.alloy
        .tube(back - axis * 0.010, back + axis * 0.009, 0.0013, 0.0013, 12);
    let web_centre = pin + Vec3::Y * 0.0125 - out * 0.0035;
    let slope = (out - Vec3::Z * 0.34).normalize();
    let cross = (Vec3::Z + out * 0.34).normalize();
    h.cast.casting(
        web_centre,
        slope * 0.018,
        cross * 0.0081,
        Vec3::Y * 0.003,
        0.004,
    );
    h.cast.casting(
        web_centre + slope * 0.014 - cross * 0.0035,
        slope * 0.003,
        cross * 0.009,
        Vec3::Y * 0.004,
        0.0025,
    );
    let lug = back + Vec3::Y * 0.015 - out * 0.0015 - Vec3::Z * 0.0025;
    h.cast
        .casting(lug, out * 0.0045, Vec3::Z * 0.005, Vec3::Y * 0.007, 0.003);
    for k in [-1., 1.] {
        let disc = pin + k * 0.0091 * axis;
        h.alloy
            .casting(disc + support, support, web, axis * 0.0015, 0.003);
        h.alloy.tube(
            disc - 0.0015 * axis,
            disc + 0.0015 * axis,
            0.0083,
            0.0083,
            28,
        );
    }
    h.steel
        .tube(pin - axis * 0.014, pin + axis * 0.011, 0.004, 0.004, 24);
    h.alloy
        .screw(pin + axis * 0.0103, axis, 0.0045, side * 0.17);
}

fn grip(mesh: &mut MeshBuilder, guide: &[Vec3], aft: Vec3) {
    let curve = fair_curve(guide, 6);
    let mut rings = Vec::new();
    for (i, &origin) in curve.iter().enumerate() {
        let before = curve.get(i.saturating_sub(1)).copied().unwrap_or(origin);
        let after = curve.get(i.wrapping_add(1)).copied().unwrap_or(origin);
        let v = (after - before).cross(aft).normalize_or(Vec3::X);
        let w = v.cross(after - before).normalize_or(aft);
        let u = i as f32 / curve.len() as f32;
        let width = 0.00785 + 0.00155 * (std::f32::consts::TAU * u).cos()
            - 0.0035 * u.powi(8)
            - 0.0023 * (1.0 - u).powi(8);
        let ring = (0..16)
            .map(|j| {
                let (sin, cos) = (std::f32::consts::TAU * j as f32 / 16.).sin_cos();
                let rolled = |f: f32| f.signum() * f.abs().powf(0.74);
                origin + v * (rolled(sin) * width) + w * (rolled(cos) * 0.00435)
            })
            .collect();
        rings.push(ring);
    }
    mesh.loft(&rings, true, Inside::Axis);
}
