//! Upper contact plates. The shanks and their shadows are distinct
//! in Z-4986 and the left wing view. Use the high points on both
//! exposures for the rake of the bats. The fastener heads, bushes
//! and neutral positions are inferred. T.O. 01-75F-1 fig. 5 and
//! section II specify separate START and ENGAGE from 42-12867.

use glam::Quat;

use super::{BoxParts, P38MeshPrim, Vec3, X, Z, printed, tray, upper};
use crate::mesh::plate::punched_plate;

const OIL: [f32; 2] = [0.037, 0.0605];
const BANK: [f32; 2] = [0.129, 0.0785];

fn faceplate(
    key: &str,
    [x, h]: [f32; 2],
    [w, b]: [f32; 2],
    t: f32,
    holes: &[([f32; 2], f32)],
) -> P38MeshPrim {
    let p = upper();
    let cut = 0.00185;
    let edge = [
        [x - w, h - b + cut],
        [x - w, h + b - cut],
        [x - w + cut, h + b],
        [x + w - cut, h + b],
        [x + w, h + b - cut],
        [x + w, h - b + cut],
        [x + w - cut, h - b],
        [x - w + cut, h - b],
    ];
    let mesh = punched_plate(&edge, t, holes)
        .placed(super::FOLD + p.normal * t, Quat::from_rotation_arc(Z, p.up));
    printed(key, p.at(x, h), w.max(b), mesh)
}

pub(super) fn build(p: &mut BoxParts) -> [P38MeshPrim; 2] {
    let deck = upper();
    let holes = tray::SWITCHES.map(|x| ([x, tray::ROW], 0.0048));
    for (i, ([x, h], _)) in holes.into_iter().enumerate() {
        let c = deck.at(x, h);
        if i == 2 {
            button(p, c, 0.0012);
        } else {
            bat(p, c, deck.normal, deck.up);
        }
        for y in [0.050, 0.107] {
            p.tin.screw(
                deck.at(x, y) + deck.normal * 0.0012,
                deck.normal,
                0.00173,
                x * 94. + y * 6.,
            );
        }
    }
    for sign in [-1., 1.] {
        let edge = deck.at(OIL[0] + sign * 0.02221, OIL[1]) + deck.normal * 0.00125;
        p.tin.casting(
            edge,
            deck.up * 0.02762,
            deck.normal * 0.00123,
            X * 0.00041,
            0.00086,
        );
    }
    let [x, h] = tray::PAIR;
    let bores = [-0.01, 0.01].map(|u| ([x + u, h], 0.0045));
    for ([u, v], _) in bores {
        button(p, deck.at(u, v), 0.00178);
        for y in [0.0367, 0.085] {
            p.tin.screw(
                deck.at(u, y) + deck.normal * 0.00178,
                deck.normal,
                0.00186,
                u * 99. + y * 37.,
            );
        }
    }
    [
        faceplate("light_switches", BANK, [0.069, 0.0325], 0.0006, &holes),
        faceplate("oil_dilution", OIL, [0.0218, 0.0295], 0.00089, &bores),
    ]
}

// A thin ring and a hex nut retain the threaded neck on either
// plate. The six-sided return needs a larger radius than the shaft
// so the flats miss the rolled thread.
fn bush(p: &mut BoxParts, c: Vec3, n: Vec3, t: f32) {
    let a = c + n * t;
    p.tin.revolve(
        a,
        n,
        &[
            [0., 0.00686],
            [0.00027, 0.00707],
            [0.00073, 0.00688],
            [0.00073, 0.00435],
            [0., 0.00435],
            [0., 0.00686],
        ],
        28,
    );
    p.metal.revolve(
        a,
        n,
        &[
            [0.00073, 0.00604],
            [0.00122, 0.00681],
            [0.0031, 0.00681],
            [0.00351, 0.00608],
            [0.00351, 0.00514],
            [0.00073, 0.00514],
            [0.00073, 0.00604],
        ],
        6,
    );
    p.tin.revolve(
        a,
        n,
        &[
            [-0.0074, 0.],
            [-0.0074, 0.00557],
            [-t - 0.0022, 0.00557],
            [-t - 0.0022, 0.00419],
            [0.00445, 0.00419],
            [0.00487, 0.00382],
            [0.00487, 0.00304],
            [0.00304, 0.00285],
            [0.00304, 0.],
        ],
        24,
    );
}

fn bat(p: &mut BoxParts, c: Vec3, n: Vec3, v: Vec3) {
    bush(p, c, n, 0.0012);
    p.rubber
        .tube(c + n * 0.00424, c + n * 0.00628, 0.00282, 0.00263, 20);
    let dir = (n + v * 1.05).normalize();
    let pivot = c + n * 0.00624;
    p.metal.revolve(
        pivot,
        dir,
        &[
            [-0.0015, 0.],
            [-0.0015, 0.00166],
            [0.00268, 0.00173],
            [0.00850, 0.00212],
            [0.01155, 0.00269],
            [0.01343, 0.00292],
            [0.01474, 0.00271],
            [0.01550, 0.00212],
            [0.01608, 0.00111],
            [0.01632, 0.],
        ],
        20,
    );
}

fn button(p: &mut BoxParts, c: Vec3, t: f32) {
    let n = upper().normal;
    bush(p, c, n, t);
    let seat = c + n * (t + 0.00305);
    p.rubber.revolve(
        seat,
        n,
        &[
            [0., 0.],
            [0., 0.0028],
            [0.00186, 0.0028],
            [0.00216, 0.00474],
            [0.00254, 0.00514],
            [0.0037, 0.00518],
            [0.00407, 0.0047],
            [0.00407, 0.00427],
            [0.00286, 0.00417],
            [0.00286, 0.],
        ],
        24,
    );
    p.lettering.revolve(
        seat,
        n,
        &[
            [0.00286, 0.],
            [0.00286, 0.00388],
            [0.00631, 0.00392],
            [0.00735, 0.00376],
            [0.00799, 0.00327],
            [0.00829, 0.00243],
            [0.00848, 0.],
        ],
        24,
    );
}
