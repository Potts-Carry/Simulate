//! Windscreen bow hardware. The two wing views constrain the pin spacing,
//! the washers below the brow pad and the heat control. Sections hidden
//! against the extrusion and the positions of individual screws are inferred.

use glam::Vec3;

use super::bow_section;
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
    for side in [-1., 1.] {
        fasteners(&mut parts, y, side);
        grip(&mut parts, y, side);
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

// The lower clevis straddles the lever. The pale folded grip follows
// the bow, with a narrow air gap between grip and lower flange.
fn grip(h: &mut Hardware, y: f32, side: f32) {
    let x = Vec3::X * side;
    let aft = Vec3::NEG_Y;
    let at = |u, d, z| Vec3::new(side * u, y - d, z);
    let pin = at(0.289, 0.019, 0.723);
    let (p, t, n) = bow_section(y, side * 1.019);
    let base = p + n * 0.025;
    h.cast
        .casting(base, t * 0.017, n * 0.021, Vec3::Y * 0.017, 0.007);
    let lug = at(0.306, 0.017, 0.730);
    for inset in [-0.009, 0.009] {
        let centre = (lug + pin) * 0.5 + inset * aft;
        h.alloy
            .casting(centre, (lug - pin) * 0.77, t * 0.0105, aft * 0.0034, 0.005);
        let end = pin + inset * aft;
        h.alloy
            .tube(end - aft * 0.0035, end + aft * 0.0035, 0.011, 0.011, 20);
    }
    h.steel
        .tube(pin - aft * 0.014, pin + aft * 0.014, 0.005, 0.005, 20);
    h.alloy.screw(pin + aft * 0.013, aft, 0.0078, side * 0.17);
    let guide = [
        pin,
        at(0.277, 0.029, 0.727),
        at(0.253, 0.035, 0.745),
        at(0.229, 0.036, 0.769),
        at(0.219, 0.035, 0.788),
        at(0.215, 0.032, 0.805),
        at(0.203, 0.030, 0.812),
    ];
    let curve = fair_curve(&guide, 5);
    let mut rings = Vec::new();
    for (i, &origin) in curve.iter().enumerate() {
        let before = curve.get(i.saturating_sub(1)).copied().unwrap_or(pin);
        let after = curve.get(i.wrapping_add(1)).copied().unwrap_or(origin);
        let v = (after - before).cross(aft).normalize_or(x);
        let w = v.cross(after - before).normalize_or(aft);
        let u = i as f32 / curve.len() as f32;
        let width = 0.007 + 0.0035 * (std::f32::consts::TAU * u).cos();
        let ring = (0..16)
            .map(|j| {
                let (sin, cos) = (std::f32::consts::TAU * j as f32 / 16.).sin_cos();
                origin + v * (sin * width) + w * (cos * 0.007)
            })
            .collect();
        rings.push(ring);
    }
    h.alloy.loft(&rings, true, Inside::Axis);
}

fn striker(h: &mut Hardware, y: f32, side: f32) {
    let (p, t, n) = bow_section(y, side * 0.70);
    let axis = t * side;
    let aft = Vec3::NEG_Y;
    let anchor = p + n * 0.014 + aft * 0.017;
    h.cast
        .casting(anchor, t * 0.037, n * 0.015, aft * 0.004, 0.009);
    let pin = p + n * 0.029 + aft * 0.025;
    h.alloy.revolve(
        pin,
        axis,
        &[
            [-0.034, 0.009],
            [-0.032, 0.017],
            [-0.029, 0.018],
            [-0.027, 0.016],
            [0.026, 0.016],
            [0.027, 0.017],
            [0.030, 0.017],
            [0.032, 0.010],
            [0.031, 0.008],
            [0.026, 0.007],
        ],
        24,
    );
    h.steel
        .tube(pin - axis * 0.034, pin + axis * 0.035, 0.007, 0.007, 16);
    for i in 0..12 {
        let a = pin + axis * (i as f32 - 5.5) * 0.0032;
        let b = a + n * 0.023;
        h.cast
            .tube(b - aft * 0.004, b + aft * 0.004, 0.00145, 0.00145, 8);
    }
    h.cast
        .casting(pin + n * 0.018, t * 0.019, n * 0.0048, aft * 0.006, 0.003);
    let end = Vec3::new(side * 0.203, y - 0.030, 0.812);
    h.alloy.tube(end, pin + axis * 0.024, 0.0085, 0.0085, 16);
    for sign in [-1., 1.] {
        let q = anchor + axis * (sign * 0.030) + aft * 0.004;
        h.steel.screw(q, aft, 0.004, sign * 0.9);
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
pub(crate) const HEAT: Vec3 = Vec3::new(0.331, 0.318, 0.536);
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
    let plate = Vec3::new(0.348, y + 0.002, 0.512);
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
    let left = Vec3::new(0.351, 0.349, 0.602);
    let conduit = [
        plate - up * 0.081,
        Vec3::new(0.384, y + 0.008, 0.395),
        Vec3::new(0.399, y + 0.004, 0.334),
        Vec3::new(0.411, y + 0.029, 0.301),
    ];
    h.cable.conduit(&fair_curve(&conduit, 5), 0.0034, 10);
    h.alloy.tube(plate + up * 0.08, left, 0.003, 0.003, 10);
    let cord = [
        Vec3::new(0.290, y - 0.033, 0.730),
        Vec3::new(0.293, y - 0.029, 0.744),
        Vec3::new(0.281, y - 0.022, 0.757),
        Vec3::new(0.264, y - 0.016, 0.768),
    ];
    h.cable.conduit(&fair_curve(&cord, 5), 0.0025, 10);
}
