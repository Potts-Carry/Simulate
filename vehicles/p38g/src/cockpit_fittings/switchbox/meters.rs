//! Fixed electrical meters in the sloping face, with narrow fan scales.
//! The G photograph shows two meters. The H illustration only supplies
//! detail for the voltmeter. Neither is a live electrical indication.

use super::{BoxParts, MeshBuilder, P38MeshPrim, P38PartRole, X, fixed, upper};
use crate::instrument_panel::COVER_GLASS;

// Independent fits of the two outer rims in Z-4986. Keep the
// offset between their axes on the same sloping sheet.
pub(super) const METERS: [(f32, f32, f32); 2] =
    [(0.26265, 0.0731, 0.03290), (0.337, 0.07475, 0.03114)];

pub(super) fn build(p: &mut BoxParts) -> P38MeshPrim {
    let mut glass = MeshBuilder::new();
    let plane = upper();
    let n = plane.normal;
    for (x, h, r) in METERS {
        let c = plane.at(x, h);
        p.black.revolve(
            c,
            n,
            &[
                [0., r],
                [0.003, r],
                [0.005, r - 0.0005],
                [0.0065, r - 0.0014],
                [0.008, r - 0.003],
                [0.008, r - 0.005],
                [0.007, r - 0.0054],
                [0.0025, r - 0.0054],
                [0.0025, r - 0.0047],
                [-0.005, r - 0.0047],
                [-0.005, r - 0.00436],
                [0., r - 0.00436],
                [0., r],
            ],
            64,
        );
        p.rims.revolve(
            c,
            n,
            &[
                [0.0046, r - 0.00032],
                [0.00485, r - 0.00016],
                [0.00536, r - 0.00022],
                [0.00680, r - 0.00119],
                [0.00734, r - 0.00192],
                [0.00740, r - 0.00212],
                [0.00718, r - 0.00214],
                [0.00646, r - 0.0014],
                [0.00496, r - 0.00050],
                [0.0046, r - 0.00032],
            ],
            64,
        );
        p.rubber.tube(c, c + n * 0.0024, r - 0.005, r - 0.005, 64);
        for sign in [-1., 1.] {
            p.tin.screw(
                c + X * sign * (r - 0.0037) + n * 0.008,
                n,
                0.00115,
                1.01 * sign,
            );
        }
        glass.revolve(
            c,
            n,
            &[
                [0.0051, 0.],
                [0.00505, r * 0.43],
                [0.0048, r - 0.00548],
                [0.0062, r - 0.00548],
                [0.00645, r * 0.43],
                [0.0065, 0.],
            ],
            64,
        );
    }
    scale(p, 0, -0.86);
    scale(p, 1, 0.);
    let mut prim = fixed(
        "/P38g/CockpitInterior/SwitchBoxes/CoverGlass",
        P38PartRole::CabinInterior,
        COVER_GLASS,
        glass,
    );
    prim.double_sided = true;
    prim
}

fn scale(p: &mut BoxParts, index: usize, reading: f32) {
    let Some(&(x, h, r)) = METERS.get(index) else {
        return;
    };
    let face = upper();
    let n = face.normal;
    let v = face.up;
    let c = face.at(x, h);
    let pin = c - v * (r * 0.394) + n * 0.00265;
    let reach = r * 0.9;
    let ray = |a: f32| X * a.sin() + v * a.cos();
    let count = if index == 0 { 30 } else { 40 };
    let sweep = |t: f32| ray((2. * t - 1.) * 0.985);
    let arc: Vec<_> = (0..=48)
        .map(|i| pin + sweep(i as f32 / 48.) * reach)
        .collect();
    p.lettering.conduit(&arc, 0.00045, 6);
    for i in 0..=count {
        let d = sweep(i as f32 / count as f32);
        let (len, w) = if i % 5 == 0 {
            (0.005, 0.00049)
        } else {
            (0.0022, 0.00028)
        };
        p.lettering.slab(
            pin + d * (reach - len * 0.5),
            d * (len * 0.5),
            n.cross(d) * w,
            n * 0.00015,
        );
    }
    // A stamped brass pointer and its collar stand above the ink but
    // remain behind the bowed crystal.
    let hand = ray(reading);
    let pivot = pin + n * 0.0012;
    let extent = reach - 0.002;
    p.lettering.slab(
        pivot + hand * (extent * 0.5),
        hand * (extent * 0.5),
        n.cross(hand) * 0.0005,
        n * 0.0002,
    );
    p.metal.revolve(
        pin,
        n,
        &[
            [0., 0.],
            [0., 0.0038],
            [0.00096, 0.0038],
            [0.00139, 0.0031],
            [0.00139, 0.],
        ],
        24,
    );
    p.rubber.screw(pin + n * 0.0014, n, 0.0016, 0.71);
    for sign in [-1., 1.] {
        p.tin
            .screw(pin + X * (r * 0.372 * sign), n, 0.0013, sign * 0.91);
    }
}
