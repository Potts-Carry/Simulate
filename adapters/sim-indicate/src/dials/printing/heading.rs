//! Heading-card cases measured on 43-2285. TM 1-413, figures 75 and 78
//! place an inclinometer under the azimuth card of the Type A turn
//! indicator. The square B-16 pattern above it has no ball.

use indicate_instrument_analog::{
    AnalogDialSpec, DIRECTIONAL_GYRO, MAGNETIC_COMPASS, Mark, Numeral, OverlaySpec, Paint,
    PointerSpec, PointerStyle, Shape, TURN_AND_BANK, TapeSense, TapeSpec, TapeTicks,
};
use indicate_instrument_scene::Rgba8;
use serde::Deserialize;

type Dial = AnalogDialSpec<'static>;

const fn tick(every: f32, top: f32, bottom: f32, width: f32) -> TapeTicks {
    TapeTicks {
        every,
        top,
        bottom,
        width,
    }
}

const COMPASS_CARD: &[TapeSpec<'static>] = match MAGNETIC_COMPASS.tapes {
    [card] => &[TapeSpec {
        aperture: [-0.743, -0.544, 1.486, 1.088],
        paint: Paint {
            day: Rgba8::rgb(245, 177, 96),
            ..card.paint
        },
        drum: Rgba8::rgb(34, 25, 20),
        numeral_at: 0.384,
        numeral_size: 0.21,
        pitch: 0.0171,
        ticks: &[tick(5., 0.557, 0.66, 0.016), tick(10., 0.511, 0.66, 0.022)],
        ..*card
    }],
    _ => &[],
};

// The gyro scale reads 2, 1, 0, 35, 34 across the index. Neither
// cardinal letters nor an east-right presentation fit that drum.
const fn tens(n: usize, text: &'static str) -> Numeral<'static> {
    Numeral {
        value: n as f32 * 10.,
        text,
    }
}
const GYRO_CARD: &[TapeSpec<'static>] = match DIRECTIONAL_GYRO.tapes {
    [card] => &[TapeSpec {
        aperture: [-0.68, -0.37, 1.36, 0.66],
        pitch: 0.0192,
        paint: Paint {
            day: Rgba8::rgb(244, 211, 155),
            ..card.paint
        },
        numeral_at: 0.349,
        numeral_size: 0.108,
        numerals: &[
            tens(0, "0"),
            tens(1, "1"),
            tens(2, "2"),
            tens(3, "3"),
            tens(4, "4"),
            tens(5, "5"),
            tens(6, "6"),
            tens(7, "7"),
            tens(8, "8"),
            tens(9, "9"),
            tens(10, "10"),
            tens(11, "11"),
            tens(12, "12"),
            tens(13, "13"),
            tens(14, "14"),
            tens(15, "15"),
            tens(16, "16"),
            tens(17, "17"),
            tens(18, "18"),
            tens(19, "19"),
            tens(20, "20"),
            tens(21, "21"),
            tens(22, "22"),
            tens(23, "23"),
            tens(24, "24"),
            tens(25, "25"),
            tens(26, "26"),
            tens(27, "27"),
            tens(28, "28"),
            tens(29, "29"),
            tens(30, "30"),
            tens(31, "31"),
            tens(32, "32"),
            tens(33, "33"),
            tens(34, "34"),
            tens(35, "35"),
        ],
        ticks: &[
            tick(1., 0.74, 0.845, 0.008),
            tick(5., 0.69, 0.845, 0.013),
            tick(10., 0.61, 0.845, 0.017),
        ],
        sense: TapeSense::LeftIncreasing,
        ..*card
    }],
    _ => &[],
};

const COMPASS: Dial = Dial {
    tapes: COMPASS_CARD,
    overlays: match MAGNETIC_COMPASS.overlays {
        [overlay] => match overlay.shapes {
            [mark] => &[OverlaySpec {
                shapes: &[Mark {
                    shape: Shape::Line {
                        from: [0., -0.52],
                        to: [0., 0.50],
                        width: 0.014,
                    },
                    ..*mark
                }],
                ..*overlay
            }],
            _ => MAGNETIC_COMPASS.overlays,
        },
        _ => MAGNETIC_COMPASS.overlays,
    },
    off_flag: match MAGNETIC_COMPASS.off_flag {
        Some(mut flag) => {
            flag.at = [0.22, 0.34];
            Some(flag)
        }
        None => None,
    },
    ..MAGNETIC_COMPASS
};

const CENTRE: [f32; 2] = [0., -0.947];
const RADIUS: f32 = 1.5;
const GYRO: Dial = Dial {
    tapes: GYRO_CARD,
    legends: &[],
    secondary: TURN_AND_BANK.secondary,
    // Reuse the specific-force law in the second instrument. The smaller
    // tube changes travel on the glass, not the inclination of the ball.
    pointers: match TURN_AND_BANK.pointers {
        [ball, _] => &[PointerSpec {
            pivot: CENTRE,
            style: PointerStyle {
                length: RADIUS,
                width: 0.265,
                ..ball.style
            },
            stack_height_mm: 1.08,
            ..*ball
        }],
        _ => &[],
    },
    marks: &[Mark {
        shape: Shape::Arc {
            center: CENTRE,
            radius: RADIUS,
            from_deg: 151.,
            to_deg: 209.,
            width: 0.458,
        },
        paint: Paint::plain(Rgba8::rgb(231, 215, 173)),
    }],
    overlays: match DIRECTIONAL_GYRO.overlays {
        [overlay] => match overlay.shapes {
            [mark] => &[OverlaySpec {
                shapes: &[Mark {
                    shape: Shape::Line {
                        from: [0., -0.345],
                        to: [0., 0.247],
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
            flag.at = [0.28, 0.075];
            Some(flag)
        }
        None => None,
    },
    ..DIRECTIONAL_GYRO
};

#[derive(Clone, Copy, Debug, Deserialize)]
pub(super) enum Window {
    DrumGyro,
    BoxCompass,
    FlightIndicator,
    TurnIndicator,
    EightDay,
    TwinSynchroscope,
}

impl Window {
    pub(super) fn dial(self, template: &'static Dial) -> Option<&'static Dial> {
        match self {
            Self::EightDay if template.primary == super::twin::EIGHT_DAY.primary => {
                Some(&super::twin::EIGHT_DAY)
            }
            Self::TwinSynchroscope if template.primary == super::twin::PAIRED.primary => {
                Some(&super::twin::PAIRED)
            }
            Self::DrumGyro if template.primary == DIRECTIONAL_GYRO.primary => Some(&GYRO),
            Self::BoxCompass if template.primary == MAGNETIC_COMPASS.primary => Some(&COMPASS),
            Self::TurnIndicator if template.primary == TURN_AND_BANK.primary => {
                Some(&super::turn::TURN)
            }
            Self::FlightIndicator if template.primary == super::flight::HORIZON.primary => {
                Some(&super::flight::HORIZON)
            }
            _ => None,
        }
    }
}
