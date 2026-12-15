//! Inboard cheek, pivot bosses, selector plate and the outer guarded
//! switches. The landing gear lever emerges through the open back.

use super::{AFT, FORE, Housing, TRIM, Vec3, X, Y, Z};

pub(super) fn console(h: &mut Housing) {
    cheeks(h);
    ribs(h);
    friction(h);
    selectors(h);
    guards(h);
    indicator_lamps(h);
}

fn cheeks(h: &mut Housing) {
    let mid = Vec3::new(-0.297, 0.519, 0.031);
    for side in [0., -0.084] {
        let p = mid + X * side;
        h.shell.casting(p, Y * 0.174, Z * 0.146, X * 0.002, 0.011);

        for (axis, r) in [(AFT, 0.082), (FORE, 0.059)] {
            let centre = axis + X * side;
            h.shell
                .tube(centre - X * 0.0024, centre + X * 0.0024, r, r, 64);
            let rim = (0..=36)
                .map(|i| {
                    let t = (i as f32 / 18. - 1.) * 1.5;
                    centre + Vec3::new(0., t.sin(), t.cos()) * r
                })
                .collect::<Vec<_>>();
            h.plated.conduit(&rim, 0.00175, 8);
        }
    }
    h.enamel.casting(
        mid - Z * 0.148 - X * 0.042,
        X * 0.045,
        Y * 0.174,
        Z * 0.004,
        0.004,
    );
    // Wire returns on the rear edges leave room between the cheeks for
    // the gear lever at both limits of travel.
    for x in [-0.381, -0.297] {
        let rear = Vec3::new(x, 0.342, 0.029);
        h.plated
            .tube(rear - Z * 0.14, rear + Z * 0.146, 0.002, 0.002, 10);
        h.enamel.casting(
            rear + X * (-0.339 - x) * 0.31,
            X * 0.011,
            Z * 0.136,
            Y * 0.002,
            0.003,
        );
    }
    h.shell.casting(
        Vec3::new(-0.339, 0.693, 0.012),
        X * 0.043,
        Z * 0.130,
        Y * 0.002,
        0.004,
    );
    for dz in [0.105, -0.106] {
        h.enamel.casting(
            mid + Z * dz - X * 0.055,
            X * 0.035,
            Y * 0.16,
            Z * 0.004,
            0.002,
        );
        for y in [0.369, 0.653] {
            h.shell.casting(
                Vec3::new(-0.410, y, dz),
                X * 0.034,
                Z * 0.014,
                Y * 0.010,
                0.004,
            );
        }
    }
}

fn ribs(h: &mut Housing) {
    h.enamel.casting(
        Vec3::new(-0.339, 0.345, 0.181),
        X * 0.041,
        Z * 0.012,
        Y * 0.002,
        0.002,
    );
    for row in 0..3 {
        let p = Vec3::new(-0.339, 0.341, 0.157 - row as f32 * 0.028);
        h.shell.casting(p, X * 0.042, Z * 0.0138, Y * 0.002, 0.002);
        for x in [-0.035, 0., 0.035] {
            h.plated.screw(
                p + X * x - Y * 0.002,
                -Y,
                0.0038,
                x * 37. + row as f32 * 1.82,
            );
        }
    }
    for y in [0.353, 0.474, 0.685] {
        for i in 0..8 {
            let z = 0.134 - i as f32 * 0.036;
            let p = Vec3::new(-0.295, y, z);
            h.plated.screw(p, X, 0.00345, 3.7 * i as f32 + y);
        }
    }
    let bar = Vec3::new(-0.299, 0.404, 0.075);
    h.enamel
        .casting(bar, Y * 0.041, Z * 0.010, X * 0.0016, 0.004);
    for s in [-1., 1.] {
        h.plated
            .screw(bar + Y * (s * 0.034) + X * 0.0016, X, 0.003, 0.44 * s);
    }
    let centre = Vec3::new(-0.299, 0.521, 0.163);
    h.rubber
        .casting(centre, Y * 0.039, Z * 0.012, X * 0.0016, 0.002);
    for s in [-1., 1.] {
        h.plated
            .screw(centre + Y * (s * 0.034) + X * 0.0016, X, 0.002, 0.65 * s);
    }
    let hub = Vec3::new(-0.295, TRIM.y, TRIM.z);
    h.enamel.revolve(
        hub,
        X,
        &[
            [0., 0.047],
            [0.006, 0.046],
            [0.011, 0.041],
            [0.011, 0.024],
            [0.015, 0.02],
            [0.024, 0.017],
            [0.026, 0.016],
            [0.026, 0.],
        ],
        40,
    );
    for i in 0..6 {
        let a = i as f32 * std::f32::consts::TAU / 6.;
        h.plated.screw(
            hub + Vec3::new(0.011, a.sin() * 0.034, a.cos() * 0.034),
            X,
            0.003,
            a,
        );
    }
}

