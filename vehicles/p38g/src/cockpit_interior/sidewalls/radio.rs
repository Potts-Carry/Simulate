//! SCR-522 control head on the starboard wall (T.O. 01-75FB-1 fig. 8).
//! Case, mounting pattern and legends from AN 16-40SCR522-2, figs. 2-6
//! and 2-7. Use the BC-602-B as a dimensional proxy. Neither the red
//! resin colour nor the suffix can be established from Z-4972.
//! <https://www.radiomanual.info/schemi/Surplus_NATO/SCR-522A_SCR-542A_user_AN16-40SCR522-2_1944.pdf#page=17>
//! <https://image.invaluable.com/housePhotos/ripleyauctions/63/808663/H0071-L430287848_original.JPG>

use glam::Vec3;

use super::{Liners, wall};
use crate::cockpit_placards::P38Placard;
use crate::drawing::INCH_M;
use crate::mesh::{MeshBuilder, fair_curve};

// The five crowns and the four inboard corners set the installed attitude.
// Origin at the middle of the inboard edge of the button face.
const EDGE: Vec3 = Vec3::new(0.3136, 0.3012, 0.272);
const ACROSS: Vec3 = Vec3::new(0.99824, 0., 0.05931);
const FWD: Vec3 = Vec3::new(0.00558, 0.99556, -0.09394);
const UP: Vec3 = Vec3::new(-0.05905, 0.09411, 0.99381);
const WIDTH: f32 = (1. + 15. / 16.) * INCH_M;
const LENGTH: f32 = (5. + 9. / 16.) * INCH_M;
const DEPTH: f32 = 3.75 * INCH_M;
const BUTTON: f32 = (23. / 32.) * INCH_M;
const STRIP: f32 = (1. + 15. / 32.) * INCH_M;
const LEVER: f32 = -0.5 * LENGTH + (15. / 32.) * INCH_M;

// The pitch is scaled off the five circles against the length dimension.
fn row(i: usize) -> f32 {
    LENGTH * 0.5 - (i + 1) as f32 * 0.75 * INCH_M
}

pub(super) fn populate(p: &mut Liners, black: &mut MeshBuilder, resin: &mut MeshBuilder) {
    let half = ACROSS * (WIDTH * 0.5);
    let body = EDGE + half - UP * (DEPTH * 0.5);
    black.casting(
        body,
        half - ACROSS * 0.001,
        FWD * (LENGTH * 0.5),
        UP * (DEPTH * 0.5),
        0.003,
    );
    for side in [-1., 1.] {
        let rim = body + (half - ACROSS * 0.00085) * side;
        black.casting(
            rim,
            FWD * (LENGTH * 0.5),
            UP * (DEPTH * 0.5),
            ACROSS * 0.00085,
            0.002,
        );
        for u in [-1., 1.] {
            for v in [-1., 1.] {
                let base = rim + ACROSS * (side * 0.00085) + FWD * (u * 0.0649) + UP * (v * 0.030);
                p.metal.screw(base, ACROSS * side, 0.0021, u * 1.62 + v);
            }
        }
    }
    supports(p, body + half);
    data_plates(p, black, body - half);
    connector(p, body - UP * (DEPTH * 0.5));
    buttons(p, black, resin);
    indicators(p, black);
    selector(p, black);
}

fn supports(p: &mut Liners, back: Vec3) {
    for sign in [-1., 1.] {
        let foot = back + FWD * (sign * 1.49 * INCH_M);
        let end = wall(1., foot.y, foot.z, 0.008);
        let bridge = end - foot;
        p.skin.casting(
            foot + bridge * 0.5,
            FWD * 0.007,
            UP * 0.030,
            bridge * 0.5,
            0.0025,
        );
        for t in [-1., 1.] {
            let a = foot + UP * (t * 0.835 * INCH_M);
            p.metal.tube(a, a + ACROSS * 0.003, 0.0043, 0.0043, 6);
        }
    }
}

