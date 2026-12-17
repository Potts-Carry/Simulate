//! Port lamp control. The wing negative 061019-F-1234P-003 resolves
//! the stepped grip and ferrule. The top and end of the housing in
//! T.O. 01-75FB-1 fig. 9 constrain its depth. The rake and the
//! concealed connection at the liner are estimates.

use super::port_liner;
use crate::cockpit_placards::P38Placard;
use crate::mesh::{
    Inside, MeshBuilder, P38Material, P38MeshPrim, P38PartRole, fair_curve, fixed, mat,
};
use glam::{Quat, Vec3};

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;

pub(crate) const FINISH: P38Material = mat([0.236, 0.239, 0.181], 0.24, 0.41);
const FACE: Vec3 = Vec3::new(-0.32075, 0.1782, 0.2085);
const SPAN: f32 = 0.04065;
const RISE: f32 = 0.06925;
const BACK: f32 = 0.0706;

fn orientation() -> Quat {
    Quat::from_rotation_x(-2.67_f32.to_radians())
}

pub(crate) fn legend() -> P38Placard {
    let q = orientation();
    P38Placard {
        name: "PortLights",
        text: "LITE",
        centre_m: (FACE + q * Vec3::new(0.00018, -0.0207, 0.0465)).to_array(),
        right_m: (q * Y * 0.0165).to_array(),
        up_m: (q * Z * 0.0081).to_array(),
    }
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let q = orientation();
    let mut body = MeshBuilder::new();
    let mut dark = MeshBuilder::new();
    let mut metal = MeshBuilder::new();
    let mut knob = MeshBuilder::new();
    let mut loom = MeshBuilder::new();
    enclosure(&mut body, &mut dark, &mut metal, q * Y, q * Z);
    dial(&mut knob, &mut metal);
    cable(&mut metal, &mut loom, &mut dark);
    [
        ("LightingCases", FINISH, body),
        (
            "ElectricalEnclosures",
            mat([0.013, 0.013, 0.014], 0.22, 0.355),
            dark,
        ),
        (
            "PortLamp/Trim",
            mat([0.435, 0.406, 0.35], 0.78, 0.31),
            metal,
        ),
        (
            "PortLamp/Lead",
            mat([0.389, 0.361, 0.302], 0.72, 0.283),
            loom,
        ),
        ("SwitchCaps", mat([0.009, 0.008, 0.008], 0.03, 0.24), knob),
    ]
    .into_iter()
    .map(|(name, material, mesh)| {
        fixed(
            &format!("/P38g/CockpitInterior/{name}"),
            P38PartRole::CabinInterior,
            material,
            mesh,
        )
    })
    .collect()
}

fn enclosure(
    body: &mut MeshBuilder,
    dark: &mut MeshBuilder,
    metal: &mut MeshBuilder,
    y: Vec3,
    z: Vec3,
) {
    let d = (BACK - 0.0054) * 0.5;
    body.casting(FACE - X * (BACK - d), y * SPAN, z * RISE, X * d, 0.0034);
    dark.casting(
        FACE - X * 0.00511,
        y * (SPAN - 0.0004),
        z * (RISE - 0.00045),
        X * 0.00031,
        0.00325,
    );
    body.casting(
        FACE - X * 0.0024,
        y * (SPAN + 0.00085),
        z * (RISE + 0.00085),
        X * 0.0024,
        0.0036,
    );
    let foot = port_liner::FACE - FACE.x;
    body.casting(
        FACE + X * ((foot - BACK) * 0.5),
        y * 0.033,
        z * 0.060,
        X * ((-BACK - foot) * 0.5),
        0.003,
    );
    let front = FACE - z * 0.0177;
    dark.casting(
        front + X * 0.00057,
        y * 0.0375,
        z * 0.0438,
        X * 0.00057,
        0.0026,
    );
    let end = FACE - X * 0.0361 - y * SPAN + z * 0.0014;
    dark.casting(
        end - y * 0.00057,
        X * 0.0299,
        z * 0.054,
        y * 0.00057,
        0.0027,
    );
    for s in [-1., 1.] {
        metal.screw(
            FACE - X * 0.04445 + z * RISE + y * s * 0.019,
            z,
            0.00265,
            0.3 * s,
        );
        for t in [-1., 1.] {
            metal.screw(
                front + X * 0.00114 + y * s * 0.033 + z * t * 0.039,
                X,
                0.0027,
                s * 0.72 + t,
            );
            metal.screw(
                end + X * (s * 0.0249 + 0.0008) + z * t * 0.04635 - y * 0.00114,
                -y,
                0.0026,
                s + t * 0.6,
            );
        }
    }
}

