//! Boost pump box and the arched conduit beyond the two selectors.
//! T.O. 01-75FB-1 fig. 9 resolves the front union. The attachment
//! beyond the bend is obscured by the dimmer.

use super::{Shelf, TOP, Vec3, X, Y, Z};
use crate::mesh::fair_curve;

const LID: Vec3 = Vec3::new(-0.352, -0.009, -0.076);

pub(super) fn box_and_conduit(s: &mut Shelf) {
    let a = LID;
    let drop = (a.z - TOP) * 0.5;
    s.paint
        .casting(a - Z * drop, X * 0.031, Y * 0.0435, Z * drop, 0.005);
    s.plate
        .casting(a + Z * 0.00058, X * 0.0258, Y * 0.0378, Z * 0.00058, 0.0035);
    for sign in [-1., 1.] {
        for tip in [-1., 1.] {
            let p = a + X * 0.021 * sign + Y * 0.033 * tip + Z * 0.00116;
            s.heads.screw(p, Z, 0.00268, sign + tip * 0.58);
        }
        rocker(s, a + X * 0.0126 * sign - Y * 0.0045 + Z * 0.00116);
    }
    let port = a + Y * 0.0435 - Z * 0.0166;
    s.collars.tube(port, port + Y * 0.004, 0.0112, 0.0112, 24);
    s.heads
        .tube(port + Y * 0.004, port + Y * 0.012, 0.0123, 0.0123, 6);
    s.collars.fluted(port + Y * 0.012, Y, 0.01135, 0.008, 24);
    run(s, port);
}

fn rocker(s: &mut Shelf, p: Vec3) {
    s.heads.tube(p, p + Z * 0.0017, 0.0084, 0.0084, 24);
    s.collars
        .tube(p + Z * 0.0017, p + Z * 0.005, 0.0075, 0.0075, 6);
    s.controls.revolve(
        p,
        Z,
        &[
            [0.005, 0.],
            [0.005, 0.0062],
            [0.0069, 0.0062],
            [0.0085, 0.0049],
            [0.0092, 0.0034],
            [0.0092, 0.],
        ],
        24,
    );
    s.heads.revolve(
        p + Z * 0.0077,
        (Z + Y * 0.47).normalize(),
        &[
            [0., 0.],
            [0., 0.0021],
            [0.008, 0.0019],
            [0.017, 0.00275],
            [0.018, 0.00245],
            [0.0186, 0.0017],
            [0.0186, 0.],
        ],
        16,
    );
}

fn run(s: &mut Shelf, port: Vec3) {
    let p = Vec3::new(-0.392, 0.237, -0.054);
    let path = fair_curve(
        &[
            port + Y * 0.019,
            Vec3::new(-0.357, 0.072, -0.091),
            Vec3::new(-0.349, 0.118, -0.082),
            Vec3::new(-0.3465, 0.151, -0.072),
            Vec3::new(-0.35, 0.181, -0.062),
            Vec3::new(-0.354, 0.207, -0.057),
            Vec3::new(-0.363, 0.227, -0.0545),
            Vec3::new(-0.372, 0.235, -0.054),
            p + X * 0.011,
        ],
        6,
    );
    s.conduit.conduit(&path, 0.0084, 24);
    s.collars.tube(p, p + X * 0.005, 0.0141, 0.0141, 24);
    s.heads
        .tube(p + X * 0.005, p + X * 0.012, 0.0123, 0.0115, 6);
}
