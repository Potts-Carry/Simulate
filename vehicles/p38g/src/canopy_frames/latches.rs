//! Windscreen bow hardware. The two wing views constrain the pin spacing,
//! the washers below the brow pad and the heat control. Sections hidden
//! against the extrusion and the positions of individual screws are inferred.

use glam::Vec3;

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
        striker(&mut parts, y, side);
        crown(&mut parts, y, side);
    }
    heater(&mut parts, y);
    [
        (
            "BowHardware",
            mat([0.38, 0.37, 0.33], 0.78, 0.31),
            parts.alloy,
        ),
        ("Castings", CANOPY_FRAME_INTERIOR, parts.cast),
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
        ("Left", "latch_left", Vec3::new(-0.2792, 0.3182, 0.7558))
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
        at(0.0052, -0.0003, 0.0038),
        at(0.0145, -0.0017, 0.0093),
        at(0.0382, -0.0023, 0.0324),
        at(0.0514, -0.0017, 0.0529),
        at(0.0561, -0.0009, 0.0684),
        at(0.0566, -0.002, 0.075),
        at(0.066, -0.0022, 0.0758),
    ];
    grip(&mut arm, &guide, axis);
    let end = at(0.066, -0.0022, 0.0758);
    arm.ellipsoid(end, Vec3::new(0.004, 0.0053, 0.006), 20, 10);
    let mut part = fixed(
        &format!("/P38g/Canopy/Latch{label}/Handle"),
        P38PartRole::CockpitControl,
        mat([0.57, 0.54, 0.46], 0.39, 0.31),
        arm,
    );
    part.control_joints
        .push(turn(token, pin, axis, 2.735 * side, 0.));
    part
}

fn clevis(h: &mut Hardware, pin: Vec3, axis: Vec3, out: Vec3, side: f32) {
    // Parallel cheeks keep the full width of the handle free at both stops.
    let tip = out * 0.0102 + Vec3::Z * 0.0022;
    let support = tip.reject_from_normalized(axis) * 0.5;
    let web = support.cross(axis).normalize_or(Vec3::Z) * 0.0040;
    let back = pin + support * 2.;
    h.alloy
        .tube(back - axis * 0.010, back + axis * 0.009, 0.0013, 0.0013, 16);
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
        let width = 0.0075 + 0.0018 * (std::f32::consts::TAU * u).cos()
            - 0.0035 * u.powi(8)
            - 0.0023 * (1.0 - u).powi(8);
        let ring = (0..16)
            .map(|j| {
                let (sin, cos) = (std::f32::consts::TAU * j as f32 / 16.).sin_cos();
                origin + v * (sin * width) + w * (cos * 0.0045)
            })
            .collect();
        rings.push(ring);
    }
    mesh.loft(&rings, true, Inside::Axis);
}

fn striker(h: &mut Hardware, y: f32, side: f32) {
    let (p, _, _) = bow_section(y, side * 0.64);
    let axis = Vec3::new(0.77 * side, 0., -0.638).normalize();
    let aft = Vec3::NEG_Y;
    let normal = Vec3::Y.cross(axis) * side;
    let pin = Vec3::new(side * 0.178, 0.320, 0.863);
    let anchor = pin - aft * 0.014;
    h.cast
        .casting(anchor, axis * 0.036, normal * 0.011, aft * 0.005, 0.006);
    h.cast.tube(anchor, p + normal * 0.020, 0.013, 0.011, 18);
    h.alloy.revolve(
        pin,
        axis,
        &[
            [-0.033, 0.007],
            [-0.032, 0.014],
            [-0.029, 0.014],
            [-0.028, 0.012],
            [0.026, 0.012],
            [0.027, 0.0132],
            [0.029, 0.0132],
            [0.030, 0.009],
            [0.029, 0.007],
        ],
        36,
    );
    h.steel
        .tube(pin - axis * 0.035, pin + axis * 0.029, 0.0068, 0.0068, 18);
    for i in 0..12 {
        let a = pin + axis * (i as f32 - 5.5) * 0.0027;
        let b = a + normal * 0.019;
        h.alloy
            .tube(b - aft * 0.004, b + aft * 0.004, 0.0012, 0.0012, 8);
    }
    h.cast.casting(
        pin + normal * 0.014,
        axis * 0.017,
        normal * 0.0048,
        aft * 0.005,
        0.003,
    );
    for sign in [-1., 1.] {
        let q = anchor + axis * (sign * 0.032) + aft * 0.004;
        h.steel.screw(q, aft, 0.0037, sign * 0.9);
    }
}

