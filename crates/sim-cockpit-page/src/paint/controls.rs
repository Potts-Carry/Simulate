//! Draws one control as it stands.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use sim_aircraft_systems::{Control, Place, Standing, Travel};

use super::guards::guard;
use super::{BRIGHT, CAUTION, DIM, EDGE, HOLLOW, METAL, PART, PLATE, POINTED, Pen, THICK, THIN};
use crate::drawing::{Align, Rect};
use crate::layout::{Act, Cell, LABEL, LABEL_PITCH, Look, SMALL, SMALL_PITCH, height_on};
use crate::lettering::{engraved, number, plain};
use crate::view::CockpitView;

/// Half of the way a dial or a knob turns from one end to the other, radians.
const HALF_TURN: f32 = 0.75 * PI;
/// How many steps a knob without ends is drawn to turn once round in.
const STEPS_ROUND: i32 = 24;

/// What the page marks a control with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Marked {
    /// The present item of the checklist is about it.
    pub(crate) pointed: bool,
    /// A finger is on it.
    pub(crate) touched: bool,
}

/// The number of the detent a control stands at.
fn detent(standing: Standing) -> Option<usize> {
    match standing.at {
        Place::Detent(place) => Some(usize::from(place)),
        Place::At(_) | Place::Turned(_) | Place::Fixed => None,
    }
}

/// Draws the plate every cell stands on, with its label.
pub(super) fn plate(pen: &mut Pen, cell: &Cell, marked: Marked) {
    let edge = if marked.pointed {
        (POINTED, THICK)
    } else if marked.touched {
        (METAL, 2.0 * THIN)
    } else {
        (EDGE, THIN)
    };
    pen.boxed(cell.rect, Some(PLATE), Some(edge));
    pen.block(
        cell.label.rect,
        &cell.label.lines,
        (LABEL, LABEL_PITCH),
        Align::Centre,
        BRIGHT,
    );
    if marked.pointed {
        let Rect { x, y, .. } = cell.rect;
        pen.area(&[[x, y], [x + 3.2, y], [x, y + 3.2]], POINTED);
    }
}

/// Draws `control` in its `cell`, as it stands in `view`.
pub(crate) fn control(
    pen: &mut Pen,
    view: &CockpitView<'_>,
    cell: &Cell,
    (control, standing): (&Control, Standing),
    marked: Marked,
) {
    plate(pen, cell, marked);
    let now = detent(standing);
    match cell.look {
        Look::Switch => switch(pen, cell, control, now),
        Look::Lever | Look::Handle => notched(pen, cell, control, now),
        Look::Dial => dial(pen, cell, control, now),
        Look::Turn => knob(pen, cell, control, standing),
        Look::Slide | Look::Wheel => slide(pen, cell, control, standing),
        Look::Press => cap(pen, cell, control, now),
        Look::Breaker => breaker(pen, cell, control, now),
        _ => blank(pen, cell),
    }
    for (lamp, name) in control.lamps.iter().zip(&cell.lamps) {
        let lit = view
            .signal(&lamp.shows)
            .is_some_and(|(kind, value)| lamp.lit(kind, value));
        pen.lamp(name, lamp.colour, lit, SMALL);
    }
    guard(pen, cell, control, standing.guard_open);
}

/// The names of the places, the one the control stands at bright and the others dim. A
/// place that springs back has a spring drawn under its name.
fn names(pen: &mut Pen, cell: &Cell, control: &Control, now: Option<usize>, align: Align) {
    for (at, name) in cell.names.iter().enumerate() {
        let here = now == Some(at);
        let colour = if here { BRIGHT } else { DIM };
        pen.block(name.rect, &name.lines, (SMALL, SMALL_PITCH), align, colour);
        let springs = matches!(&control.travel, Travel::Detents { places, .. }
            if places.get(at).is_some_and(|place| place.springs_back));
        let block = name.lines.len() as f32 * SMALL_PITCH;
        let [middle, height] = name.rect.centre();
        let under = height + block / 2.0 + 0.5;
        let left = match align {
            Align::Left => name.rect.x,
            Align::Centre | Align::Right => middle - 2.0,
        };
        if springs && cell.look != Look::Dial {
            let teeth: Vec<[f32; 2]> = [0.0, 0.9, 0.0, 0.9, 0.0, 0.9]
                .iter()
                .zip([0.0, 0.8, 1.6, 2.4, 3.2, 4.0])
                .map(|(up, along)| [left + along, under + 0.9 - up])
                .collect();
            pen.path(&teeth, colour, THIN);
        }
        if here && cell.look == Look::Dial {
            let line = name.rect.bottom() + 0.1;
            pen.path(
                &[[name.rect.x, line], [name.rect.right(), line]],
                BRIGHT,
                THIN,
            );
        }
    }
}

