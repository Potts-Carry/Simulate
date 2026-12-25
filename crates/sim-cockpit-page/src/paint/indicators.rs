//! Draws one indicator with what its signal tells.

use std::f32::consts::PI;

use sim_aircraft_systems::{Indicator, IndicatorKind, SignalKind};

use super::controls::{Marked, plate};
use super::{BRIGHT, CAUTION, DIM, EDGE, HOLLOW, PLATE, Pen, THIN};
use crate::drawing::{Align, Rect};
use crate::layout::{Cell, LABEL, SMALL};
use crate::lettering::{engraved, number, plain};
use crate::view::CockpitView;

/// What is written where a value would be.
const NO_VALUE: &str = "NO VALUE";
/// Half of the way a needle has from one end of its scale to the other, radians.
const HALF_SCALE: f32 = 0.42 * PI;

/// The value in digits with its unit, or the state it stands for.
fn written(kind: &SignalKind, value: f64, span: f64) -> String {
    match kind {
        SignalKind::Quantity { unit } => {
            let text = format!("{} {}", number(value, span), plain(unit));
            text.trim_end().to_owned()
        }
        SignalKind::State { .. } => engraved(kind.state_of(value).unwrap_or("not a state")),
    }
}

/// How far a scale would have to reach for `value`, to know how fine to write it.
fn span_of(value: f64) -> f64 {
    value.abs()
}

/// Draws `indicator` in its `cell`. Without a value it says so: a needle, digits, a lamp and
/// a flag never look as they do for a value of zero.
pub(crate) fn indicator(
    pen: &mut Pen,
    view: &CockpitView<'_>,
    cell: &Cell,
    indicator: &Indicator,
    pointed: bool,
) {
    let marked = Marked {
        pointed,
        touched: false,
    };
    plate(pen, cell, marked);
    let told = view
        .signal(&indicator.shows)
        .and_then(|(kind, value)| Some((kind, value?)));
    match &indicator.kind {
        IndicatorKind::Gauge { least, most } => gauge(pen, cell, (*least, *most), told),
        IndicatorKind::Digits => {
            pen.boxed(cell.face, Some(HOLLOW), Some((EDGE, THIN)));
            let window = cell.face.inset(0.6);
            match told {
                Some((kind, value)) => {
                    let text = written(kind, value, span_of(value));
                    pen.line_in(window, 2.0, Align::Centre, BRIGHT, &text);
                }
                None => pen.line_in(window, SMALL, Align::Centre, DIM, NO_VALUE),
            }
        }
        IndicatorKind::Lamp { colour, .. } => {
            let lit = told.is_some_and(|(kind, value)| indicator.kind.lit(kind, Some(value)));
            for name in &cell.lamps {
                pen.lamp(name, *colour, lit, LABEL);
                if told.is_none() {
                    without(pen, name.rect);
                }
            }
        }
        IndicatorKind::Flag { .. } => {
            let state = told.map(|(kind, value)| {
                (
                    indicator.kind.lit(kind, Some(value)),
                    written(kind, value, 0.0),
                )
            });
            flag(pen, cell, state);
        }
    }
}

/// A lamp whose signal has no value: struck through.
fn without(pen: &mut Pen, rect: Rect) {
    let ends = [[rect.x, rect.bottom()], [rect.right(), rect.y]];
    pen.path(&ends, DIM, THIN);
}

/// The window of a flag: striped while the flag is in view, empty while it is not, and
/// either way with the state in it.
fn flag(pen: &mut Pen, cell: &Cell, state: Option<(bool, String)>) {
    let face = cell.face;
    let Some((shown, state)) = state else {
        pen.boxed(face, Some(HOLLOW), Some((EDGE, THIN)));
        pen.line_in(face.inset(0.6), SMALL, Align::Centre, DIM, NO_VALUE);
        return;
    };
    if !shown {
        pen.boxed(face, Some(HOLLOW), Some((EDGE, THIN)));
        pen.line_in(face.inset(0.6), SMALL, Align::Centre, DIM, &state);
        return;
    }
    pen.boxed(face, Some(CAUTION), Some((EDGE, THIN)));
    for end in [face.x, face.right() - 2.4] {
        for stripe in [0.0, 1.6] {
            let x = end + stripe;
            pen.area(
                &[
                    [x, face.bottom()],
                    [x + 0.8, face.bottom()],
                    [x + 0.8, face.y],
                    [x, face.y],
                ],
                HOLLOW,
            );
        }
    }
    let inner = Rect::new(face.x + 2.8, face.y, face.w - 5.6, face.h);
    pen.line_in(inner, SMALL, Align::Centre, HOLLOW, &state);
}

fn gauge(pen: &mut Pen, cell: &Cell, (least, most): (f64, f64), told: Option<(&SignalKind, f64)>) {
    let face = cell.face;
    let centre = [face.centre()[0], face.bottom() - 1.4];
    let radius = 9.6;
    let around = |out: f32, turned: f32| {
        [
            centre[0] + out * turned.sin(),
            centre[1] - out * turned.cos(),
        ]
    };
    let turned = |value: f64| {
        let share = ((value - least) / (most - least)).clamp(0.0, 1.0) as f32;
        (2.0 * share - 1.0) * HALF_SCALE
    };
    pen.bow(
        (centre, radius),
        (-PI / 2.0 - HALF_SCALE, 2.0 * HALF_SCALE),
        if told.is_some() { BRIGHT } else { EDGE },
        2.0 * THIN,
    );
    for tick in 0..=4 {
        let at = turned(least + (most - least) * f64::from(tick) / 4.0);
        let line = [around(radius - 1.6, at), around(radius, at)];
        pen.path(
            &line,
            if told.is_some() { BRIGHT } else { EDGE },
            2.0 * THIN,
        );
    }
    for (value, align, x) in [
        (least, Align::Left, face.x),
        (most, Align::Right, face.right()),
    ] {
        let place = [x, face.bottom() - 0.7];
        pen.text(place, SMALL, align, DIM, number(value, most - least));
    }
    let Some(rect) = cell.value else { return };
    match told {
        Some((kind, value)) => {
            let at = turned(value);
            pen.path(&[centre, around(radius - 2.0, at)], CAUTION, 3.0 * THIN);
            pen.disc(centre, 1.1, Some(CAUTION), Some((PLATE, THIN)));
            let text = written(kind, value, most - least);
            pen.line_in(rect, LABEL, Align::Centre, BRIGHT, &text);
        }
        None => pen.line_in(rect, SMALL, Align::Centre, DIM, NO_VALUE),
    }
}
