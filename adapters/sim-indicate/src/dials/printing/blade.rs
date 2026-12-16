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
    Airspeed,
    Climb,
    Quantity,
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
            Self::Airspeed => Some(&[
                [-0.012, 0.063],
                [-0.012, 0.283],
                [-0.042, 0.31],
                [-0.051, 0.337],
                [-0.043, 0.363],
                [-0.023, 0.38],
                [0.023, 0.38],
                [0.043, 0.363],
                [0.051, 0.337],
                [0.042, 0.31],
                [0.012, 0.283],
                [0.012, 0.063],
            ]),
            Self::Climb => Some(&[
                [-0.018, 0.078],
                [-0.014, 0.153],
                [-0.04, 0.246],
                [-0.04, 0.285],
                [-0.025, 0.302],
                [0., 0.31],
                [0.025, 0.302],
                [0.04, 0.285],
                [0.04, 0.246],
                [0.014, 0.153],
                [0.018, 0.078],
            ]),
            Self::Quantity => Some(&[
                [-0.046, 0.07],
                [-0.042, 0.406],
                [-0.079, 0.425],
                [-0.083, 0.485],
                [-0.067, 0.523],
                [-0.04, 0.539],
                [0.04, 0.539],
                [0.067, 0.523],
                [0.083, 0.485],
                [0.079, 0.425],
                [0.042, 0.406],
                [0.046, 0.07],
            ]),
            _ => None,
        }
    }

    pub(super) fn outline(self) -> &'static [[f32; 2]] {
        match self {
            // The 586K-028 has a short pointed end on a parallel strip.
            Self::Airspeed => &[
                [-0.036, -0.065],
                [-0.034, -0.762],
                [-0.022, -0.793],
                [0., -0.834],
                [0.022, -0.793],
                [0.034, -0.762],
                [0.036, -0.065],
            ],
            Self::Quantity => &[
                [-0.047, -0.102],
                [-0.048, -0.675],
                [-0.015, -0.801],
                [0., -0.84],
                [0.015, -0.801],
                [0.048, -0.675],
                [0.047, -0.102],
            ],
            Self::Climb => &[
                [-0.033, -0.079],
                [-0.035, -0.771],
                [-0.033, -0.827],
                [-0.009, -0.909],
                [0.009, -0.909],
                [0.033, -0.827],
                [0.035, -0.771],
                [0.033, -0.079],
            ],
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
