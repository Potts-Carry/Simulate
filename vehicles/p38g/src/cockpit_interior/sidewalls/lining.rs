//! Riveted starboard liner between the flap box and the radio.
//! The crease, lower bright conduit and rivet rows are traced in
//! Z-4972 and checked in T.O. 01-75FB-1 fig. 8. The back of the
//! sheet, its thickness and the receiver bracket cut-outs are inferred.

use super::{BACKING_X, receiver};
use crate::mesh::{
    MeshBuilder, P38MeshPrim, P38PartRole, fair_curve, fixed, mat, plate::slotted_plate,
};
use glam::{Quat, Vec3};
use std::f32::consts::FRAC_PI_2;

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
const SKIN: f32 = 0.0016;
const CHEEK: f32 = 0.355;
const RISE: f32 = 0.085;
const EDGE: f32 = 0.439;

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut fore = MeshBuilder::new();
    let mut trim = MeshBuilder::new();
    let mut metal = MeshBuilder::new();
    let mut line = MeshBuilder::new();
    cheek(&mut fore);
    returns(&mut fore, &mut trim);
    fasteners(&mut trim);
    bead(&mut fore);
    conduit(&mut line, &mut metal);
    let enamel = mat([0.192, 0.222, 0.158], 0.17, 0.504);
    [
        ("Back", enamel, back()),
        ("Step", enamel, fore),
        ("Rivets", mat([0.271, 0.288, 0.217], 0.25, 0.436), trim),
        ("Straps", mat([0.376, 0.359, 0.321], 0.73, 0.34), metal),
        ("Line", mat([0.447, 0.431, 0.372], 0.235, 0.444), line),
    ]
    .into_iter()
    .map(|(name, m, b)| {
        fixed(
            &format!("/P38g/CockpitInterior/RightLiner/{name}"),
            P38PartRole::CabinInterior,
            m,
            b,
        )
    })
    .collect()
}

fn back() -> MeshBuilder {
    let outline = [
        [-reveal(-0.182), -0.182],
        [-reveal(0.101), 0.101],
        [-0.447, 0.251],
        [-0.438, 0.268],
        [-0.428, 0.276],
        [-0.428, 0.2865],
        [-0.337, 0.2865],
        [-0.334, 0.278],
        [-0.312, 0.278],
        [-0.308, 0.2865],
        [-0.220, 0.2865],
        [-0.222, 0.268],
        [-0.205, 0.242],
        [-0.191, 0.127],
        [-0.191, -0.167],
        [-0.207, -0.182],
    ];
    let ports = receiver::passages();
    slotted_plate(&outline, SKIN * 0.5, &[], &ports).placed(
        X * (BACKING_X + SKIN * 0.5),
        Quat::from_rotation_z(-FRAC_PI_2),
    )
}

fn reveal(z: f32) -> f32 {
    EDGE + z * RISE
}

fn cheek(panel: &mut MeshBuilder) {
    // A single stepped sheet returns behind the exposed vertical fold.
    let corner = |z: f32| {
        let y = reveal(z);
        [
            (CHEEK, 0.633),
            (CHEEK, y + 0.006),
            (CHEEK + 0.0015, y + 0.002),
            (CHEEK + 0.005, y),
            (BACKING_X + 0.001, y),
            (BACKING_X + 0.001, y + SKIN),
            (CHEEK + 0.0053, y + SKIN),
            (CHEEK + 0.0028, y + 0.003),
            (CHEEK + SKIN, y + 0.0065),
            (CHEEK + SKIN, 0.633),
        ]
        .into_iter()
        .map(|(x, y)| {
            let h = if z > 0. {
                0.086 + (0.556 - y) * 0.1051
            } else {
                z
            };
            Vec3::new(x, y, h)
        })
        .collect()
    };
    panel.folded_channel(&[-0.182, 0.0975].map(corner));
    let foot = Vec3::new(CHEEK + 0.005, 0.534, -0.181);
    panel.slab(foot, X * 0.005, Y * 0.099, Z * 0.0012);
    let web = [0.0973, 0.225, 0.249].map(|z| {
        let y = 0.443 + (z - 0.0973) * 0.1051;
        vec![
            Vec3::new(0.3555, y, z),
            Vec3::new(BACKING_X + 0.0005, 0.4465, z),
            Vec3::new(BACKING_X + 0.0005, 0.4485, z),
            Vec3::new(0.3555, y + 0.002, z),
        ]
    });
    panel.folded_channel(&web);
}

fn bead(panel: &mut MeshBuilder) {
    let rim = |z| Vec3::new(CHEEK, reveal(z) + 0.023, z);
    let lip = |z| {
        let p = rim(z);
        [
            (0.0007, -0.005),
            (-0.0038, -0.004),
            (-0.005, -0.002),
            (-0.005, 0.002),
            (-0.004, 0.004),
            (0.0007, 0.006),
        ]
        .into_iter()
        .map(|(x, y)| p + x * X + y * Y)
        .collect()
    };
    panel.folded_channel(&[-0.181, 0.0945].map(lip));
    for y in [0.263, 0.382] {
        let a = Vec3::new(BACKING_X - 0.00065, y, 0.2865);
        panel.casting(a, Z * 0.0024, Y * 0.044, X * 0.003, 0.002);
    }
}

