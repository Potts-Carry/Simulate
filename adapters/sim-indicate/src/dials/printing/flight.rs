//! Flight indicator of the C-5 pattern. TM 1-413 fig. 80 gives the
//! stepped index and bar. The surviving board supplies the numeral ring,
//! index proportions and fixed miniature. All dimensions are face radii.

use indicate_instrument_analog::{
    AnalogDialSpec, CardSpec, GYRO_HORIZON, Mark, OverlaySpec, Paint, PointerSpec, PointerStyle,
    ScaleRing, Shape, TickSet,
};
use indicate_instrument_scene::Rgba8;

type Dial = AnalogDialSpec<'static>;
type Ink = Mark<'static>;
const GLOW: Rgba8 = Rgba8::rgb(170, 255, 150);
const STRAW: Paint = Paint::luminous(Rgba8::rgb(243, 198, 118), GLOW);
const LINE: Paint = Paint::luminous(Rgba8::rgb(245, 224, 187), GLOW);
const METAL: Paint = Paint::plain(Rgba8::rgb(38, 37, 34));
const SHADE: Paint = Paint::plain(Rgba8::rgb(22, 21, 20));

const fn shape(shape: Shape<'static>, paint: Paint) -> Ink {
    Mark { shape, paint }
}

const fn poly(points: &'static [[f32; 2]], paint: Paint) -> Ink {
    shape(Shape::Polygon(points), paint)
}

const fn rect(x: f32, y: f32, w: f32, h: f32, paint: Paint) -> Ink {
    shape(Shape::Rect([x, y, w, h]), paint)
}

const fn disc(x: f32, y: f32, radius: f32, paint: Paint) -> Ink {
    shape(
        Shape::Disc {
            center: [x, y],
            radius,
        },
        paint,
    )
}

const fn bank_ticks(from: f32, to: f32) -> TickSet {
    TickSet {
        from,
        to,
        every: 10.,
        inner: 0.821,
        outer: 0.923,
        width: 0.0195,
    }
}

const BANK: &[ScaleRing<'static>] = match GYRO_HORIZON.rings {
    [ring] => &[ScaleRing {
        radius: 1.,
        ticks: &[
            bank_ticks(-80., -70.),
            bank_ticks(-50., -40.),
            bank_ticks(-20., -10.),
            bank_ticks(10., 20.),
            bank_ticks(40., 50.),
            bank_ticks(70., 80.),
        ],
        numeral_radius: 0.883,
        numeral_size: 0.158,
        paint: STRAW,
        ..*ring
    }],
    _ => &[],
};

const BAR: &[Ink] = &[
    rect(-0.763, -0.023, 1.526, 0.046, LINE),
    poly(
        &[
            [-0.797, -0.023],
            [-0.763, -0.062],
            [0.763, -0.062],
            [0.797, -0.023],
        ],
        SHADE,
    ),
    poly(
        &[
            [-0.797, 0.023],
            [-0.763, 0.062],
            [0.763, 0.062],
            [0.797, 0.023],
        ],
        METAL,
    ),
    rect(-0.797, -0.023, 0.034, 0.046, SHADE),
    rect(0.763, -0.023, 0.034, 0.046, SHADE),
];

// The lower bridge holds the miniature above the moving strip. Its
// visible silhouette is bowed at the base and necked at the centre.
const BRIDGE: &[Ink] = &[
    poly(
        &[
            [-0.637, 0.715],
            [-0.462, 0.577],
            [-0.262, 0.473],
            [-0.124, 0.436],
            [0.124, 0.436],
            [0.262, 0.473],
            [0.462, 0.577],
            [0.637, 0.715],
            [0.542, 0.812],
            [0.341, 0.92],
            [0.174, 0.968],
            [0., 0.98],
            [-0.174, 0.968],
            [-0.341, 0.92],
            [-0.542, 0.812],
        ],
        METAL,
    ),
    poly(
        &[
            [-0.124, 0.436],
            [-0.088, 0.382],
            [-0.066, 0.049],
            [-0.122, 0.024],
            [-0.121, -0.038],
            [-0.048, -0.052],
            [0., -0.101],
            [0.048, -0.052],
            [0.121, -0.038],
            [0.122, 0.024],
            [0.066, 0.049],
            [0.088, 0.382],
            [0.124, 0.436],
        ],
        METAL,
    ),
];

const AIRCRAFT: &[Ink] = &[
    poly(
        &[
            [-0.456, 0.009],
            [-0.432, -0.019],
            [-0.135, -0.046],
            [-0.107, -0.014],
            [-0.132, 0.021],
            [-0.392, 0.032],
        ],
        STRAW,
    ),
    poly(
        &[
            [0.456, 0.009],
            [0.432, -0.019],
            [0.135, -0.046],
            [0.107, -0.014],
            [0.132, 0.021],
            [0.392, 0.032],
        ],
        STRAW,
    ),
    disc(0., 0., 0.0415, STRAW),
    rect(-0.064, 0.166, 0.128, 0.012, STRAW),
];

pub(super) const HORIZON: Dial = Dial {
    rings: BANK,
    marks: &[
        rect(-0.979, -0.026, 0.176, 0.052, STRAW),
        rect(0.803, -0.026, 0.176, 0.052, STRAW),
        poly(
            &[
                [-0.038, -0.986],
                [0.038, -0.986],
                [0.046, -0.904],
                [0., -0.841],
                [-0.046, -0.904],
            ],
            STRAW,
        ),
    ],
    pointers: match GYRO_HORIZON.pointers {
        [index] => &[PointerSpec {
            style: PointerStyle {
                length: 0.816,
                width: 0.112,
                paint: LINE,
                ..index.style
            },
            stack_height_mm: 1.35,
            ..*index
        }],
        _ => &[],
    },
    cards: match GYRO_HORIZON.cards {
        [bar] => &[CardSpec {
            shapes: BAR,
            stack_height_mm: 0.665,
            ..*bar
        }],
        _ => &[],
    },
    overlays: &[
        OverlaySpec {
            shapes: BRIDGE,
            stack_height_mm: 2.21,
        },
        OverlaySpec {
            shapes: AIRCRAFT,
            stack_height_mm: 2.64,
        },
    ],
    ..GYRO_HORIZON
};