/// The middle of the place `at` of `count` above one another in `face`.
fn middle_of(face: Rect, at: usize, count: usize) -> [f32; 2] {
    let high = face.h / count.max(1) as f32;
    [face.centre()[0], face.y + high * (at as f32 + 0.5)]
}

fn switch(pen: &mut Pen, cell: &Cell, control: &Control, now: Option<usize>) {
    let (face, count) = (cell.face, cell.names.len());
    let [x, y] = face.centre();
    pen.boxed(face.inset(1.2), Some(HOLLOW), Some((EDGE, THIN)));
    for zone in cell.zones.iter().skip(1) {
        if let Act::Go(place) = zone.act
            && place > 0
        {
            let line = zone.rect.y;
            pen.path(
                &[[zone.rect.x, line], [zone.rect.right(), line]],
                EDGE,
                THIN,
            );
        }
    }
    pen.disc([x, y], 2.4, Some(PART), Some((EDGE, THIN)));
    if let Some(now) = now {
        let tip = middle_of(face, now, count);
        if (tip[1] - y).abs() > 0.5 {
            pen.path(&[[x, y], tip], METAL, 1.8);
        }
        pen.disc(tip, 1.9, Some(METAL), Some((HOLLOW, THIN)));
    }
    names(pen, cell, control, now, Align::Left);
}

fn notched(pen: &mut Pen, cell: &Cell, control: &Control, now: Option<usize>) {
    let (face, count) = (cell.face, cell.names.len());
    let x = face.centre()[0];
    let slot = Rect::new(x - 0.9, face.y + 1.5, 1.8, face.h - 3.0);
    pen.boxed(slot, Some(HOLLOW), Some((EDGE, THIN)));
    for at in 0..count {
        let [_, y] = middle_of(face, at, count);
        pen.path(&[[x + 0.9, y], [face.right(), y]], EDGE, THIN);
    }
    if let Some(now) = now {
        let [_, y] = middle_of(face, now, count);
        if cell.look == Look::Handle {
            // The bar of a handle that comes out on a shaft.
            pen.boxed(
                Rect::new(x - 0.7, slot.y, 1.4, y - slot.y),
                Some(METAL),
                None,
            );
            pen.boxed(
                Rect::new(x - 4.2, y - 1.3, 8.4, 2.6),
                Some(METAL),
                Some((HOLLOW, THIN)),
            );
        } else {
            grip(pen, [x, y]);
        }
    }
    names(pen, cell, control, now, Align::Left);
}

/// The grip of a lever.
fn grip(pen: &mut Pen, [x, y]: [f32; 2]) {
    let rect = Rect::new(x - 3.8, y - 1.9, 7.6, 3.8);
    pen.boxed(rect, Some(PART), Some((METAL, 2.0 * THIN)));
    pen.path(
        &[[rect.x + 0.6, y], [rect.right() - 0.6, y]],
        BRIGHT,
        2.0 * THIN,
    );
}

/// How far from the top a dial of `count` places is turned at the place `at`; between two
/// places it is between their angles.
pub(super) fn dial_angle(at: f32, count: usize) -> f32 {
    let steps = count.saturating_sub(1).max(1) as f32;
    // Few places are near one another, as on a real selector.
    let step = (2.0 * HALF_TURN / steps).min(FRAC_PI_2 / 2.0);
    step * (at - (count as f32 - 1.0) / 2.0)
}

/// How far from the top a knob is turned at the value `at` of its range.
pub(super) fn knob_angle(at: f64, (least, most): (f64, f64)) -> f32 {
    (2.0 * ((at - least) / (most - least)) as f32 - 1.0) * HALF_TURN
}

/// The point `radius` from `centre` in the direction `angle`, clockwise from the top.
pub(super) fn around([x, y]: [f32; 2], radius: f32, angle: f32) -> [f32; 2] {
    [x + radius * angle.sin(), y - radius * angle.cos()]
}

/// The two ends beside a dial or a knob, with the signs of what a touch does there.
fn ends(pen: &mut Pen, cell: &Cell, signs: bool) {
    let y = cell.face.centre()[1];
    for (at, way) in [(cell.face.x - 4.4, -1.0), (cell.face.right() + 4.4, 1.0)] {
        if signs {
            pen.path(&[[at - 1.5, y], [at + 1.5, y]], DIM, 2.0 * THIN);
            if way > 0.0 {
                pen.path(&[[at, y - 1.5], [at, y + 1.5]], DIM, 2.0 * THIN);
            }
        } else {
            let tip = at + way * 1.3;
            let back = at - way * 0.9;
            pen.area(&[[tip, y], [back, y - 1.9], [back, y + 1.9]], DIM);
        }
    }
}