fn friction(h: &mut Housing) {
    let axis = Vec3::new(-0.295, 0.406, 0.179);
    h.enamel.revolve(
        axis,
        X,
        &[
            [0., 0.041],
            [0.003, 0.043],
            [0.005, 0.041],
            [0.006, 0.034],
            [0.011, 0.033],
            [0.011, 0.023],
            [0.016, 0.021],
        ],
        48,
    );
    h.plated.revolve(
        axis,
        X,
        &[
            [0.005, 0.041],
            [0.007, 0.039],
            [0.007, 0.035],
            [0.006, 0.034],
            [0.008, 0.027],
            [0.014, 0.026],
        ],
        48,
    );
    h.rubber.fluted(axis + X * 0.012, X, 0.031, 0.015, 60);
    h.plated.revolve(
        axis,
        X,
        &[
            [0.025, 0.029],
            [0.028, 0.0285],
            [0.029, 0.027],
            [0.029, 0.025],
        ],
        56,
    );
    h.shell
        .tube(axis + X * 0.026, axis + X * 0.0295, 0.0255, 0.0255, 48);
    let p = Vec3::new(-0.295, 0.421, 0.120);
    h.enamel.tube(p, p + X * 0.005, 0.023, 0.022, 36);
    h.plated.revolve(
        p,
        X,
        &[
            [0.005, 0.016],
            [0.008, 0.012],
            [0.008, 0.006],
            [0.027, 0.006],
        ],
        28,
    );
    h.rubber.fluted(p + X * 0.020, X, 0.016, 0.015, 30);
    h.shell.tube(p + X * 0.034, p + X * 0.036, 0.014, 0.013, 28);
    let p = FORE + X * 0.002;
    h.enamel.revolve(
        p,
        X,
        &[
            [0., 0.041],
            [0.006, 0.041],
            [0.009, 0.036],
            [0.009, 0.009],
            [0.013, 0.008],
            [0.014, 0.],
        ],
        40,
    );
    h.plated.screw(p + X * 0.014, X, 0.004, 0.66);
}

fn selectors(h: &mut Housing) {
    let p = Vec3::new(-0.340, 0.537, 0.198);
    h.shell
        .casting(p - Z * 0.014, Y * 0.067, Z * 0.015, X * 0.043, 0.006);
    h.plated
        .casting(p + Z * 0.001, Y * 0.063, X * 0.041, Z * 0.001, 0.004);
    h.rubber
        .casting(p + Z * 0.002, Y * 0.061, X * 0.039, Z * 0.001, 0.003);
    for i in [-1., 1.] {
        let switch = p + Y * i * 0.028 + Z * 0.003;
        h.plated.toggle(switch, Z, -Y * 0.37, 1.13);
        for s in [-1., 1.] {
            let c = p + X * s * 0.033 + Y * i * 0.055 + Z * 0.003;
            h.plated.screw(c, Z, 0.0032, 0.31 * i - 0.41 * s);
        }
    }
}

// The guards stand on the narrow ledge behind the selectors.
fn guards(h: &mut Housing) {
    let ledge = Vec3::new(-0.399, 0.525, 0.188);
    h.shell
        .casting(ledge, Y * 0.111, X * 0.018, Z * 0.008, 0.008);
    for sign in [-1., 1.] {
        let p = ledge + Y * sign * 0.035 + Z * 0.008;
        h.enamel.casting(p, Y * 0.026, X * 0.016, Z * 0.002, 0.003);
        h.plated.toggle(p, Z, Y * 0.6, 0.72);
        for x in [-1., 1.] {
            h.red.casting(
                p + X * x * 0.011 + Z * 0.011,
                Y * 0.019,
                Z * 0.010,
                X * 0.0011,
                0.003,
            );
        }
        h.red
            .casting(p + Z * 0.021, Y * 0.020, X * 0.012, Z * 0.0013, 0.004);
        h.plated.tube(
            p - Y * 0.018 - X * 0.014 + Z * 0.003,
            p - Y * 0.018 + X * 0.014 + Z * 0.003,
            0.002,
            0.002,
            10,
        );
    }
}

fn indicator_lamps(h: &mut Housing) {
    let p = Vec3::new(-0.295, 0.392, 0.031);
    h.enamel.tube(p, p + X * 0.006, 0.022, 0.020, 32);
    h.plated
        .tube(p + X * 0.006, p + X * 0.017, 0.008, 0.008, 18);
    h.ivory.revolve(
        p,
        X,
        &[
            [0.013, 0.008],
            [0.014, 0.015],
            [0.016, 0.017],
            [0.020, 0.017],
            [0.022, 0.016],
            [0.022, 0.],
        ],
        40,
    );
    for (y, r) in [(0.468, 0.008), (0.576, 0.006)] {
        let p = Vec3::new(-0.295, y, 0.162);
        h.plated.tube(p, p + X * 0.006, r + 0.003, r + 0.003, 6);
        h.enamel
            .tube(p + X * 0.006, p + X * 0.013, r + 0.001, r, 20);
        h.rubber.ellipsoid(p + X * 0.013, Vec3::splat(r), 20, 10);
    }
}