fn crown(h: &mut Hardware, y: f32, side: f32) {
    let (p, t, n) = bow_section(y, side * 0.342);
    let anchor = p + n * 0.017 - Vec3::Y * 0.012;
    let hinge = Vec3::new(side * 0.111, y - 0.021, 0.901);
    h.cast
        .casting(anchor, t * 0.029, n * 0.014, Vec3::Y * 0.008, 0.006);
    let end = Vec3::new(side * 0.062, y - 0.027, 0.897);
    let arm = (end - hinge) * 0.5;
    h.alloy.casting(
        hinge + arm,
        arm,
        arm.cross(Vec3::Y).normalize_or(Vec3::Z) * 0.008,
        Vec3::Y * 0.006,
        0.005,
    );
    h.steel.tube(
        hinge + Vec3::Y * 0.012,
        hinge - Vec3::Y * 0.011,
        0.0105,
        0.0105,
        20,
    );
    h.alloy
        .screw(hinge - Vec3::Y * 0.011, Vec3::NEG_Y, 0.007, 0.4);
    let grip = [
        end,
        end - Vec3::Y * 0.011,
        end - Vec3::new(0.01 * side, 0.021, 0.004),
        Vec3::new(0., y - 0.048, 0.892),
    ];
    h.alloy.conduit(&fair_curve(&grip, 4), 0.005, 12);
    let line = [
        anchor,
        anchor + t * side * 0.022,
        Vec3::new(side * 0.161, y - 0.023, 0.875),
    ];
    h.steel.conduit(&fair_curve(&line, 4), 0.003, 10);
}

/// Location of the face carrying the two-line legend.
pub(crate) const HEAT: Vec3 = Vec3::new(0.328, 0.309, 0.557);
const HEAT_NORMAL: Vec3 = Vec3::new(-0.10, -0.9949874, 0.);

fn heater(h: &mut Hardware, y: f32) {
    let n = HEAT_NORMAL;
    let knob = HEAT;
    let p = knob - n * 0.012;
    h.rubber.revolve(
        p,
        n,
        &[
            [-0.008, 0.007],
            [-0.006, 0.014],
            [-0.003, 0.016],
            [0.008, 0.0165],
            [0.011, 0.0158],
            [0.012, 0.014],
            [0.012, 0.001],
        ],
        32,
    );
    h.alloy.tube(p - n * 0.025, p - n * 0.008, 0.004, 0.004, 16);
    let up = Vec3::new(-0.208, 0., 0.978).normalize();
    let right = Vec3::Y.cross(up);
    let plate = Vec3::new(0.338, y - 0.005, 0.531);
    h.cast
        .casting(plate, right * 0.015, up * 0.084, Vec3::Y * 0.004, 0.009);
    h.rubber.casting(
        plate - Vec3::Y * 0.004,
        right * 0.005,
        up * 0.070,
        Vec3::Y * 0.0005,
        0.004,
    );
    for k in [-1., 1.] {
        let a = plate + up * (k * 0.076);
        h.alloy.screw(a - Vec3::Y * 0.004, Vec3::NEG_Y, 0.0036, k);
        let b = bow_section(y, 1.326 - k * 0.101).0 - Vec3::X * 0.021;
        h.cast.tube(a, b, 0.006, 0.007, 12);
    }
    let left = Vec3::new(0.341, 0.349, 0.619);
    let conduit = [
        plate - up * 0.081,
        Vec3::new(0.369, y - 0.018, 0.408),
        Vec3::new(0.386, y - 0.028, 0.354),
        Vec3::new(0.396, y - 0.029, 0.322),
        Vec3::new(0.411, y - 0.028, 0.293),
        Vec3::new(0.427, y - 0.018, 0.268),
    ];
    h.cable.conduit(&fair_curve(&conduit, 5), 0.0034, 10);
    h.alloy.tube(plate + up * 0.08, left, 0.003, 0.003, 10);
    let cord = [
        Vec3::new(0.2747, 0.307, 0.7615),
        Vec3::new(0.277, 0.308, 0.767),
        Vec3::new(0.2845, 0.309, 0.765),
        Vec3::new(0.286, 0.315, 0.764),
    ];
    h.cable.conduit(&fair_curve(&cord, 5), 0.0016, 10);
}