fn data_plates(p: &mut Liners, black: &mut MeshBuilder, centre: Vec3) {
    for (dz, h) in [(0.016, 0.0135), (-0.014, 0.012)] {
        let plate = centre + UP * dz - FWD * 0.005;
        p.metal
            .casting(plate, FWD * 0.034, UP * h, ACROSS * 0.0009, 0.0015);
        if dz < 0. {
            black.casting(
                plate - ACROSS * 0.001,
                FWD * 0.032,
                UP * (h - 0.0015),
                ACROSS * 0.0004,
                0.001,
            );
        }
        for sign in [-1., 1.] {
            for v in [-1., 1.] {
                p.metal.screw(
                    plate - ACROSS * 0.0014 + FWD * (sign * 0.029) + UP * ((h - 0.003) * v),
                    -ACROSS,
                    0.00125,
                    sign * 1.19,
                );
            }
        }
    }
}

pub(super) fn drop_clip() -> Vec3 {
    EDGE + ACROSS * 0.007 - FWD * 0.033 - UP * (DEPTH - 0.001)
}

fn connector(p: &mut Liners, base: Vec3) {
    let down = -UP;
    p.metal
        .casting(base, ACROSS * 0.021, FWD * 0.024, down * 0.001, 0.003);
    for side in [-1., 1.] {
        for end in [-1., 1.] {
            p.metal.screw(
                base + down * 0.001 + ACROSS * (0.016 * side) + FWD * (0.020 * end),
                down,
                0.0026,
                end,
            );
        }
    }
    p.metal.revolve(
        base,
        down,
        &[
            [0.001, 0.019],
            [0.003, 0.019],
            [0.004, 0.017],
            [0.016, 0.017],
        ],
        36,
    );
    p.metal.fluted(base + down * 0.007, down, 0.0185, 0.014, 32);
    p.fittings.revolve(
        base,
        down,
        &[
            [0.019, 0.016],
            [0.024, 0.016],
            [0.027, 0.014],
            [0.032, 0.008],
            [0.038, 0.007],
        ],
        24,
    );
    let path = fair_curve(
        &[
            base + down * 0.035,
            base + down * 0.059,
            Vec3::new(0.354, 0.276, 0.107),
            Vec3::new(0.393, 0.217, 0.089),
            wall(1., 0.072, 0.058, 0.035),
        ],
        6,
    );
    p.loom.conduit(&path, 0.0053, 12);
}

fn buttons(p: &mut Liners, black: &mut MeshBuilder, resin: &mut MeshBuilder) {
    for i in 0..5 {
        let a = EDGE + ACROSS * BUTTON + FWD * row(i);
        black.revolve(
            a,
            UP,
            &[
                [0., 0.0065],
                [0.0008, 0.0063],
                [0.001, 0.0056],
                [0.0002, 0.005],
            ],
            28,
        );
        // Only the forward button is recessed on the two wing negatives.
        let end = if i == 0 { 0.009 } else { 0.0138 };
        resin.revolve(
            a,
            UP,
            &[
                [0., 0.0049],
                [end - 0.001, 0.0049],
                [end - 0.00042, 0.0048],
                [end, 0.00425],
                [end, 0.0039],
                [end - 0.0004, 0.0035],
                [end - 0.0005, 0.0031],
                [end - 0.0005, 0.],
            ],
            32,
        );
    }
    for along in [0.063, -0.042] {
        p.metal
            .screw(EDGE + FWD * along + ACROSS * 0.025, UP, 0.0029, along * 25.);
    }
    for pair in [0, 3] {
        let a = EDGE + ACROSS * BUTTON + FWD * ((row(pair) + row(pair + 1)) * 0.5);
        p.fittings.tube(a, a + UP * 0.0007, 0.0027, 0.0026, 24);
    }
}

