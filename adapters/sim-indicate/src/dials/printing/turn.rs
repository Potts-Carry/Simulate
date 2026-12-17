//! Army turn and bank dial. The curved tube and tip shape follow TM
//! 1-413 Fig. 71 and the surviving panel. The angular calibration and
//! physical channel order belong to the instrument library.

use indicate_instrument_analog::{
    AnalogDialSpec, Legend, Mark, OverlaySpec, Paint, PointerShape, PointerSpec, PointerStyle,
    Shape, TURN_AND_BANK,
};
use indicate_instrument_scene::Rgba8;

const PIVOT: f32 = 0.326;
const CENTRE: [f32; 2] = [0., -1.773];
const BUFF: Paint = Paint::luminous(Rgba8::rgb(247, 210, 146), Rgba8::rgb(170, 255, 150));
const IVORY: Paint = Paint::plain(Rgba8::rgb(223, 207, 172));

const fn legend(text: &'static str, x: f32, y: f32, size: f32, paint: Paint) -> Legend<'static> {
    Legend {
        text,
        at: [x, y],
        size,
        paint,
    }
}

const fn arrow(sign: f32) -> [[f32; 2]; 3] {
    [
        [sign * 0.202, -0.656],
        [sign * 0.337, -0.79],
        [sign * 0.35, -0.651],
    ]
}

const fn wire(x: f32) -> Mark<'static> {
    Mark {
        shape: Shape::Line {
            from: [x, 0.036],
            to: [x, 0.39],
            width: 0.018,
        },
        paint: Paint::plain(Rgba8::rgb(62, 43, 24)),
    }
}

// Only the painted blade stands above the dial. The pivot and motion
// behind the face still give the full 1.22-radius throw at the tip.
pub(in crate::dials) const BLADE: &[[f32; 2]] = &[
    [-0.113, -1.22],
    [0.113, -1.22],
    [0.113, -1.133],
    [0.068, -1.093],
    [0.068, -0.597],
    [0.028, -0.537],
    [-0.028, -0.537],
    [-0.068, -0.597],
    [-0.068, -1.093],
    [-0.113, -1.133],
];

pub(in crate::dials) const TURN: AnalogDialSpec<'static> = AnalogDialSpec {
    pointers: match TURN_AND_BANK.pointers {
        [ball, blade] => &[
            PointerSpec {
                pivot: CENTRE,
                style: PointerStyle {
                    width: 0.284,
                    ..ball.style
                },
                stack_height_mm: 0.82,
                ..*ball
            },
            PointerSpec {
                pivot: [0., PIVOT],
                style: PointerStyle {
                    shape: PointerShape::Baton,
                    width: 0.136,
                    paint: BUFF,
                    ..blade.style
                },
                stack_height_mm: 1.12,
                ..*blade
            },
        ],
        _ => &[],
    },
    legends: &[
        legend("L", -0.624, -0.404, 0.158, BUFF),
        legend("R", 0.624, -0.404, 0.158, BUFF),
        legend("TURN", 0., -0.548, 0.086, IVORY),
        legend("BANK", 0., -0.181, 0.059, IVORY),
    ],
    marks: &[
        Mark {
            shape: Shape::Polygon(&arrow(-1.)),
            paint: BUFF,
        },
        Mark {
            shape: Shape::Polygon(&arrow(1.)),
            paint: BUFF,
        },
        Mark {
            shape: Shape::Rect([-0.016, -0.988, 0.032, 0.069]),
            paint: BUFF,
        },
        Mark {
            shape: Shape::Arc {
                center: CENTRE,
                radius: 2.,
                from_deg: 156.,
                to_deg: 204.,
                width: 0.411,
            },
            paint: Paint::plain(Rgba8::rgb(248, 230, 185)),
        },
    ],
    overlays: &[OverlaySpec {
        shapes: &[wire(-0.174), wire(0.174)],
        stack_height_mm: 3.425,
    }],
    ..TURN_AND_BANK
};
