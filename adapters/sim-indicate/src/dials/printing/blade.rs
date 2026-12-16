//! Silhouettes for relief that cannot be expressed by the generic
//! pointer shapes. All coordinates are in face radii, Y down.

use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub(in crate::dials) enum Blade {
    Diamond,
    TenThousands,
    Thousands,
    Hundreds,
    Temperature,
    Pressure,
    Manifold,
    Coolant,
}

impl Blade {
    pub(super) fn counterweight(self) -> Option<&'static [[f32; 2]]> {
        match self {
            Self::Manifold => Some(&[
                [-0.014, 0.065],
                [-0.01, 0.358],
                [-0.04, 0.381],
                [-0.042, 0.403],
                [-0.032, 0.424],
                [-0.017, 0.434],
                [0.017, 0.434],
                [0.032, 0.424],
                [0.042, 0.403],
                [0.04, 0.381],
                [0.01, 0.358],
                [0.014, 0.065],
            ]),
            _ => None,
        }
    }

    pub(super) fn outline(self) -> &'static [[f32; 2]] {
        match self {
            // C-12 has a luminous index on the inner edge of the
            // number ring, a notched spade and a long straight hand.
            Self::TenThousands => &[[-0.048, -0.568], [0., -0.645], [0.048, -0.568]],
            Self::Thousands => &[
                [-0.035, -0.086],
                [-0.051, -0.35],
                [-0.073, -0.35],
                [0., -0.547],
                [0.073, -0.35],
                [0.051, -0.35],
                [0.035, -0.086],
                [0.011, -0.086],
                [0., -0.137],
                [-0.011, -0.086],
            ],
            Self::Hundreds => &[
                [-0.036, -0.086],
                [-0.035, -0.839],
                [0., -0.934],
                [0.035, -0.839],
                [0.036, -0.086],
            ],
            // The Weston-type luminous diamond sits just inboard of
            // the ticks. A fine index continues past the diamond.
            Self::Diamond => &[
                [-0.019, -0.135],
                [-0.019, -0.641],
                [-0.056, -0.714],
                [-0.008, -0.793],
                [0., -0.893],
                [0.008, -0.793],
                [0.056, -0.714],
                [0.019, -0.641],
                [0.019, -0.135],
            ],
            // The broad enamel ends in a short taper on all three
            // B-7 hands. The lower pair work on their own offset arcs.
            Self::Temperature => &[
                [-0.034, -0.083],
                [-0.031, -0.786],
                [-0.022, -0.83],
                [0., -0.885],
                [0.022, -0.83],
                [0.031, -0.786],
                [0.034, -0.083],
            ],
            // The D-9 enamel is straight for most of the shank.
            // The unpainted balance runs behind the lower legends.
            Self::Manifold => &[
                [-0.034, -0.065],
                [-0.032, -0.787],
                [-0.025, -0.816],
                [0., -0.864],
                [0.025, -0.816],
                [0.032, -0.787],
                [0.034, -0.065],
            ],
            // An eccentric shaft below the chord leaves only the
            // thickened outer section in view at either stop.
            Self::Coolant => &[
                [-0.024, -0.069],
                [-0.028, -0.79],
                [-0.037, -0.867],
                [-0.032, -0.979],
                [0., -1.096],
                [0.032, -0.979],
                [0.037, -0.867],
                [0.028, -0.79],
                [0.024, -0.069],
            ],
            Self::Pressure => &[
                [-0.036, -0.083],
                [-0.033, -0.434],
                [-0.026, -0.475],
                [0., -0.535],
                [0.026, -0.475],
                [0.033, -0.434],
                [0.036, -0.083],
            ],
        }
    }
}
