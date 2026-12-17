//! SCR-522 control head on the starboard wall (T.O. 01-75FB-1 fig. 8).
//! Case, mounting pattern and legends from AN 16-40SCR522-2, figs. 2-6
//! and 2-7. Use the BC-602-B as a dimensional proxy. Neither the red
//! resin colour nor the suffix can be established from Z-4972.
//! <https://www.radiomanual.info/schemi/Surplus_NATO/SCR-522A_SCR-542A_user_AN16-40SCR522-2_1944.pdf#page=17>
//! <https://image.invaluable.com/housePhotos/ripleyauctions/63/808663/H0071-L430287848_original.JPG>

use glam::Vec3;

mod deck;
use super::{BACKING_X, wall};
use crate::cockpit_placards::P38Placard;
use crate::drawing::INCH_M;
use crate::mesh::{MeshBuilder, fair_curve};
use crate::mesh::{P38MeshPrim, P38PartRole, fixed, mat};
use crate::stations::COCKPIT_GREEN;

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

#[derive(Default)]
struct Radio {
    black: MeshBuilder,
    deck: MeshBuilder,
    strip: MeshBuilder,
    resin: MeshBuilder,
    metal: MeshBuilder,
    brass: MeshBuilder,
    grip: MeshBuilder,
    lenses: MeshBuilder,
    lead: MeshBuilder,
    cradle: MeshBuilder,
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut p = Radio::default();
    enclosure(&mut p);
    deck::build(&mut p);
    let lacquer = mat([0.016, 0.016, 0.018], 0.12, 0.58);
    [
        ("Remote", lacquer, p.black),
        ("Deck", lacquer, p.deck),
        ("Shade", lacquer, p.strip),
        ("Keys", mat([0.19, 0.012, 0.021], 0.05, 0.248), p.resin),
        ("Metal", mat([0.475, 0.454, 0.411], 0.77, 0.317), p.metal),
        ("Tabs", mat([0.496, 0.388, 0.227], 0.715, 0.365), p.brass),
        ("Grip", mat([0.017, 0.015, 0.014], 0.02, 0.233), p.grip),
        ("Lenses", mat([0.078, 0.075, 0.069], 0.024, 0.274), p.lenses),
        ("Lead", mat([0.39, 0.356, 0.275], 0.11, 0.474), p.lead),
        ("Brackets", COCKPIT_GREEN, p.cradle),
    ]
    .into_iter()
    .map(|(key, m, b)| {
        fixed(
            &format!("/P38g/CockpitInterior/Radio{key}"),
            P38PartRole::CabinInterior,
            m,
            b,
        )
    })
    .collect()
}

