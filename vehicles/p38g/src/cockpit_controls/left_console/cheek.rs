//! Inboard cheek and the turned-back lip beside the gear lever. The
//! centres of the paired heads in the two wing views constrain the
//! rake of the rear edge independently of the circles at the top.

use super::{AFT, FORE, Housing, Vec3, X, Y, Z};
use std::f32::consts::FRAC_PI_2;

const SLOPE: f32 = 0.058;
const BACK: f32 = 0.34125;
const BASE: f32 = -0.117;

fn rear(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, BACK + SLOPE * (z - AFT.z), z)
}

pub(super) fn cheeks(h: &mut Housing) {
    for (x, hand) in [(AFT.x, -1.), (AFT.x - 0.076, 1.)] {
        let back = Vec3::new(0., SLOPE, 1.).normalize();
        let forward = back.cross(X);
        let mut edge = vec![
            rear(x, BASE + 0.007),
            rear(x, BASE + 0.002) + Y * 0.002,
            rear(x, BASE) + Y * 0.008,
            Vec3::new(x, 0.680, BASE),
            Vec3::new(x, 0.688, BASE + 0.004),
            Vec3::new(x, 0.690, BASE + 0.011),
        ];
        for (axis, r) in [(FORE, 0.0588), (AFT, 0.0645)] {
            let origin = Vec3::new(x, axis.y, axis.z);
            let arc = (0..=40)
                .map(|i| {
                    let (s, c) = (FRAC_PI_2 * (1. - i as f32 / 20.)).sin_cos();
                    origin + (Y * s + Z * c) * r
                })
                .collect::<Vec<_>>();
            h.plated.conduit(&arc, 0.00175, 10);
            edge.extend(arc);
        }
        h.shell.folded_channel(
            &[-1., 1.].map(|s| edge.iter().map(|p| *p + X * (s * 0.00235)).collect()),
        );
        let a = rear(x, BASE + 0.008);
        let b = rear(x, AFT.z);
        h.plated.tube(a, b, 0.0019, 0.0019, 12);
        let half = if hand < 0. { 0.008 } else { 0.0097 };
        h.enamel.casting(
            (a + b) * 0.5 + X * ((half + 0.0003) * hand) + forward * 0.002,
            X * half,
            back * (a.distance(b) * 0.5),
            forward * 0.0018,
            0.004,
        );
    }
    rear_panels(h);
    gear_slot(h);
    side_rows(h);
    shelves(h);
}

fn rear_panels(h: &mut Housing) {
    let up = Vec3::new(0., SLOPE, 1.).normalize();
    let n = X.cross(up);
    // The two rows on each strap are closer to each other than to
    // the next pair, and the inner pair steps towards the gear slot.
    for (z, offset) in [(0.19085, 0.), (0.1574, 0.00465), (0.124, 0.)] {
        let p = rear(-0.347, z);
        h.shell
            .casting(p - n * 0.0015, X * 0.038, up * 0.01655, n * 0.0018, 0.002);
        for col in 0..4 {
            let x = 0.034 - col as f32 * 0.0202 - offset;
            for sign in [-1., 1.] {
                let a = p + X * x + up * (sign * 0.0057) + n * 0.0003;
                h.enamel.tube(a, a + n * 0.0007, 0.004, 0.0038, 16);
                h.plated
                    .screw(a + n * 0.0007, n, 0.0031, x * 56. + z * 63. + sign);
            }
        }
    }
}

fn side_rows(h: &mut Housing) {
    for i in 0..11 {
        let z = 0.139 - i as f32 * 0.0254;
        for y in [0.4775, 0.6885] {
            let a = Vec3::new(-0.30665, y + SLOPE * z, z);
            h.plated.screw(a, X, 0.0030, 2.71 * i as f32 + y);
        }
    }
    for (i, z) in [0.154, 0.121, 0.084, 0.009, -0.044, -0.087]
        .into_iter()
        .enumerate()
    {
        let a = rear(-0.30665, z) + Y * 0.008;
        h.plated.screw(a, X, 0.0029, 2.71 * i as f32);
    }
}

fn shelves(h: &mut Housing) {
    let mid = Vec3::new(-0.347, 0.511, 0.031);
    h.enamel
        .casting(mid - Z * 0.148, X * 0.039, Y * 0.188, Z * 0.003, 0.005);
    let up = (Z + Y * SLOPE).normalize();
    h.shell.casting(
        Vec3::new(-0.347, 0.699, 0.020),
        X * 0.037,
        up * 0.132,
        up.cross(X) * 0.002,
        0.004,
    );
    for dz in [0.105, -0.106] {
        h.enamel.casting(
            mid + Z * dz - X * 0.005,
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

// The exposed return ends just below the paired screw straps. Both
// edges of the blade pass through the same opening at every setting.
fn gear_slot(h: &mut Housing) {
    let up = (Z + Y * SLOPE).normalize();
    let back = X.cross(up);
    let at = |x, z| rear(x, z) + back * 0.00035;
    let plate = |x, z, w, r| (at(x, z) - back * 0.00165, X * w, up * r, back * 0.00165);
    for args in [
        plate(-0.352, 0.0609, 0.01325, 0.0458),
        plate(-0.34525, -0.04685, 0.020, 0.0618),
    ] {
        let (p, u, v, n) = args;
        h.enamel.casting(p, u, v, n, 0.0016);
    }
    let c = at(-0.3535, 0.054);
    h.rubber.casting(
        c + back * 0.00135,
        up * 0.038,
        X * 0.0091,
        back * 0.00135,
        0.0028,
    );
    h.plated.casting(
        c + back * 0.0032,
        up * 0.026,
        X * 0.002,
        back * 0.0005,
        0.0016,
    );
    for sign in [-1., 1.] {
        h.plated.screw(
            c + back * 0.0027 + up * (0.0315 * sign),
            back,
            0.0035,
            1.04 + sign,
        );
    }
    let b = at(-0.34525, -0.059);
    h.shell.casting(
        b + back * 0.001,
        up * 0.032,
        X * 0.0195,
        back * 0.001,
        0.0028,
    );
    for sign in [-1., 1.] {
        h.plated.screw(
            b + back * 0.002 + X * (sign * 0.013) - up * 0.022,
            back,
            0.00335,
            0.37 + sign,
        );
    }
}
