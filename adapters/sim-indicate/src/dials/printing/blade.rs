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
    Hydraulic,
    Suction,
    Lance,
    Strip,
    Subdial,
    #[serde(skip)]
    Hour,
    #[serde(skip)]
    Minute,
    #[serde(skip)]
    Sweep,
    #[serde(skip)]
    Paddle,
}

impl Blade {
    pub(super) fn counterweight(self) -> Option<&'static [[f32; 2]]> {
        match self {
            Self::Hour | Self::Minute => Some(SHORT_TAIL),
            Self::Sweep => Some(SECOND_BALANCE),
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
            Self::Hydraulic | Self::Suction => self.pressure_balance(),
            _ => None,
        }
    }

    fn pressure_balance(self) -> Option<&'static [[f32; 2]]> {
        match self {
            Self::Hydraulic => Some(&[
                [-0.019, 0.091],
                [-0.014, 0.172],
                [-0.027, 0.183],
                [-0.063, 0.207],
                [-0.081, 0.248],
                [-0.076, 0.286],
                [-0.059, 0.315],
                [-0.029, 0.332],
                [0., 0.337],
                [0.029, 0.332],
                [0.059, 0.315],
                [0.076, 0.286],
                [0.081, 0.248],
                [0.063, 0.207],
                [0.027, 0.183],
                [0.014, 0.172],
                [0.019, 0.091],
            ]),
            Self::Suction => Some(&[
                [-0.087, 0.092],
                [-0.084, 0.221],
                [-0.079, 0.265],
                [-0.066, 0.287],
                [-0.041, 0.3],
                [0., 0.305],
                [0.041, 0.3],
                [0.066, 0.287],
                [0.079, 0.265],
                [0.084, 0.221],
                [0.087, 0.092],
            ]),
            _ => None,
        }
    }

    pub(super) fn outline(self) -> &'static [[f32; 2]] {
        match self {
            Self::Airspeed => AIRSPEED,
            Self::Quantity => QUANTITY,
            Self::Hydraulic => HYDRAULIC,
            Self::Suction => SUCTION,
            Self::Climb => CLIMB,
            Self::Hour => HOUR,
            Self::Minute => MINUTE,
            Self::Sweep => SWEEP,
            Self::Paddle => PADDLE,
            Self::TenThousands => TEN_THOUSANDS,
            Self::Thousands => THOUSANDS,
            Self::Hundreds => HUNDREDS,
            Self::Diamond => DIAMOND,
            Self::Temperature => TEMPERATURE,
            Self::Manifold => MANIFOLD,
            Self::Coolant => COOLANT,
            Self::Pressure => PRESSURE,
            Self::Lance => LANCE,
            Self::Strip => STRIP,
            Self::Subdial => SUBDIAL,
        }
    }
}

// The 586K-028 has a short pointed end on a parallel strip.
const AIRSPEED: &[[f32; 2]] = &[
    [-0.036, -0.065],
    [-0.034, -0.792],
    [-0.022, -0.823],
    [0., -0.864],
    [0.022, -0.823],
    [0.034, -0.792],
    [0.036, -0.065],
];

const QUANTITY: &[[f32; 2]] = &[
    [-0.047, -0.102],
    [-0.048, -0.675],
    [-0.015, -0.801],
    [0., -0.84],
    [0.015, -0.801],
    [0.048, -0.675],
    [0.047, -0.102],
];

const HYDRAULIC: &[[f32; 2]] = &[
    [-0.043, -0.093],
    [-0.041, -0.581],
    [-0.032, -0.67],
    [0., -0.732],
    [0.032, -0.67],
    [0.041, -0.581],
    [0.043, -0.093],
];

const SUCTION: &[[f32; 2]] = &[
    [-0.049, -0.125],
    [-0.048, -0.638],
    [-0.024, -0.734],
    [0., -0.817],
    [0.024, -0.734],
    [0.048, -0.638],
    [0.049, -0.125],
];

const CLIMB: &[[f32; 2]] = &[
    [-0.033, -0.079],
    [-0.035, -0.771],
    [-0.033, -0.827],
    [-0.009, -0.909],
    [0.009, -0.909],
    [0.033, -0.827],
    [0.035, -0.771],
    [0.033, -0.079],
];

// C-12 has a luminous index on the inner edge of the
// number ring, a notched spade and a long straight hand.
const HOUR: &[[f32; 2]] = &[
    [-0.019, -0.105],
    [-0.02, -0.158],
    [-0.064, -0.441],
    [-0.066, -0.472],
    [0., -0.608],
    [0.066, -0.472],
    [0.064, -0.441],
    [0.02, -0.158],
    [0.019, -0.105],
];