fn enclosure(p: &mut Radio) {
    let half = ACROSS * (WIDTH * 0.5);
    let body = EDGE + half - UP * (DEPTH * 0.5);
    let headroom = 0.0042;
    p.black.casting(
        body - UP * (headroom * 0.5),
        half - ACROSS * 0.001,
        FWD * (LENGTH * 0.5),
        UP * ((DEPTH - headroom) * 0.5),
        0.003,
    );
    for side in [-1., 1.] {
        let rim = body + (half - ACROSS * 0.00085) * side;
        p.black.casting(
            rim - UP * 0.001,
            FWD * (LENGTH * 0.5),
            UP * (DEPTH * 0.5 - 0.001),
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
    data_plates(p, body - half);
    connector(p, body - UP * (DEPTH * 0.5));
}

// Bridge to the riveted liner behind the control head. A full-depth
// slab would pass through the frame and the duct at the bow foot.
fn supports(p: &mut Radio, back: Vec3) {
    for sign in [-1., 1.] {
        let foot = back + FWD * (sign * 1.49 * INCH_M);
        let face = Vec3::new(BACKING_X - 0.0013, foot.y, foot.z);
        p.cradle
            .casting(face, Vec3::Y * 0.012, UP * 0.0305, Vec3::X * 0.0014, 0.0024);
        let offset = face - foot;
        p.cradle
            .slab(foot + offset * 0.5, FWD * 0.0011, UP * 0.025, offset * 0.5);
        p.cradle
            .casting(foot, FWD * 0.007, UP * 0.029, ACROSS * 0.0014, 0.0024);
        for side in [-1., 1.] {
            let a = foot + UP * (side * 0.835 * INCH_M);
            p.metal.tube(a, a + ACROSS * 0.004, 0.0043, 0.0043, 6);
            for b in [-1., 1.] {
                let seat = face + UP * (side * 0.021) + Vec3::Y * (b * 0.006) - Vec3::X * 0.0014;
                p.metal.screw(seat, -Vec3::X, 0.0034, b * side);
            }
        }
    }
}

fn data_plates(p: &mut Radio, centre: Vec3) {
    // The side plates project nearly symmetrically about the case
    // centre in Z-4972 and fig. 8. Neither serial is recoverable.
    for (dz, h) in [(0.016, 0.0133), (-0.0145, 0.01335)] {
        let plate = centre + UP * dz;
        p.metal
            .casting(plate, FWD * 0.03334, UP * h, ACROSS * 0.0009, 0.0026);
        if dz < 0. {
            p.black.casting(
                plate - ACROSS * 0.00095,
                FWD * 0.032,
                UP * (h - 0.0015),
                ACROSS * 0.00068,
                0.0023,
            );
        }
        for sign in [-1., 1.] {
            for v in [-1., 1.] {
                p.metal.screw(
                    plate - ACROSS * (if dz < 0. { 0.00155 } else { 0.00086 })
                        + FWD * (sign * 0.029)
                        + UP * ((h - 0.003) * v),
                    -ACROSS,
                    0.00169,
                    sign * 1.19,
                );
            }
        }
    }
}

pub(super) fn drop_clip() -> Vec3 {
    EDGE + ACROSS * 0.007 - FWD * 0.033 - UP * (DEPTH - 0.001)
}

fn connector(p: &mut Radio, base: Vec3) {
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
            [0.0009, 0.],
            [0.0009, 0.019],
            [0.003, 0.019],
            [0.004, 0.017],
            [0.016, 0.017],
            [0.016, 0.],
        ],
        36,
    );
    p.metal.fluted(base + down * 0.007, down, 0.0185, 0.014, 32);
    p.grip.revolve(
        base,
        down,
        &[
            [0.019, 0.],
            [0.019, 0.016],
            [0.024, 0.016],
            [0.027, 0.014],
            [0.032, 0.008],
            [0.038, 0.007],
            [0.038, 0.],
        ],
        24,
    );
    fairlead(p, base + down * 0.035, down);
}

fn fairlead(p: &mut Radio, start: Vec3, down: Vec3) {
    // The light-coloured arc passes above the aft edge of the tilted
    // receiver in Z-4972. Its far end is hidden beneath the coaming.
    let end = wall(1., 0.072, 0.094, 0.035);
    let path = fair_curve(
        &[
            start,
            start + down * 0.011 - ACROSS * 0.0016 + FWD * 0.002,
            Vec3::new(0.3425, 0.291, 0.120),
            Vec3::new(0.342, 0.288, 0.110),
            Vec3::new(0.345, 0.278, 0.105),
            Vec3::new(0.351, 0.255, 0.103),
            Vec3::new(0.350, 0.232, 0.101),
            Vec3::new(0.345, 0.201, 0.102),
            Vec3::new(0.343, 0.185, 0.105),
            Vec3::new(0.344, 0.155, 0.109),
            Vec3::new(0.348, 0.133, 0.111),
            Vec3::new(0.353, 0.099, 0.113),
            Vec3::new(0.366, 0.075, 0.111),
            Vec3::new(0.385, 0.066, 0.102),
            end,
        ],
        6,
    );
    p.lead.conduit(&path, 0.0065, 16);
    for i in [4, 65, 80] {
        if let (Some(&a), Some(&b)) = (path.get(i), path.get(i + 2)) {
            p.metal.tube(a, b, 0.00742, 0.00742, 20);
        }
    }
    p.grip.tube(
        end - Vec3::X * 0.006,
        end + Vec3::X * 0.032,
        0.009,
        0.01,
        20,
    );
    p.metal.tube(
        end + Vec3::X * 0.029,
        end + Vec3::X * 0.035,
        0.014,
        0.014,
        6,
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
    face("RadioMode", "T  REM", 0.0165, LEVER + 0.0061, 0.010);
    face("RadioReceive", "R", 0.018, LEVER - 0.006, 0.0026);
    plates.push(P38Placard {
        name: "RadioData",
        text: "SIGNAL CORPS\nRADIO CONTROL BOX BC-602",
        centre_m: (EDGE - UP * (DEPTH * 0.5 + 0.0145) - ACROSS * 0.00189).to_array(),
        right_m: (-FWD * 0.027).to_array(),
        up_m: (UP * 0.005).to_array(),
    });
}