fn indicators(p: &mut Liners, black: &mut MeshBuilder) {
    let a = EDGE + ACROSS * STRIP;
    let h = INCH_M * 5. / 16.;
    black.casting(
        a + UP * (h * 0.5),
        ACROSS * (INCH_M * 11. / 32.),
        FWD * 0.067,
        UP * (h * 0.5),
        0.0022,
    );
    for y in [row(1), row(2), row(3), row(4), -0.053] {
        let base = a + FWD * y + UP * h;
        p.fittings.revolve(
            base,
            UP,
            &[
                [0., 0.0046],
                [0.0008, 0.0043],
                [0.0009, 0.0041],
                [0.0001, 0.0037],
            ],
            24,
        );
        p.loom.revolve(
            base,
            UP,
            &[
                [0., 0.0038],
                [0.0003, 0.0033],
                [0.0005, 0.002],
                [0.0005, 0.],
            ],
            24,
        );
    }
    for side in [-1., 1.] {
        let pin = a + FWD * (side * 0.0645) + UP * h;
        p.metal.screw(pin, UP, 0.0016, side * 0.41);
    }
    for (x, y, z) in [(STRIP, row(0), h), (0.009, -0.041, 0.)] {
        let pivot = EDGE + ACROSS * x + FWD * y + UP * z;
        p.loom
            .casting(pivot, ACROSS * 0.0009, FWD * 0.008, UP * 0.00025, 0.0004);
        p.metal.casting(
            pivot + UP * 0.0022,
            ACROSS * 0.00065,
            FWD * 0.0033,
            UP * 0.0023,
            0.0008,
        );
    }
}

fn selector(p: &mut Liners, black: &mut MeshBuilder) {
    let a = EDGE + FWD * LEVER + ACROSS * BUTTON;
    black.casting(a, ACROSS * 0.011, FWD * 0.0028, UP * 0.0009, 0.0011);
    let dir = (UP * 0.79335 + ACROSS * 0.60876).normalize();
    p.metal.casting(
        a + UP * 0.002,
        ACROSS * 0.008,
        FWD * 0.0023,
        UP * 0.002,
        0.001,
    );
    p.metal.tube(a, a + dir * 0.010, 0.0027, 0.0027, 16);
    let r = INCH_M * 3. / 16.;
    p.fittings.fluted(a + dir * 0.007, dir, r, 0.028, 28);
    p.fittings.revolve(
        a,
        dir,
        &[[0.034, r], [0.037, r], [0.0381, 0.0038], [0.0381, 0.]],
        26,
    );
}

/// Use the visible family designation. The serial block on the lower
/// plate cannot be read from the airframe photographs.
pub(crate) fn legends(plates: &mut Vec<P38Placard>) {
    let mut face = |name, text, x: f32, y: f32, w: f32| {
        plates.push(P38Placard {
            name,
            text,
            centre_m: (EDGE + ACROSS * x + FWD * y + UP * 0.00025).to_array(),
            right_m: (ACROSS * w).to_array(),
            up_m: (FWD * 0.00275).to_array(),
        })
    };
    face("RadioOff", "OFF", 0.0063, row(0), 0.0058);
    for (i, (id, legend)) in [
        ("RadioA", "A"),
        ("RadioB", "B"),
        ("RadioC", "C"),
        ("RadioD", "D"),
    ]
    .into_iter()
    .enumerate()
    {
        face(id, legend, 0.007, row(i + 1), 0.0027);
    }
    face("RadioMode", "T  REM", 0.016, LEVER + 0.006, 0.010);
    face("RadioReceive", "R", 0.018, LEVER - 0.0057, 0.0026);
    plates.push(P38Placard {
        name: "RadioData",
        text: "SIGNAL CORPS\nRADIO CONTROL BOX BC-602",
        centre_m: (EDGE - UP * (DEPTH * 0.5 + 0.014) - FWD * 0.005 - ACROSS * 0.0016).to_array(),
        right_m: (-FWD * 0.027).to_array(),
        up_m: (UP * 0.005).to_array(),
    });
}
