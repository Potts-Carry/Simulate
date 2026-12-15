//! Positions on the two folded planes. T.O. 01-75F-1 fig. 5 gives
//! functions and groupings. Wording and spacing are reconstructed where
//! indistinct in Z-4986, using the related box in the H/J manual as a guide.
//! <https://stephentaylorhistorian.com/wp-content/uploads/2020/04/lockheed-p-38-lightning-pilot-flight-operation.pdf#page=6>

use super::{Face, X, lower, meters, upper};
use crate::cockpit_placards::P38Placard;

fn label(
    face: &Face,
    name: &'static str,
    text: &'static str,
    [x, y, d]: [f32; 3],
    [w, h]: [f32; 2],
) -> P38Placard {
    P38Placard {
        name,
        text,
        centre_m: (face.at(x, y) + face.normal * d).to_array(),
        right_m: (X * w).to_array(),
        up_m: (face.up * h).to_array(),
    }
}

pub(crate) fn legends(plates: &mut Vec<P38Placard>) {
    let plane = upper();
    for (x, name, text, w) in [
        (0.0775, "EngineStarter", "STARTER", 0.017),
        (0.107, "Fluorescent", "FLUOR", 0.0095),
        (0.1365, "PositionLights", "POSITION LIGHTS", 0.018),
        (0.1755, "LandingLights", "LANDING LIGHTS", 0.018),
    ] {
        plates.push(label(&plane, name, text, [x, 0.082, 0.00084], [w, 0.0026]));
    }
    for (x, name, text) in [
        (0.068, "StarterLeft", "LEFT"),
        (0.087, "StarterRight", "RIGHT"),
        (0.107, "InstrumentLight", "INST"),
        (0.127, "PositionWing", "WING"),
        (0.146, "PositionTail", "TAIL"),
        (0.166, "LandingLeft", "LEFT"),
        (0.185, "LandingRight", "RIGHT"),
    ] {
        plates.push(label(
            &plane,
            name,
            text,
            [x, 0.055, 0.00086],
            [0.0085, 0.00275],
        ));
    }
    for (x, name, text) in [
        (0.027, "DilutionLeft", "LEFT"),
        (0.047, "DilutionRight", "RIGHT"),
    ] {
        plates.push(label(
            &plane,
            name,
            text,
            [x, 0.038, 0.00188],
            [0.0087, 0.0031],
        ));
    }
    plates.push(label(
        &plane,
        "OilDilution",
        "OIL DILUTION",
        [0.037, 0.061, 0.00188],
        [0.017, 0.0029],
    ));
    for ((x, r), (name, text)) in meters::METERS
        .into_iter()
        .zip([("DcVolts", "VOLTS"), ("DcAmps", "AMPERES")])
    {
        plates.push(label(
            &plane,
            name,
            text,
            [x, meters::HEIGHT + r * 0.63, 0.0027],
            [r * 0.33, r * 0.074],
        ));
    }
    let vertical = lower();
    for (x, name, text, w) in [
        (0.035, "Cooler", "OIL COOLER FLAPS", 0.028),
        (0.080, "Generator", "GENERATOR", 0.009),
        (0.101, "PitotHeat", "PITOT HEAT", 0.0095),
    ] {
        plates.push(label(
            &vertical,
            name,
            text,
            [x, -0.013, 0.00023],
            [w, 0.0029],
        ));
    }
}
