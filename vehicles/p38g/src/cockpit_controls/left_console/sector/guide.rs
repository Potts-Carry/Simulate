//! Separate folded slot edges, with a bright wear land and an enamel
//! crown. The four open grooves survive an end-on view from the seat.

use super::{AFT, GOVERNOR, Housing, MeshBuilder, OFFSETS, Vec3, WIDTH, X, radial, slot};
use crate::mesh::Inside;

const HALF_SLOT: f32 = 0.00365;

pub(super) fn channels(h: &mut Housing, origin: Vec3, r: f32, range: f32) {
    let mut start = 0.;
    for (index, x) in OFFSETS.into_iter().enumerate() {
        band(h, origin, start, x - HALF_SLOT, r, range);
        start = x + HALF_SLOT;
        let pivot = if origin == AFT && index >= 2 {
            GOVERNOR
        } else {
            origin
        };
        let base = slot(pivot, x);
        // Leave the keeper clear of the lever eye on both faces.
        h.rubber
            .tube(base - X * 0.0045, base + X * 0.0045, 0.0056, 0.0056, 32);
        for hand in [-1., 1.] {
            h.rubber.tube(
                base + X * (0.00325 * hand),
                base + X * (0.00455 * hand),
                0.012,
                0.0135,
                36,
            );
        }
    }
    band(h, origin, start, WIDTH, r, range);
    for s in [-1., 1.] {
        stop(h, origin, r, range * s);
    }
}

fn band(h: &mut Housing, origin: Vec3, start: f32, end: f32, r: f32, range: f32) {
    let w = (end - start) * 0.5;
    let c = slot(origin, start + w);
    let rings = (0..=48)
        .map(|i| {
            let n = radial(range * (i as f32 / 24. - 1.));
            let at = |x: f32, d: f32| c + X * x + n * d;
            vec![
                at(-w, 0.009),
                at(-w, r - 0.0015),
                at(-w + 0.0004, r - 0.00045),
                at(-w + 0.001, r),
                at(w - 0.001, r),
                at(w - 0.0004, r - 0.00045),
                at(w, r - 0.0015),
                at(w, 0.009),
            ]
        })
        .collect::<Vec<_>>();
    h.enamel.loft(&rings, true, Inside::Axis);
    for s in [-1., 1.] {
        if (start == 0. && s > 0.) || (end == WIDTH && s < 0.) {
            continue;
        }
        lip(&mut h.plated, c + X * (s * (w - 0.0006)), r, range);
    }
    if w < 0.003 {
        return;
    }
    for i in [-13, -10, 9, 13] {
        let n = radial(range * i as f32 / 16.);
        h.plated
            .screw(c + n * r, n, 0.00235, i as f32 * 0.513 + start * 71.);
    }
    // White scale ticks run up one edge. Keep the rest of the crown
    // clear for the lengthwise legends.
    for i in -6_i32..=6 {
        let n = radial(i as f32 * 0.073);
        let len = if i % 3 == 0 { 0.0013 } else { 0.00072 };
        h.ivory.slab(
            c + X * (w - 0.00135 - len) + n * (r + 0.00006),
            X * len,
            n.cross(X) * 0.00034,
            n * 0.000090,
        );
    }
}

fn lip(mesh: &mut MeshBuilder, c: Vec3, r: f32, range: f32) {
    let arc = (0..=48)
        .map(|i| c + radial(range * (i as f32 / 24. - 1.)) * (r - 0.00042))
        .collect::<Vec<_>>();
    mesh.conduit(&arc, 0.00054, 8);
}

fn stop(h: &mut Housing, origin: Vec3, r: f32, t: f32) {
    let n = radial(t);
    let face = n.cross(X) * t.signum();
    let p = slot(origin, WIDTH * 0.5) + n * (r - 0.005);
    h.shell
        .casting(p, X * 0.038, n * 0.005, face * 0.002, 0.0015);
    for x in [-0.031, -0.009, 0.009, 0.031] {
        let bolt = p + face * 0.002 + X * x;
        h.enamel.tube(bolt, bolt + face * 0.001, 0.004, 0.0039, 18);
        h.plated
            .screw(bolt + face * 0.001, face, 0.003, x * 76. + t);
    }
}
