//! Inboard cheek, pivot bosses, selector plate and the outer guarded
//! switches. The landing gear lever emerges through the open back.

use super::{AFT, FORE, Housing, SELECTORS, TAB_PLATE, TRIM, Vec3, X, Y, Z};

pub(super) fn console(h: &mut Housing) {
    cheeks(h);
    ribs(h);
    friction(h);
    selectors(h);
    guards(h);
    indicator_lamps(h);
    marks(h);
}

fn cheeks(h: &mut Housing) {
    let mid = Vec3::new(AFT.x, 0.518, 0.031);
    for side in [0., -0.076] {
        let p = mid + X * side;
        h.shell.casting(p, Y * 0.175, Z * 0.146, X * 0.002, 0.011);

        for (axis, r) in [(AFT, 0.0655), (FORE, 0.059)] {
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
        mid - Z * 0.148 - X * 0.038,
        X * 0.040,
        Y * 0.175,
        Z * 0.004,
        0.004,
    );
    // Wire returns on the rear edges leave room between the cheeks for
    // the gear lever at both limits of travel.
    for x in [-0.385, -0.309] {
        let rear = Vec3::new(x, 0.342, 0.035);
        h.plated
            .tube(rear - Z * 0.14, rear + Z * 0.164, 0.002, 0.002, 10);
        h.enamel.casting(
            rear + X * (-0.347 - x) * 0.255,
            X * 0.0095,
            Z * 0.136,
            Y * 0.002,
            0.003,
        );
    }
    h.shell.casting(
        Vec3::new(-0.347, 0.693, 0.012),
        X * 0.038,
        Z * 0.130,
        Y * 0.002,
        0.004,
    );
    for dz in [0.105, -0.106] {
        h.enamel.casting(
            mid + Z * dz - X * 0.043,
            X * 0.033,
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
        Vec3::new(-0.347, 0.344, 0.196),
        X * 0.0375,
        Z * 0.014,
        Y * 0.002,
        0.002,
    );
    for row in 0..4 {
        let p = Vec3::new(-0.347, 0.341, 0.196 - row as f32 * 0.022);
        h.shell.casting(p, X * 0.038, Z * 0.0108, Y * 0.002, 0.002);
        for x in [-0.029, -0.010, 0.010, 0.029] {
            h.plated.screw(
                p + X * x - Y * 0.002,
                -Y,
                0.0031,
                x * 37. + row as f32 * 1.82,
            );
        }
    }
    for y in [0.353, 0.474, 0.685] {
        for i in 0..8 {
            let z = 0.134 - i as f32 * 0.036;
            let p = Vec3::new(-0.307, y, z);
            h.plated.screw(p, X, 0.00345, 3.7 * i as f32 + y);
        }
    }
    let bar = Vec3::new(-0.305, 0.404, 0.066);
    h.enamel
        .casting(bar, Y * 0.041, Z * 0.010, X * 0.0016, 0.004);
    for s in [-1., 1.] {
        h.plated
            .screw(bar + Y * (s * 0.034) + X * 0.0016, X, 0.003, 0.44 * s);
    }
    let centre = TAB_PLATE;
    h.rubber
        .casting(centre, Y * 0.039, Z * 0.012, X * 0.0016, 0.002);
    for s in [-1., 1.] {
        h.plated
            .screw(centre + Y * (s * 0.034) + X * 0.0016, X, 0.002, 0.65 * s);
    }
    let hub = Vec3::new(-0.307, TRIM.y, TRIM.z);
    h.enamel.revolve(
        hub,
        X,
        &[
            [0., 0.047],
            [0.0025, 0.047],
            [0.0045, 0.045],
            [0.0045, 0.023],
            [0.006, 0.020],
            [0.008, 0.018],
            [0.008, 0.012],
            [0.012, 0.010],
            [0.013, 0.008],
            [0.013, 0.],
        ],
        40,
    );
    for i in 0..6 {
        let a = i as f32 * std::f32::consts::TAU / 6.;
        h.plated.screw(
            hub + Vec3::new(0.0045, a.sin() * 0.034, a.cos() * 0.034),
            X,
            0.003,
            a,
        );
    }
}

fn friction(h: &mut Housing) {
    let axis = AFT + X * 0.0025 - Y * 0.003 + Z * 0.002;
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
    let p = Vec3::new(-0.307, 0.411, 0.125);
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
    let p = SELECTORS;
    h.shell
        .casting(p - Z * 0.014, Y * 0.069, Z * 0.015, X * 0.039, 0.006);
    h.plated
        .casting(p + Z * 0.001, Y * 0.065, X * 0.037, Z * 0.001, 0.004);
    h.rubber
        .casting(p + Z * 0.002, Y * 0.063, X * 0.035, Z * 0.001, 0.003);
    for i in [-1., 1.] {
        let switch = p + X * 0.006 + Y * (0.012 + i * 0.027) + Z * 0.003;
        h.plated.revolve(
            switch,
            Z,
            &[[0., 0.010], [0.0007, 0.0096], [0.0007, 0.007]],
            28,
        );
        h.plated.toggle(switch, Z, -Y * 0.17 + X * 0.21, 1.0);
        let tip = switch + Z * 0.004 + (-Y * 0.17 + X * 0.21 + Z).normalize() * 0.019;
        h.ivory
            .ellipsoid(tip, Vec3::new(0.0032, 0.0035, 0.002), 18, 10);
        h.ivory.tube(
            switch - Z * 0.0001 - Y * 0.015,
            switch + Z * 0.00038 - Y * 0.015,
            0.0018,
            0.0018,
            16,
        );
        for s in [-1., 1.] {
            let c = p + X * s * 0.033 + Y * i * 0.055 + Z * 0.003;
            h.plated.screw(c, Z, 0.0032, 0.31 * i - 0.41 * s);
        }
    }
}

// The guards stand on the narrow ledge behind the selectors.
fn guards(h: &mut Housing) {
    let ledge = Vec3::new(-0.403, 0.540, 0.160);
    h.shell
        .casting(ledge, Y * 0.107, X * 0.018, Z * 0.008, 0.008);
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
    let p = Vec3::new(-0.307, 0.372, 0.024);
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
    for (y, r) in [(0.464, 0.008), (0.576, 0.006)] {
        let p = Vec3::new(-0.307, y, 0.150);
        h.plated.tube(p, p + X * 0.006, r + 0.003, r + 0.003, 6);
        h.enamel
            .tube(p + X * 0.006, p + X * 0.013, r + 0.001, r, 20);
        h.rubber.ellipsoid(p + X * 0.013, Vec3::splat(r), 20, 10);
    }
}

fn marks(h: &mut Housing) {
    let p = TAB_PLATE + X * 0.0018;
    for sign in [-1., 1.] {
        let a = p + Y * (sign * 0.023);
        h.ivory.slab(a, X * 0.00018, Y * 0.0066, Z * 0.0006);
        for dz in [-1., 1.] {
            let d = Y * (0.0017 * sign) + Z * (0.0015 * dz);
            h.ivory.slab(
                a + Y * (sign * 0.005) - d,
                X * 0.0002,
                d,
                X.cross(d).normalize() * 0.00068,
            );
        }
    }
    for i in 0..8 {
        let t = -1.12 + i as f32 * 0.32;
        let normal = Y * t.sin() + Z * t.cos();
        let base = AFT + X * 0.0024 + normal * 0.0575;
        h.enamel.tube(base, base + X * 0.0008, 0.004, 0.004, 18);
        h.plated.screw(base + X * 0.0008, X, 0.0027, 1.15 + t);
    }
    for j in 0..=26 {
        let angle = -1.05 + j as f32 * 0.065;
        let n = Y * angle.sin() + Z * angle.cos();
        let len = if j % 5 == 0 { 0.0035 } else { 0.0019 };
        h.ivory.slab(
            AFT + X * 0.00269 + n * (0.052 - len),
            X * 0.00018,
            n * len,
            n.cross(X) * 0.00043,
        );
    }
    for base in [AFT, FORE] {
        let arc = (0..=44)
            .map(|i| {
                let angle = (i as f32 / 22. - 1.) * 1.08;
                let n = Y * angle.sin() + Z * angle.cos();
                let r = if base == AFT { 0.062 } else { 0.054 };
                base + X * 0.0024 + n * r
            })
            .collect::<Vec<_>>();
        h.enamel.conduit(&arc, 0.0008, 8);
    }
}
