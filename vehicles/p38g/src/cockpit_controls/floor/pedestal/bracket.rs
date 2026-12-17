//! The shared hole under the electrical tray triangulates to FS 112.38.
//! Its two outlines constrain the lower edge and relief of the web.
//! The returns, attachment to the tunnel and seat under the regulator
//! are inferred inside the clearance between the two pedals.

use super::{Inside, P38MeshPrim, P38PartRole, Parts, Vec3, X, Y, Z, fixed, mat};
use crate::drawing::fs_to_y;
use crate::mesh::plate::punched_plate;
use glam::Quat;

pub(super) fn build(p: &mut Parts) -> P38MeshPrim {
    let y = fs_to_y(112.375) - 0.00082;
    let plate = [
        [-0.043, 0.0666],
        [-0.0408, 0.0688],
        [0.038, 0.0688],
        [0.042, 0.0648],
        [0.042, -0.032],
        [0.0334, -0.0379],
        [0.032, -0.0401],
        [0.032, -0.0445],
        [0.0338, -0.0468],
        [0.042, -0.0485],
        [0.042, -0.0563],
        [0.0392, -0.0593],
        [-0.039, -0.0593],
        [-0.043, -0.0553],
    ];
    let face = punched_plate(&plate, 0.00064, &[([0.01524, -0.02148], 0.00288)])
        .placed(Y * (y + 0.00064), Quat::IDENTITY);
    for (x, z) in [(-0.024, 0.048), (-0.031, -0.045)] {
        p.metal.screw(Vec3::new(x, y, z), -Y, 0.0035, x * 86. + 0.4);
    }
    for x in [-0.04215, 0.04115] {
        p.metal.casting(
            Vec3::new(x, y + 0.00642, 0.015),
            Z * 0.046,
            Y * 0.0052,
            X * 0.00085,
            0.0016,
        );
    }
    tunnel(p, y);
    console(p, y);
    fixed(
        "/P38g/CockpitInterior/Pedestal/Web",
        P38PartRole::CabinInterior,
        mat([0.319, 0.306, 0.272], 0.49, 0.47),
        face,
    )
}

fn tunnel(p: &mut Parts, y: f32) {
    // Narrow the base behind the sloping panel. Both wing views open
    // straight onto the footways just inboard of the heel rolls.
    let rows = [
        (-0.302, -0.047, 0.034, 0.6478, 0.711),
        (-0.157, -0.047, 0.034, 0.6478, 0.711),
        (-0.141, -0.047, 0.034, 0.649, 0.711),
        (-0.130, -0.044, 0.034, 0.670, 0.711),
        (-0.106, -0.041, 0.034, y, 0.711),
        (-0.061, -0.041, 0.034, y, 0.711),
        (-0.0592, -0.039, 0.033, y + 0.0005, 0.71),
    ]
    .map(|(z, l, r, a, b)| {
        [
            (l, a + 0.003),
            (l + 0.003, a),
            (r - 0.003, a),
            (r, a + 0.003),
            (r, b - 0.003),
            (r - 0.003, b),
            (l + 0.003, b),
            (l, b - 0.003),
        ]
        .map(|(x, u)| Vec3::new(x, u, z))
        .to_vec()
    });
    p.black.loft(&rows, true, Inside::Axis);
    for side in [-1., 1.] {
        let x = -0.0065 + side * 0.040;
        p.case.casting(
            Vec3::new(x, 0.684, -0.226),
            Y * 0.027,
            Z * 0.077,
            X * 0.00235,
            0.004,
        );
        for z in [-0.167, -0.277] {
            p.metal.screw(
                Vec3::new(x + side * 0.00235, 0.672, z),
                X * side,
                0.0036,
                side + z,
            );
        }
    }
    // The two pale fields are visible below the web. Their contents
    // are illegible even on the nearer wing.
    p.black.casting(
        Vec3::new(-0.001, y - 0.0033, -0.075),
        X * 0.024,
        Z * 0.028,
        Y * 0.00334,
        0.002,
    );
    for (z, w) in [(-0.059, 0.0186), (-0.084, 0.0145)] {
        p.white.casting(
            Vec3::new(-0.002, y - 0.00687, z),
            X * w,
            Z * 0.0068,
            Y * 0.0003,
            0.0012,
        );
    }
}

fn console(p: &mut Parts, y: f32) {
    let x = -0.0587;
    // The pressed sides of the A-1 housing end on the transverse flange.
    p.case.casting(
        Vec3::new(x, 0.684, -0.0777),
        X * 0.033,
        Z * 0.0559,
        Y * 0.002,
        0.002,
    );
    for x in [-0.0365, -0.029] {
        p.case.casting(
            Vec3::new(x, (0.686 + y) * 0.5, -0.085),
            Z * 0.046,
            Y * ((y - 0.686) * 0.5 + 0.0001),
            X * 0.0013,
            0.0025,
        );
    }
    let ledge = [
        (0.580, -0.044, 0.034),
        (0.590, -0.048, 0.056),
        (0.596, -0.048, 0.061),
        (0.647, -0.048, 0.061),
        (0.661, -0.048, 0.051),
        (0.683, -0.046, 0.034),
        (0.686, -0.043, 0.031),
    ]
    .map(|(v, l, r)| {
        [
            (l, -0.135),
            (l + 0.002, -0.133),
            (r - 0.002, -0.133),
            (r, -0.135),
            (r, -0.140),
            (r - 0.002, -0.142),
            (l + 0.002, -0.142),
            (l, -0.140),
        ]
        .map(|(u, z)| Vec3::new(u, v, z))
        .to_vec()
    });
    p.black.loft(&ledge, true, Inside::Axis);
    p.black.casting(
        Vec3::new(-0.006, 0.621, -0.1467),
        X * 0.038,
        Y * 0.037,
        Z * 0.00475,
        0.004,
    );
    for x in [-0.021, 0.055] {
        p.metal
            .screw(Vec3::new(x, 0.626, -0.133), Z, 0.0035, 0.56 + 83. * x);
    }
}
