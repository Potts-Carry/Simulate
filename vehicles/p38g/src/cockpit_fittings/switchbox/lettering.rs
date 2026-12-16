//! Positions on the folded apron. T.O. 01-75F-1 fig. 5 gives
//! functions and groupings. Wording and spacing are reconstructed where
//! indistinct in Z-4986, using the related box in the H/J manual as a guide.
//! <https://stephentaylorhistorian.com/wp-content/uploads/2020/04/lockheed-p-38-lightning-pilot-flight-operation.pdf#page=6>

use super::{Face, X, lower};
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