fn dial(pen: &mut Pen, cell: &Cell, control: &Control, now: Option<usize>) {
    let centre = cell.face.centre();
    let count = cell.names.len();
    let angle = |at: usize| dial_angle(at as f32, count);
    ends(pen, cell, false);
    for at in 0..count {
        let colour = if now == Some(at) { BRIGHT } else { DIM };
        let marks = [
            around(centre, 4.7, angle(at)),
            around(centre, 5.8, angle(at)),
        ];
        pen.path(&marks, colour, 2.0 * THIN);
    }
    pen.disc(centre, 4.2, Some(PART), Some((EDGE, THIN)));
    if let Some(now) = now {
        let turned = angle(now);
        let bar = [
            around(centre, 3.9, turned),
            around(centre, 3.9, turned + PI),
        ];
        pen.path(&bar, HOLLOW, 2.4);
        pen.path(&[centre, around(centre, 3.6, turned)], BRIGHT, 3.0 * THIN);
    }
    names(pen, cell, control, now, Align::Centre);
}

/// The value a control with a range stands at, its ends and its unit.
fn ranged(control: &Control, standing: Standing) -> Option<(f64, (f64, f64), &str)> {
    match (&control.travel, standing.at) {
        (
            Travel::Range {
                least, most, unit, ..
            },
            Place::At(value),
        ) => Some((value, (*least, *most), unit)),
        _ => None,
    }
}

/// The number of the mark a control with a range stands at.
fn mark(control: &Control, value: f64) -> Option<usize> {
    match &control.travel {
        Travel::Range { marks, .. } => marks
            .iter()
            .position(|mark| (value - mark.at).abs() <= mark.catch),
        Travel::Detents { .. } | Travel::Endless | Travel::Fixed => None,
    }
}

fn value_text(pen: &mut Pen, cell: &Cell, (value, (least, most), unit): (f64, (f64, f64), &str)) {
    if let Some(rect) = cell.value {
        let text = format!("{} {}", number(value, most - least), plain(unit));
        pen.line_in(rect, SMALL, Align::Centre, BRIGHT, text.trim_end());
    }
}

/// A knob without ends: a whole ring around it, and a pointer that goes round and round.
fn endless(pen: &mut Pen, cell: &Cell, steps: i32) {
    let centre = cell.face.centre();
    ends(pen, cell, true);
    pen.bow((centre, 5.2), (-FRAC_PI_2, TAU), EDGE, 2.0 * THIN);
    let turned = steps.rem_euclid(STEPS_ROUND) as f32 / STEPS_ROUND as f32 * TAU;
    head(pen, centre, turned);
}

/// The head of a knob that is turned to `turned`, with its pointer.
fn head(pen: &mut Pen, centre: [f32; 2], turned: f32) {
    pen.disc(centre, 4.2, Some(PART), Some((EDGE, THIN)));
    let pointer = [around(centre, 1.4, turned), around(centre, 3.8, turned)];
    pen.path(&pointer, BRIGHT, 4.0 * THIN);
}

fn knob(pen: &mut Pen, cell: &Cell, control: &Control, standing: Standing) {
    if let Place::Turned(steps) = standing.at {
        endless(pen, cell, steps);
        return;
    }
    let Some(read) = ranged(control, standing) else {
        return;
    };
    let (value, ends_at, _) = read;
    let centre = cell.face.centre();
    let angle = |at: f64| knob_angle(at, ends_at);
    ends(pen, cell, true);
    pen.bow(
        (centre, 5.2),
        (-FRAC_PI_2 - HALF_TURN, 2.0 * HALF_TURN),
        EDGE,
        2.0 * THIN,
    );
    let gone = angle(value) + HALF_TURN;
    if gone > 0.01 {
        let from = -FRAC_PI_2 - HALF_TURN;
        pen.bow((centre, 5.2), (from, gone.min(TAU)), BRIGHT, 2.0 * THIN);
    }
    if let Travel::Range { marks, .. } = &control.travel {
        for mark in marks {
            let turned = angle(mark.at);
            let ends = [around(centre, 5.0, turned), around(centre, 6.0, turned)];
            pen.path(&ends, METAL, 2.0 * THIN);
        }
    }
    head(pen, centre, angle(value));
    value_text(pen, cell, read);
    names(pen, cell, control, mark(control, value), Align::Centre);
}

