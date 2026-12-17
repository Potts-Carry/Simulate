//! Two small dials above the flight group. The A-11 and the Kollsman
//! 549N-06 constrain the hand shapes where the fitted instruments on
//! 43-2285 are obscured. Measurements are in visible face radii.

use indicate_instrument_analog::{
    AnalogDialSpec, ArcLegend, CLOCK, Legend, Mark, Paint, PointerShape, PointerSpec, PointerStyle,
    SYNCHROSCOPE, ScaleRing, Shape, TickSet,
};
use indicate_instrument_scene::{ArcSense, Rgba8};

type Dial = AnalogDialSpec<'static>;
type Hand = PointerSpec<'static>;
type Ink = Mark<'static>;

const GLOW: Rgba8 = Rgba8::rgb(170, 255, 150);
const IVORY: Paint = Paint::luminous(Rgba8::rgb(244, 225, 185), GLOW);
const AMBER: Paint = Paint::luminous(Rgba8::rgb(239, 197, 124), GLOW);
const WHITE: Paint = Paint::plain(Rgba8::rgb(219, 216, 209));

const fn dot(x: f32, y: f32) -> Ink {
    Mark {
        shape: Shape::Disc {
            center: [x, y],
            radius: 0.038,
        },
        paint: IVORY,
    }
}

const fn baton(x: f32, y: f32) -> Ink {
    Mark {
        shape: Shape::Line {
            from: [x * 0.754, y * 0.754],
            to: [x * 0.902, y * 0.902],
            width: 0.052,
        },
        paint: IVORY,
    }
}

const fn hand(hand: Hand, length: f32, width: f32, height: f32) -> Hand {
    Hand {
        style: PointerStyle {
            length,
            width,
            hub_radius: 0.063,
            paint: IVORY,
            ..hand.style
        },
        stack_height_mm: height,
        ..hand
    }
}

// Preserve the source gearing and the minute divisions under the
// eight luminous dots. Only the quarter hours have a long stroke.
pub(super) const EIGHT_DAY: Dial = Dial {
    rings: match CLOCK.rings {
        [ring] => &[ScaleRing {
            radius: 0.896,
            ticks: &[TickSet {
                from: 0.,
                to: 59.,
                every: 1.,
                inner: 0.931,
                outer: 1.,
                width: 0.013,
            }],
            numeral_radius: 0.663,
            numeral_size: 0.233,
            paint: IVORY,
            ..*ring
        }],
        _ => &[],
    },
    legends: &[Legend {
        text: "8 DAYS",
        at: [0., -0.343],
        size: 0.077,
        paint: WHITE,
    }],
    marks: &[
        dot(0.434, 0.752),
        dot(-0.434, 0.752),
        dot(0.434, -0.752),
        dot(-0.434, -0.752),
        dot(0.752, 0.434),
        dot(-0.752, 0.434),
        dot(0.752, -0.434),
        dot(-0.752, -0.434),
        baton(1., 0.),
        baton(0., 1.),
        baton(-1., 0.),
        baton(0., -1.),
    ],
    pointers: match CLOCK.pointers {
        [h, m, s] => &[
            hand(*h, 0.608, 0.13, 0.92),
            hand(*m, 0.878, 0.092, 1.69),
            hand(*s, 0.918, 0.032, 2.46),
        ],
        _ => &[],
    },
    ..CLOCK
};

const fn arc(name: &'static str, angle_deg: f32) -> ArcLegend<'static> {
    ArcLegend {
        text: name,
        radius: 0.724,
        angle_deg,
        sense: ArcSense::Clockwise,
        size: 0.168,
        paint: AMBER,
    }
}

const fn line(from_deg: f32, to_deg: f32) -> Ink {
    Mark {
        shape: Shape::Arc {
            center: [0.; 2],
            radius: 0.659,
            from_deg,
            to_deg,
            width: 0.03,
        },
        paint: AMBER,
    }
}

const fn arrow(x: f32) -> [[f32; 2]; 3] {
    [
        [x * 0.579, -0.169],
        [x * 0.667, -0.001],
        [x * 0.706, -0.184],
    ]
}

pub(super) const PAIRED: Dial = Dial {
    legends: &[
        Legend {
            text: "SYNCHROSCOPE",
            at: [0., -0.166],
            size: 0.094,
            paint: IVORY,
        },
        Legend {
            text: "LH ENGINE",
            at: [0., 0.18],
            size: 0.089,
            paint: IVORY,
        },
    ],
    arc_legends: &[arc("SLOW", -37.), arc("FAST", 37.)],
    marks: &[
        line(-77., -15.),
        line(15., 77.),
        Mark {
            shape: Shape::Polygon(&arrow(-1.)),
            paint: AMBER,
        },
        Mark {
            shape: Shape::Polygon(&arrow(1.)),
            paint: AMBER,
        },
    ],
    off_flag: match SYNCHROSCOPE.off_flag {
        Some(f) => Some(indicate_instrument_analog::OffFlag {
            at: [0., 0.71],
            ..f
        }),
        None => None,
    },
    pointers: match SYNCHROSCOPE.pointers {
        [p] => &[PointerSpec {
            style: PointerStyle {
                shape: PointerShape::Baton,
                length: 0.603,
                width: 0.152,
                tail: 0.603,
                hub_radius: 0.057,
                paint: AMBER,
            },
            ..*p
        }],
        _ => &[],
    },
    ..SYNCHROSCOPE
};