fn returns(panel: &mut MeshBuilder, trim: &mut MeshBuilder) {
    // The short cross flange leaves the white lead on the cabin side
    // while keeping the return clear of the piping of the padded hood.
    let flanges = [0.217, 0.287].map(|z| {
        [
            (BACKING_X + 0.001, 0.427),
            (0.413, 0.427),
            (0.4176, 0.4316),
            (0.4176, 0.626),
            (0.416, 0.626),
            (0.416, 0.4322),
            (0.4124, 0.4286),
            (BACKING_X + 0.001, 0.4286),
        ]
        .map(|(x, y)| Vec3::new(x, y, z))
        .to_vec()
    });
    panel.folded_channel(&flanges);
    let side = [0.353, 0.3548].map(|x| {
        [
            (0.556, 0.0858),
            (0.5727, 0.245),
            (0.625, 0.239),
            (0.633, 0.221),
            (0.633, 0.0778),
        ]
        .map(|(y, z)| Vec3::new(x, y, z))
        .to_vec()
    });
    panel.folded_channel(&side);
    for z in [0.093, 0.126, 0.162, 0.193, 0.23] {
        rivet(trim, Vec3::new(0.353, 0.57 + RISE * z, z), 0.00365);
    }
}

fn rivet(heads: &mut MeshBuilder, base: Vec3, r: f32) {
    heads.revolve(
        base,
        -X,
        &[
            [-0.0002, 0.],
            [-0.0002, r],
            [0.0005, r],
            [0.0012, r * 0.78],
            [0.00165, r * 0.4],
            [0.00175, 0.],
        ],
        16,
    );
}

fn fasteners(heads: &mut MeshBuilder) {
    for (y, levels) in [
        (0.547, &[0.065, 0.033, -0.003, -0.026, -0.047][..]),
        (0.507, &[0.052, 0.031, 0.009, -0.043][..]),
        (0.496, &[0.066, 0.028][..]),
        (0.532, &[0.066][..]),
        (0.518, &[-0.022][..]),
    ] {
        for &z in levels {
            rivet(heads, Vec3::new(CHEEK, y + z * 0.05, z), 0.00385);
        }
    }
    for (y, levels) in [
        (
            0.433,
            &[
                0.239, 0.189, 0.143, 0.09, 0.044, 0.013, -0.021, -0.048, -0.077, -0.111, -0.146,
            ][..],
        ),
        (
            0.404,
            &[0.219, 0.17, 0.111, 0.047, -0.04, -0.109, -0.143][..],
        ),
        (0.366, &[0.048, -0.064, -0.121][..]),
    ] {
        for &z in levels {
            rivet(heads, Vec3::new(BACKING_X, y + RISE * z, z), 0.00345);
        }
    }
}

fn conduit(line: &mut MeshBuilder, trim: &mut MeshBuilder) {
    let path = fair_curve(
        &[
            Vec3::new(0.356, 0.616, -0.06),
            Vec3::new(0.342, 0.602, -0.06),
            Vec3::new(0.339, 0.579, -0.06),
            Vec3::new(0.339, 0.533, -0.06),
            Vec3::new(0.339, 0.485, -0.06),
            Vec3::new(0.336, 0.470, -0.065),
            Vec3::new(0.336, 0.443, -0.07),
            Vec3::new(0.346, 0.424, -0.076),
            Vec3::new(0.362, 0.413, -0.084),
            Vec3::new(0.367, 0.399, -0.084),
            Vec3::new(0.367, 0.385, -0.082),
            Vec3::new(0.367, 0.373, -0.087),
            Vec3::new(0.367, 0.362, -0.110),
            Vec3::new(0.367, 0.360, -0.151),
            Vec3::new(0.371, 0.360, -0.165),
            Vec3::new(0.386, 0.360, -0.172),
        ],
        6,
    );
    line.conduit(&path, 0.0084, 20);
    for (x, y, z) in [(CHEEK, 0.616, -0.06), (BACKING_X, 0.360, -0.172)] {
        let p = Vec3::new(x, y, z);
        trim.revolve(
            p,
            -X,
            &[
                [-0.0005, 0.],
                [-0.0005, 0.012],
                [0.001, 0.012],
                [0.0032, 0.0109],
                [0.0038, 0.0093],
                [0.0038, 0.],
            ],
            24,
        );
    }
    for k in [13, 23, 53, 76] {
        if let (Some(&a), Some(&b)) = (path.get(k), path.get(k + 3)) {
            let end = if k < 40 { CHEEK } else { BACKING_X };
            let axis = (b - a).normalize();
            let p = (a + b) * 0.5;
            trim.revolve(
                p,
                axis,
                &[
                    [-0.006, 0.00824],
                    [-0.006, 0.0101],
                    [-0.005, 0.0107],
                    [0.005, 0.0107],
                    [0.006, 0.0101],
                    [0.006, 0.00824],
                    [-0.006, 0.00824],
                ],
                20,
            );
            let len = (end - p.x) * 0.5;
            trim.slab(p + X * len, axis * 0.005, X * len, axis.cross(X) * 0.003);
        }
    }
}