fn slide(pen: &mut Pen, cell: &Cell, control: &Control, standing: Standing) {
    let Some(read) = ranged(control, standing) else {
        return;
    };
    let (value, ends, _) = read;
    let (face, x) = (cell.face, cell.face.centre()[0]);
    let wheel = cell.look == Look::Wheel;
    let slot = if wheel {
        Rect::new(x - 3.4, face.y + 1.0, 6.8, face.h - 2.0)
    } else {
        Rect::new(x - 0.9, face.y + 1.5, 1.8, face.h - 3.0)
    };
    pen.boxed(slot, Some(HOLLOW), Some((EDGE, THIN)));
    if let Travel::Range { marks, .. } = &control.travel {
        for (mark, name) in marks.iter().zip(&cell.names) {
            let y = height_on(face, ends, mark.at);
            let [_, beside] = name.rect.centre();
            let line = [
                [slot.right(), y],
                [face.right() + 0.4, y],
                [name.rect.x - 0.6, beside],
            ];
            pen.path(&line, EDGE, THIN);
        }
    }
    let y = height_on(face, ends, value);
    if wheel {
        rolled(pen, slot, y);
        let tip = slot.right() + 0.3;
        pen.area(
            &[[tip, y], [tip + 2.2, y - 1.3], [tip + 2.2, y + 1.3]],
            BRIGHT,
        );
    } else {
        grip(pen, [x, y]);
    }
    value_text(pen, cell, read);
    names(pen, cell, control, mark(control, value), Align::Left);
}

/// The ribs of a wheel that is seen from its edge: they move with it, and lie closer
/// together where it curves away.
fn rolled(pen: &mut Pen, slot: Rect, y: f32) {
    const RIBS: usize = 14;
    let half = slot.h / 2.0 - 0.6;
    let middle = slot.centre()[1];
    let turned = (y - middle) / half;
    for rib in 0..RIBS {
        let around = (rib as f32 / RIBS as f32 + turned / PI).rem_euclid(1.0);
        let at = middle - half * (around * PI).cos();
        let ends = [[slot.x + 0.5, at], [slot.right() - 0.5, at]];
        pen.path(&ends, PART, 3.0 * THIN);
    }
}

fn cap(pen: &mut Pen, cell: &Cell, control: &Control, now: Option<usize>) {
    let rest = match &control.travel {
        Travel::Detents { rest, .. } => usize::from(*rest),
        Travel::Fixed | Travel::Range { .. } | Travel::Endless => 0,
    };
    let pushed = now.is_some_and(|now| now != rest);
    pen.boxed(cell.face, Some(HOLLOW), Some((EDGE, THIN)));
    let top = cell.face.inset(if pushed { 0.7 } else { 0.3 });
    let (fill, edge) = if pushed {
        (HOLLOW, (METAL, 2.0 * THIN))
    } else {
        (PART, (METAL, THIN))
    };
    pen.boxed(top, Some(fill), Some(edge));
    if control.lamps.is_empty() {
        let hollow = if pushed { PART } else { HOLLOW };
        pen.disc(top.centre(), 2.0, Some(hollow), Some((EDGE, THIN)));
    }
    if let (Some(rect), Some(now), Travel::Detents { places, .. }) =
        (cell.value, now, &control.travel)
        && let Some(place) = places.get(now)
    {
        pen.line_in(rect, SMALL, Align::Centre, BRIGHT, &engraved(&place.name));
    }
}

/// Whether the breaker stands pushed in: by the name of its place, and where that says
/// neither in nor out, at its rest.
pub(crate) fn is_in(control: &Control, now: usize) -> bool {
    let Travel::Detents { places, rest } = &control.travel else {
        return true;
    };
    let named = |at: usize, name: &str| {
        places
            .get(at)
            .is_some_and(|place| place.name.trim().eq_ignore_ascii_case(name))
    };
    if named(now, "in") {
        true
    } else if named(now, "out") {
        false
    } else {
        now == usize::from(*rest)
    }
}

/// A breaker that is in is a dark head flush with the panel; one that is out stands on its
/// white collar and says so.
fn breaker(pen: &mut Pen, cell: &Cell, control: &Control, now: Option<usize>) {
    let centre = cell.face.centre();
    pen.disc(centre, 4.4, Some(HOLLOW), Some((EDGE, THIN)));
    if now.is_none_or(|now| is_in(control, now)) {
        pen.disc(centre, 3.1, Some(PART), Some((DIM, THIN)));
        return;
    }
    pen.disc(centre, 4.0, Some(BRIGHT), None);
    pen.disc(centre, 3.1, Some(HOLLOW), Some((CAUTION, 2.0 * THIN)));
    pen.text(centre, SMALL, Align::Centre, CAUTION, "OUT");
}

fn blank(pen: &mut Pen, cell: &Cell) {
    pen.boxed(cell.face, Some(HOLLOW), Some((EDGE, THIN)));
    let inner = cell.face.inset(1.3);
    for x in [inner.x, inner.right()] {
        for y in [inner.y, inner.bottom()] {
            pen.disc([x, y], 0.5, Some(EDGE), None);
        }
    }
}
