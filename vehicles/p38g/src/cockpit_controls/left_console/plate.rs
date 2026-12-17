//! Inboard cheek, pivot bosses, selector plate and the outer guarded
//! switches. The landing gear lever emerges through the open back.

use super::{AFT, ALONG, FORE, Housing, SELECTORS, TAB_PLATE, TRIM, VERTICAL, Vec3, X, Y, Z};

pub(super) fn console(h: &mut Housing) {
    super::cheek::cheeks(h);
    trim_plate(h);
    super::adjust::controls(h);
    front_boss(h);
    selectors(h);
    guards(h);
    annunciator(h);
    housing(h);
    marks(h);
}

fn trim_plate(h: &mut Housing) {
    let centre = TAB_PLATE;
    h.rubber
        .casting(centre, ALONG * 0.024, VERTICAL * 0.0122, X * 0.0016, 0.002);
    for s in [-1., 1.] {
        h.plated.screw(
            centre + ALONG * (s * 0.0204) + VERTICAL * 0.0074 + X * 0.0016,
            X,
            0.0019,
            0.65 * s,
        );
    }
    let hub = Vec3::new(-0.307, TRIM.y, TRIM.z);
    h.enamel.revolve(
        hub,
        X,
        &[
            [0., 0.],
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

fn front_boss(h: &mut Housing) {
    let p = FORE + X * 0.002;
    h.enamel.revolve(
        p,
        X,
        &[
            [0., 0.],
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
            &[
                [0., 0.010],
                [0.0007, 0.0096],
                [0.0007, 0.007],
                [0., 0.007],
                [0., 0.010],
            ],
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

// Fig. 6 shows a projecting warning light. In 061019-F-1234P-003
// there is only a fine circular outline at that location.
fn annunciator(h: &mut Housing) {
    let disk = Vec3::new(-0.30665, 0.491, 0.150);
    h.enamel.tube(disk, disk + X * 0.00065, 0.0172, 0.0172, 52);
    h.shell.revolve(
        disk,
        X,
        &[
            [0.00062, 0.],
            [0.00062, 0.0157],
            [0.0014, 0.0157],
            [0.0019, 0.0151],
            [0.002, 0.012],
            [0.002, 0.],
        ],
        52,
    );
    let p = Vec3::new(-0.30665, 0.587, 0.136);
    h.plated.tube(p, p + X * 0.004, 0.0096, 0.0096, 6);
    h.enamel.revolve(
        p,
        X,
        &[
            [0.0037, 0.],
            [0.0037, 0.0086],
            [0.006, 0.0086],
            [0.007, 0.008],
            [0.011, 0.0078],
            [0.012, 0.007],
            [0.012, 0.],
        ],
        32,
    );
    h.rubber
        .tube(p + X * 0.0118, p + X * 0.016, 0.0058, 0.0056, 32);
    h.rubber
        .ellipsoid(p + X * 0.016, Vec3::new(0.0018, 0.0056, 0.0056), 24, 10);
}

fn housing(h: &mut Housing) {
    let base = Vec3::new(-0.30665, TRIM.y, TRIM.z);
    let along = |t: f32| Y * t.sin() + Z * t.cos();
    let section = (0..=44)
        .map(|i| {
            let n = along(-1.21 + i as f32 * 0.055);
            let p = |x: f32, r: f32| base + X * x + n * r;
            vec![
                p(0., 0.044),
                p(0., 0.073),
                p(0.003, 0.073),
                p(0.0045, 0.071),
                p(0.0045, 0.054),
                p(0.0062, 0.052),
                p(0.0062, 0.045),
            ]
        })
        .collect::<Vec<_>>();
    h.enamel.folded_channel(&section);
    for i in [-1., 1.] {
        for t in [0.55, 1.10] {
            let b = base + along(i * t) * 0.0655 + X * 0.0045;
            h.plated.screw(b, X, 0.0032, i * t - 0.32);
        }
    }
    let lug = base + Z * 0.062;
    h.shell
        .casting(lug + X * 0.006, Y * 0.0105, Z * 0.009, X * 0.002, 0.002);
    h.plated.screw(lug + X * 0.008, X, 0.0049, 0.85);
    let rim = (0..=28)
        .map(|i| base + X * 0.0045 + along((i as f32 - 14.) * 0.046) * 0.071)
        .collect::<Vec<_>>();
    h.plated.conduit(&rim, 0.00094, 10);
}

fn marks(h: &mut Housing) {
    let p = TAB_PLATE + X * 0.0018;
    for sign in [-1., 1.] {
        let a = p + ALONG * (sign * 0.0185) - VERTICAL * 0.003;
        h.ivory
            .slab(a, X * 0.00018, ALONG * 0.00435, VERTICAL * 0.0006);
        for dz in [-1., 1.] {
            let d = ALONG * (0.00145 * sign) + VERTICAL * (0.00145 * dz);
            h.ivory.slab(
                a + ALONG * (sign * 0.004) - d,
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
