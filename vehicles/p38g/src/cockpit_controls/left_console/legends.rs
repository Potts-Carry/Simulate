//! The right wing and T.O. 01-75FB-1 Fig. 6 locate the legends and
//! switch plates. The abbreviated words on the tracks use the callouts
//! where the stamping is unresolved.

use super::{AFT, AFT_R, ALONG, FORE, FORE_R, SELECTORS, TAB_PLATE, VERTICAL, Vec3, X, Y, Z};
use crate::cockpit_placards::P38Placard;

const INK: f32 = 0.00015;

struct Track {
    name: &'static str,
    word: &'static str,
    base: Vec3,
    radius: f32,
    offset: f32,
}

const TRACKS: [Track; 4] = [
    Track {
        name: "ThrottleTrack",
        word: "THROTTLE",
        base: AFT,
        radius: AFT_R,
        offset: 0.0195,
    },
    Track {
        name: "GovernorTrack",
        word: "PROPELLER",
        base: AFT,
        radius: AFT_R,
        offset: 0.0700,
    },
    Track {
        name: "CoolantTrack",
        word: "COOLANT",
        base: FORE,
        radius: FORE_R,
        offset: 0.0195,
    },
    Track {
        name: "MixtureTrack",
        word: "MIXTURE",
        base: FORE,
        radius: FORE_R,
        offset: 0.0700,
    },
];

pub(crate) fn radius(name: &str) -> Option<f32> {
    TRACKS
        .iter()
        .find(|q| q.name == name)
        .map(|q| q.radius + INK)
}

fn print(
    name: &'static str,
    text: &'static str,
    centre: Vec3,
    right: Vec3,
    up: Vec3,
) -> P38Placard {
    P38Placard {
        name,
        text,
        centre_m: centre.to_array(),
        right_m: right.to_array(),
        up_m: up.to_array(),
    }
}

pub(crate) fn plates(plates: &mut Vec<P38Placard>) {
    for Track {
        name,
        word,
        base,
        radius,
        offset,
    } in TRACKS
    {
        let n = Vec3::new(0., -0.165, 1.).normalize();
        let centre = base - X * offset + n * (radius + INK);
        plates.push(print(name, word, centre, n.cross(X) * 0.019, -X * 0.0036));
    }
    let p = SELECTORS + Z * 0.0032;
    plates.push(print(
        "PropellerSelector",
        "PROPELLER",
        p - X * 0.026,
        Y * 0.035,
        -X * 0.0046,
    ));
    for (y, auto, manual) in [
        (-0.015, "LeftAuto", "LeftManual"),
        (0.039, "RightAuto", "RightManual"),
    ] {
        let o = p + Y * y;
        plates.push(print(auto, "AUTO", o - X * 0.009, Y * 0.011, -X * 0.0042));
        plates.push(print(
            manual,
            "MANUAL",
            o + X * 0.022,
            Y * 0.016,
            -X * 0.0042,
        ));
    }
    plates.push(print(
        "ElevatorTab",
        "ELEV\nTAB",
        TAB_PLATE + X * 0.0018,
        ALONG * 0.0185,
        VERTICAL * 0.012,
    ));
}
