//! Draws the guard over a control.

use sim_aircraft_systems::{Control, GuardKind, Keeps, Travel};

use super::controls::{around, dial_angle, knob_angle};
use super::{BRIGHT, DIM, GUARD, HOLLOW, PLATE, Pen, THICK, THIN, mixed};
use crate::drawing::{Align, Rect};
use crate::layout::{Cell, Look, SMALL, height_on};

/// What is written on the strip of a guard that is shut, and of one that is open.
fn guard_words(kind: GuardKind) -> (&'static str, &'static str) {
    match kind {
        GuardKind::Cover => ("COVER SHUT", "COVER OPEN"),
        GuardKind::Gate => ("GATE SHUT", "GATE OPEN"),
        GuardKind::Lift => ("LATCH DOWN", "LATCH UP"),
        GuardKind::Pull => ("NOT PULLED", "PULLED OUT"),
        GuardKind::Wire => ("WIRED", "WIRE BROKEN"),
    }
}

/// The strip that opens and shuts the guard, and while it is shut the guard itself: bars
/// across what it keeps altogether, through which the control is still seen, or a bar at
/// the line that it keeps the control from crossing.
pub(super) fn guard(pen: &mut Pen, cell: &Cell, control: &Control, open: bool) {
    let (Some(guard), Some(rect)) = (&control.guard, cell.guard) else {
        return;
    };
    let (shut_words, open_words) = guard_words(guard.kind);
    let strip = rect.inset(0.4);
    let (fill, arrow, words) = if open {
        (HOLLOW, DIM, open_words)
    } else {
        (mixed(GUARD, PLATE, 0.45), BRIGHT, shut_words)
    };
    pen.boxed(strip, Some(fill), Some((GUARD, 2.0 * THIN)));
    // The arrow points the way the guard goes when it is touched.
    let (y, up) = (strip.y + 2.3, if open { 1.0 } else { -1.0 });
    let x = strip.centre()[0];
    pen.area(
        &[
            [x, y + 1.1 * up],
            [x - 1.8, y - 0.9 * up],
            [x + 1.8, y - 0.9 * up],
        ],
        arrow,
    );
    let line = Rect::new(strip.x + 0.4, strip.bottom() - 4.2, strip.w - 0.8, 3.0);
    pen.line_in(line, SMALL, Align::Centre, BRIGHT, words);
    if open {
        return;
    }
    match guard.keeps {
        Keeps::Every => bars(pen, cell.face),
        Keeps::Crossing(line) => stop(pen, cell, control, line),
    }
}

fn bars(pen: &mut Pen, over: Rect) {
    pen.boxed(over, None, Some((GUARD, THICK)));
    for share in [0.33, 0.67] {
        let x = over.x + over.w * share;
        pen.path(&[[x, over.y], [x, over.bottom()]], GUARD, 2.0 * THIN);
    }
}

/// The bar at `line` of the travel, which is a value of a range and lies between the
/// numbers of two detents.
fn stop(pen: &mut Pen, cell: &Cell, control: &Control, line: f64) {
    let face = cell.face;
    let count = cell.names.len();
    let angle = match (&control.travel, cell.look) {
        (Travel::Detents { .. }, Look::Dial) => dial_angle(line as f32, count),
        (Travel::Range { least, most, .. }, Look::Turn) => knob_angle(line, (*least, *most)),
        (Travel::Range { least, most, .. }, _) => {
            across(pen, face, height_on(face, (*least, *most), line));
            return;
        }
        _ => {
            let high = face.h / count.max(1) as f32;
            across(pen, face, face.y + high * (line as f32 + 0.5));
            return;
        }
    };
    let centre = face.centre();
    pen.path(
        &[around(centre, 4.4, angle), around(centre, 6.4, angle)],
        GUARD,
        THICK,
    );
}

fn across(pen: &mut Pen, face: Rect, y: f32) {
    pen.path(&[[face.x + 0.8, y], [face.right() - 0.8, y]], GUARD, THICK);
}
