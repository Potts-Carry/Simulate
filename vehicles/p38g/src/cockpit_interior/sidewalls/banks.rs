//! Enclosures and stowage along the cockpit walls.

use super::{Liners, wall};
use crate::mesh::fair_curve;
use glam::Vec3;

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
// Eleven letters of the surface-control lock are common to both
// negatives. The overhanging ends and the orientation of the stencil
// around the bar are estimates.
pub(crate) const STENCIL: Vec3 = Vec3::new(0.3891, 0.1315, 0.3225);
pub(crate) const BAR: Vec3 = Vec3::new(0.04984, 0.99673, -0.06369);
pub(crate) const LOCK_RADIUS: f32 = 0.0123;

pub(crate) fn crown() -> Vec3 {
    let v = Z - X * 0.15;
    (v - BAR * v.dot(BAR)).normalize()
}

pub(super) fn populate(p: &mut Liners) {
    stowage(p);
    connections(p);
}

fn stowage(p: &mut Liners) {
    let c = STENCIL - crown() * LOCK_RADIUS + BAR * 0.024;
    p.loom.revolve(
        c,
        BAR,
        &[
            [-0.312, 0.],
            [-0.312, 0.011],
            [-0.309, 0.012],
            [0.209, 0.012],
            [0.214, 0.011],
            [0.228, 0.011],
            [0.230, 0.],
        ],
        26,
    );
    p.metal
        .tube(c + BAR * 0.219, c + BAR * 0.244, 0.007, 0.007, 16);
    p.metal.screw(c + BAR * 0.244, BAR, 0.005, 0.4);
    for station in [-0.25, 0.199] {
        let a = c + BAR * station;
        let anchor = wall(1., a.y, a.z.min(0.30), 0.014);
        // Turn the bracket down at the sill instead of crossing the
        // slot travelled by the glazed sash.
        let length = 0.028;
        let elbow = a + X * length;
        p.skin.casting(
            (elbow + anchor) * 0.5,
            Y * 0.013,
            Y.cross(elbow - anchor).normalize_or(X) * 0.004,
            (elbow - anchor) * 0.5,
            0.003,
        );
        p.skin.casting(
            a + X * length * 0.5,
            Y * 0.013,
            Z * 0.011,
            X * length * 0.5,
            0.004,
        );
        p.metal.revolve(
            a,
            BAR,
            &[
                [-0.009, 0.012],
                [-0.008, 0.014],
                [0.008, 0.014],
                [0.009, 0.012],
            ],
            24,
        );
        p.metal.screw(a - X * 0.014, -X, 0.004, 0.97);
    }
}

fn connections(p: &mut Liners) {
    let (exit, down) = super::lighting::outlet();
    let side = 1.;
    p.metal.tube(exit, exit + down * 0.013, 0.012, 0.010, 6);
    let points = fair_curve(
        &[
            exit,
            exit + down * 0.026,
            wall(side, 0.179, 0.011, 0.037),
            wall(side, 0.152, -0.089, 0.032),
            wall(side, 0.203, -0.121, 0.030),
            wall(side, 0.375, -0.104, 0.029),
        ],
        6,
    );
    p.loom.conduit(&points, 0.008, 14);
    for i in [6, 12, 18, 24] {
        if let (Some(a), Some(b)) = (points.get(i - 1), points.get(i)) {
            p.metal.tube(*a, *b, 0.0095, 0.0095, 14);
        }
    }
}