fn dial(knob: &mut MeshBuilder, metal: &mut MeshBuilder) {
    let a = FACE + orientation() * Vec3::new(0., 0.0193, 0.0452);
    metal.tube(a, a + X * 0.0028, 0.0151, 0.0151, 8);
    metal.revolve(
        a,
        X,
        &[
            [0.0028, 0.],
            [0.0028, 0.0139],
            [0.0037, 0.01415],
            [0.0052, 0.01415],
            [0.0056, 0.0137],
            [0.0056, 0.],
        ],
        44,
    );
    grip(knob, a);
    metal.revolve(
        a,
        X,
        &[
            [0.0263, 0.],
            [0.0263, 0.01355],
            [0.0276, 0.01385],
            [0.029, 0.01345],
            [0.0302, 0.012],
            [0.03045, 0.0109],
            [0.03045, 0.],
        ],
        44,
    );
    knob.revolve(
        a,
        X,
        &[
            [0.03045, 0.],
            [0.03045, 0.0115],
            [0.0314, 0.0117],
            [0.0328, 0.01095],
            [0.0336, 0.0094],
            [0.034, 0.0055],
            [0.0342, 0.],
        ],
        48,
    );
}

// Blend the scallops into the waist. A separate fluted cap leaves a
// coincident disc at the root of every tooth.
fn grip(knob: &mut MeshBuilder, a: Vec3) {
    let rings = [
        (5.6, 12.9, 0.),
        (6.7, 13.5, 0.),
        (8.6, 13.3, 0.),
        (9.4, 10., 0.),
        (13.3, 9.6, 0.),
        (14.6, 10.4, 0.),
        (15.7, 13.7, 0.45),
        (17., 15.3, 0.82),
        (25., 15.3, 0.82),
        (26.3, 13.58, 0.44),
    ]
    .map(|(d, r, relief)| {
        (0..88)
            .map(|i| {
                let (s, c) = (std::f32::consts::TAU * i as f32 / 88.).sin_cos();
                let radius = if i % 2 == 0 { r - relief } else { r };
                a + (X * d + (Y * c + Z * s) * radius) * 0.001
            })
            .collect::<Vec<_>>()
    });
    knob.loft(&rings, false, Inside::Axis);
    if let (Some(first), Some(last)) = (rings.first(), rings.last()) {
        knob.cast_face(first, a + X * 0.0056, -X);
        knob.cast_face(last, a + X * 0.0263, X);
    }
}

const CLAMP: Vec3 = Vec3::new(-0.377, 0.150, 0.0165);
fn cable(metal: &mut MeshBuilder, loom: &mut MeshBuilder, dark: &mut MeshBuilder) {
    let down = orientation() * (-Z);
    let start = FACE - X * 0.024 + orientation() * Y * 0.008 + down * RISE;
    metal.tube(start, start + down * 0.008, 0.012, 0.012, 6);
    metal.tube(
        start + down * 0.008,
        start + down * 0.014,
        0.0109,
        0.0093,
        24,
    );
    let mut lead = fair_curve(
        &[
            start + down * 0.0135,
            Vec3::new(-0.345, 0.1815, 0.103),
            Vec3::new(-0.353, 0.1715, 0.083),
            Vec3::new(-0.365, 0.157, 0.055),
            Vec3::new(-0.373, 0.152, 0.033),
            CLAMP,
            Vec3::new(-0.378, 0.145, 0.002),
            Vec3::new(-0.3755, 0.142, -0.008),
            Vec3::new(-0.375, 0.1375, -0.017),
        ],
        6,
    );
    // The last elbow turns into the socket. Keep the bend radius
    // larger than the jacket through its entire return.
    let root = Vec3::new(-0.388, 0.1375, -0.017);
    for step in 1..=16 {
        let (sn, cs) = (std::f32::consts::FRAC_PI_2 * step as f32 / 16.).sin_cos();
        lead.push(root + X * 0.013 * cs - (Z + Y * 0.5) * 0.013 * sn);
    }
    loom.conduit(&lead, 0.008, 20);
    clamp(metal, dark);
    let exit = Vec3::new(port_liner::FACE, 0.131, -0.030);
    metal.tube(exit, exit + X * 0.0025, 0.0113, 0.0113, 20);
    metal.tube(exit + X * 0.0025, exit + X * 0.0056, 0.01035, 0.0097, 6);
}

fn clamp(metal: &mut MeshBuilder, dark: &mut MeshBuilder) {
    let axis = Vec3::new(0.14, 0.213, 0.967).normalize();
    let base = CLAMP - axis * 0.008;
    dark.revolve(
        base,
        axis,
        &[
            [0., 0.],
            [0., 0.0108],
            [0.0007, 0.01195],
            [0.0037, 0.01195],
            [0.0042, 0.01125],
            [0.0118, 0.01125],
            [0.0123, 0.01195],
            [0.0153, 0.01195],
            [0.016, 0.0108],
            [0.016, 0.],
        ],
        32,
    );
    metal.revolve(
        base,
        axis,
        &[
            [0.004, 0.011],
            [0.0042, 0.01186],
            [0.0046, 0.0122],
            [0.0114, 0.0122],
            [0.0118, 0.01186],
            [0.012, 0.011],
            [0.004, 0.011],
        ],
        32,
    );
    let foot = Vec3::new(port_liner::FACE, CLAMP.y, CLAMP.z);
    metal.casting(foot + X * 0.004, Y * 0.01, Z * 0.004, X * 0.004, 0.0025);
}