const MINUTE: &[[f32; 2]] = &[
    [-0.035, -0.102],
    [-0.045, -0.588],
    [-0.045, -0.706],
    [0., -0.878],
    [0.045, -0.706],
    [0.045, -0.588],
    [0.035, -0.102],
];

const SWEEP: &[[f32; 2]] = &[
    [-0.015, -0.096],
    [-0.016, -0.902],
    [-0.011, -0.914],
    [0., -0.918],
    [0.011, -0.914],
    [0.016, -0.902],
    [0.015, -0.096],
];

const PADDLE: &[[f32; 2]] = &[
    [-0.077, -0.198],
    [-0.078, -0.352],
    [-0.074, -0.462],
    [-0.064, -0.536],
    [-0.045, -0.597],
    [0., -0.603],
    [0.045, -0.597],
    [0.064, -0.536],
    [0.074, -0.462],
    [0.078, -0.352],
    [0.077, -0.198],
];

const TEN_THOUSANDS: &[[f32; 2]] = &[[-0.048, -0.568], [0., -0.645], [0.048, -0.568]];

const THOUSANDS: &[[f32; 2]] = &[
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
];

const HUNDREDS: &[[f32; 2]] = &[
    [-0.036, -0.086],
    [-0.035, -0.839],
    [0., -0.934],
    [0.035, -0.839],
    [0.036, -0.086],
];

// The Weston-type luminous diamond sits just inboard of
// the ticks. A fine index continues past the diamond.
const DIAMOND: &[[f32; 2]] = &[
    [-0.019, -0.135],
    [-0.019, -0.641],
    [-0.056, -0.714],
    [-0.008, -0.793],
    [0., -0.893],
    [0.008, -0.793],
    [0.056, -0.714],
    [0.019, -0.641],
    [0.019, -0.135],
];

// The broad enamel ends in a short taper on all three
// B-7 hands. The lower pair work on their own offset arcs.
const TEMPERATURE: &[[f32; 2]] = &[
    [-0.034, -0.083],
    [-0.031, -0.786],
    [-0.022, -0.83],
    [0., -0.885],
    [0.022, -0.83],
    [0.031, -0.786],
    [0.034, -0.083],
];

// The D-9 enamel is straight for most of the shank.
// The unpainted balance runs behind the lower legends.
const MANIFOLD: &[[f32; 2]] = &[
    [-0.034, -0.065],
    [-0.032, -0.787],
    [-0.025, -0.816],
    [0., -0.864],
    [0.025, -0.816],
    [0.032, -0.787],
    [0.034, -0.065],
];

// An eccentric shaft below the chord leaves only the
// thickened outer section in view at either stop.
const COOLANT: &[[f32; 2]] = &[
    [-0.024, -0.069],
    [-0.028, -0.79],
    [-0.037, -0.867],
    [-0.032, -0.979],
    [0., -1.096],
    [0.032, -0.979],
    [0.037, -0.867],
    [0.028, -0.79],
    [0.024, -0.069],
];

const PRESSURE: &[[f32; 2]] = &[
    [-0.036, -0.083],
    [-0.033, -0.434],
    [-0.026, -0.475],
    [0., -0.535],
    [0.026, -0.475],
    [0.033, -0.434],
    [0.036, -0.083],
];

// The three hands of the T56 gauges, off a photograph of a P-3C panel: a wedge, a blunt
// strip, and the short hand of an inner dial.
const LANCE: &[[f32; 2]] = &[
    [-0.031, -0.02],
    [-0.041, -0.42],
    [-0.031, -0.72],
    [0., -0.87],
    [0.031, -0.72],
    [0.041, -0.42],
    [0.031, -0.02],
];

const STRIP: &[[f32; 2]] = &[
    [-0.037, -0.11],
    [-0.037, -0.84],
    [-0.018, -0.875],
    [0.018, -0.875],
    [0.037, -0.84],
    [0.037, -0.11],
];

const SUBDIAL: &[[f32; 2]] = &[
    [-0.024, 0.06],
    [-0.03, -0.14],
    [0., -0.27],
    [0.03, -0.14],
    [0.024, 0.06],
];

const SHORT_TAIL: &[[f32; 2]] = &[
    [-0.016, 0.092],
    [-0.013, 0.137],
    [-0.009, 0.148],
    [0., 0.15],
    [0.009, 0.148],
    [0.013, 0.137],
    [0.016, 0.092],
];
const SECOND_BALANCE: &[[f32; 2]] = &[
    [-0.012, 0.093],
    [-0.013, 0.249],
    [-0.027, 0.284],
    [-0.035, 0.348],
    [-0.026, 0.389],
    [0., 0.426],
    [0.026, 0.389],
    [0.035, 0.348],
    [0.027, 0.284],
    [0.013, 0.249],
    [0.012, 0.093],
];
