//! Heading-card cases with non-standard windows. Keep Indicate's card data,
//! sense of rotation and input laws. The apertures and index lines follow
//! the two larger cases on the rectified board of 43-2285.

use indicate_instrument_analog::{
    AnalogDialSpec, DIRECTIONAL_GYRO, MAGNETIC_COMPASS, Mark, OverlaySpec, Shape, TapeSpec,
    TapeTicks,
};
use serde::Deserialize;

type Dial = AnalogDialSpec<'static>;

// The larger gyro exposes considerably more drum above and below the
// lettering. Extending a stock tape would stretch the printed ticks.
const GYRO_TICKS: &[TapeTicks] = &[
    TapeTicks {
        every: 5.,
        top: 0.58,
        bottom: 0.72,
        width: 0.016,
    },
    TapeTicks {
        every: 10.,
        top: 0.52,
        bottom: 0.72,
        width: 0.024,
    },
];

const GYRO_CARD: &[TapeSpec<'static>] = match DIRECTIONAL_GYRO.tapes {
    [card] => &[TapeSpec {
        aperture: [-0.72, -0.54, 1.44, 1.06],
        numeral_at: 0.345,
        numeral_size: 0.187,
        ticks: GYRO_TICKS,
        ..*card
    }],
    _ => &[],
};

const COMPASS_CARD: &[TapeSpec<'static>] = match MAGNETIC_COMPASS.tapes {
    [card] => &[TapeSpec {
        aperture: [-0.68, -0.37, 1.36, 0.66],
        numeral_at: 0.35,
        numeral_size: 0.178,
        ..*card
    }],
    _ => &[],
};

const GYRO: Dial = Dial {
    tapes: GYRO_CARD,
    legends: &[],
    overlays: match DIRECTIONAL_GYRO.overlays {
        [overlay] => match overlay.shapes {
            [mark] => &[OverlaySpec {
                shapes: &[Mark {
                    shape: Shape::Line {
                        from: [0., -0.54],
                        to: [0., 0.51],
                        width: 0.014,
                    },
                    ..*mark
                }],
                ..*overlay
            }],
            _ => DIRECTIONAL_GYRO.overlays,
        },
        _ => DIRECTIONAL_GYRO.overlays,
    },
    off_flag: match DIRECTIONAL_GYRO.off_flag {
        Some(mut flag) => {
            flag.at = [0.22, 0.34];
            Some(flag)
        }
        None => None,
    },
    ..DIRECTIONAL_GYRO
};

const COMPASS: Dial = Dial {
    tapes: COMPASS_CARD,
    off_flag: match MAGNETIC_COMPASS.off_flag {
        Some(mut flag) => {
            flag.at = [0.28, 0.075];
            Some(flag)
        }
        None => None,
    },
    ..MAGNETIC_COMPASS
};

#[derive(Clone, Copy, Debug, Deserialize)]
pub(super) enum Window {
    DrumGyro,
    BoxCompass,
}

impl Window {
    pub(super) fn dial(self, template: &'static Dial) -> Option<&'static Dial> {
        match self {
            Self::DrumGyro if template.primary == DIRECTIONAL_GYRO.primary => Some(&GYRO),
            Self::BoxCompass if template.primary == MAGNETIC_COMPASS.primary => Some(&COMPASS),
            _ => None,
        }
    }
}
