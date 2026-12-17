//! Landing gear lever in 061019-F-1234P-003 and T.O. 01-75FB-1,
//! figs. 6 and 9. The two edges of the flat, the step down to the
//! round neck and the ball centre constrain the offset inboard.
//! The axle depth, hidden bearings and upper limit are estimates.

use super::{CADMIUM, GRIP_BLACK, Housing, MeshBuilder, P38MeshPrim, Vec3, X, control, turn};

const PIVOT: Vec3 = Vec3::new(-0.33935, 0.3822, 0.05035);
const BALL: Vec3 = Vec3::new(-0.31925, 0.2496, -0.00825);

pub(super) fn parts() -> Vec<P38MeshPrim> {
    let joint = [turn("gear_lever", PIVOT, X, 1.18, 1.)];
    let d = (BALL - PIVOT).normalize();
    let u = X.cross(d).normalize();
    let mut lever = MeshBuilder::new();
    let end = BALL - d * 0.033;
    lever.casting(
        PIVOT.midpoint(end),
        d * (0.5 * end.distance(PIVOT)),
        u * 0.00615,
        d.cross(u) * 0.0023,
        0.0018,
    );
    lever.revolve(
        PIVOT,
        X,
        &[
            [-0.041, 0.],
            [-0.041, 0.0047],
            [-0.007, 0.0047],
            [-0.007, 0.0105],
            [-0.006, 0.012],
            [0.004, 0.012],
            [0.005, 0.011],
            [0.005, 0.008],
            [0.006, 0.007],
            [0.006, 0.0047],
            [0.027, 0.0047],
            [0.027, 0.],
        ],
        36,
    );
    lever.revolve(
        BALL,
        -d,
        &[
            [0.01, 0.],
            [0.01, 0.0042],
            [0.012, 0.0048],
            [0.014, 0.0048],
            [0.01465, 0.00395],
            [0.0155, 0.0036],
            [0.030, 0.00355],
            [0.031, 0.004],
            [0.032, 0.0048],
            [0.034, 0.0048],
            [0.036, 0.0031],
            [0.036, 0.],
        ],
        28,
    );
    let mut knob = MeshBuilder::new();
    knob.ellipsoid(BALL, Vec3::splat(0.01285), 40, 22);
    let path = "/P38g/CockpitInterior/GearLever";
    vec![
        control(path, CADMIUM, lever, &joint),
        control(&format!("{path}/Knob"), GRIP_BLACK, knob, &joint),
    ]
}

pub(super) fn bearings(h: &mut Housing) {
    for (x, n, length) in [(-0.38265, X, 0.035), (-0.31135, -X, 0.0208)] {
        let a = PIVOT.with_x(x);
        h.enamel.revolve(
            a,
            n,
            &[
                [0., 0.0051],
                [0., 0.015],
                [0.005, 0.015],
                [0.007, 0.013],
                [0.008, 0.009],
                [length - 0.003, 0.0086],
                [length - 0.0025, 0.0091],
                [length, 0.0091],
                [length, 0.0051],
                [0., 0.0051],
            ],
            32,
        );
    }
}
