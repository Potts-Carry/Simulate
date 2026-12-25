//! What a finger on a control asks of it.

use sim_aircraft_systems::{
    Control, ControlId, GuardKind, Keeps, Place, Refused, Standing, Travel,
};
use sim_core::ControlWork;

use crate::drawing::Rect;
use crate::layout::{Act, height_on, value_at};
use crate::lettering::{engraved, number, plain};

/// How far a finger moves to turn a knob, or to roll a wheel, through its whole range,
/// millimetres.
const WHOLE_TURN: f32 = 60.0;
/// How far a finger moves to turn a knob without ends by one step, millimetres.
const ONE_STEP: f32 = 3.0;
/// The part of a range that one touch beside a knob turns it.
const PART: f64 = 1.0 / 20.0;
/// How near to a mark a lever is put to it, millimetres.
const NEAR_MARK: f32 = 2.0;
/// The same for a knob and a wheel, as a part of the range.
const NEAR_TURNED: f64 = 0.015;
/// How far a finger may leave what it pushes before it has slid off, millimetres.
const SLIP: f32 = 1.5;
/// The same for a lever that the finger takes along.
const SLIP_ALONG: f32 = 6.0;

/// A finger on a control.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Hold {
    pub(crate) control: ControlId,
    pub(crate) act: Act,
    /// The zone it went down in, millimetres of the sheet.
    pub(crate) zone: Rect,
    /// The part that moves.
    pub(crate) face: Rect,
    /// Where it went down.
    pub(crate) from: [f32; 2],
    /// Where the control stood then, along its travel.
    pub(crate) start: f64,
    /// For a finger on a guard: another finger has worked the control behind it.
    pub(crate) used: bool,
}

/// What a finger asks for when it goes down.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Asked {
    /// These, one after the other; nothing yet for a control that is taken along.
    Works(Vec<ControlWork>),
    /// More than the travel has.
    End,
}

/// The way from the detent `from` to the detent `to`, one after the other.
fn way(from: u8, to: u8) -> Vec<ControlWork> {
    if from < to {
        (from..to)
            .map(|place| ControlWork::ToDetent(place.saturating_add(1)))
            .collect()
    } else {
        (to..from).rev().map(ControlWork::ToDetent).collect()
    }
}

/// `value`, or the mark of the range that `near` says it is close to.
fn caught(control: &Control, value: f64, near: impl Fn(f64) -> bool) -> f64 {
    match &control.travel {
        Travel::Range { marks, .. } => marks
            .iter()
            .map(|mark| mark.at)
            .find(|at| near(*at))
            .unwrap_or(value),
        Travel::Fixed | Travel::Detents { .. } | Travel::Endless => value,
    }
}

/// The value one touch beside a knob turns it to; the mark on the way there, if there is
/// one. `None` at the end of the range.
fn a_part_on(control: &Control, now: f64, up: bool) -> Option<f64> {
    let Travel::Range {
        least, most, marks, ..
    } = &control.travel
    else {
        return None;
    };
    let part = (most - least) * PART;
    let to = if up { now + part } else { now - part }.clamp(*least, *most);
    let marks = marks.iter().map(|mark| mark.at);
    let to = if up {
        marks.filter(|at| now < *at && *at < to).fold(to, f64::min)
    } else {
        marks.filter(|at| to < *at && *at < now).fold(to, f64::max)
    };
    (to != now).then_some(to)
}

fn step(control: &Control, standing: Standing, up: bool) -> Asked {
    let to = match (&control.travel, standing.at) {
        (Travel::Detents { places, .. }, Place::Detent(now)) => {
            let to = if up {
                now.checked_add(1)
            } else {
                now.checked_sub(1)
            };
            to.filter(|to| usize::from(*to) < places.len())
                .map(ControlWork::ToDetent)
        }
        (Travel::Endless, _) => Some(ControlWork::Turn(if up { 1 } else { -1 })),
        (_, Place::At(now)) => a_part_on(control, now, up).map(ControlWork::To),
        _ => None,
    };
    to.map_or(Asked::End, |work| Asked::Works(vec![work]))
}

/// The place a push on a button puts it to: the one it is held at, or else the next.
fn pushed(control: &Control, now: u8) -> u8 {
    let Travel::Detents { places, .. } = &control.travel else {
        return now;
    };
    let held = places.iter().position(|place| place.springs_back);
    let next = usize::from(now).wrapping_add(1);
    let to = held.unwrap_or(if next < places.len() { next } else { 0 });
    u8::try_from(to).unwrap_or(now)
}

/// What a finger that goes down at `at`, in a zone where it does `act` to the part `face`,
/// asks of `control`, which stands as `standing` says.
pub(crate) fn put_down(
    control: &Control,
    standing: Standing,
    (act, face): (Act, Rect),
    at: [f32; 2],
) -> Asked {
    let now = match standing.at {
        Place::Detent(now) => now,
        Place::At(_) | Place::Turned(_) | Place::Fixed => 0,
    };
    match act {
        Act::Go(place) => Asked::Works(way(now, place)),
        Act::Step { up } => step(control, standing, up),
        Act::Press => Asked::Works(vec![ControlWork::ToDetent(pushed(control, now))]),
        Act::Flip => Asked::Works(vec![ControlWork::ToDetent(u8::from(now == 0))]),
        Act::Guard => Asked::Works(vec![ControlWork::Guard {
            open: !standing.guard_open,
        }]),
        // The cockpit itself says that nothing moves.
        Act::Nothing => Asked::Works(vec![ControlWork::ToDetent(0)]),
        Act::Follow | Act::Slide => Asked::Works(along(control, standing, (act, face), at)),
        Act::Roll | Act::Turn => Asked::Works(Vec::new()),
    }
}

/// What takes a lever to the finger at `at`.
fn along(
    control: &Control,
    standing: Standing,
    (act, face): (Act, Rect),
    [_, y]: [f32; 2],
) -> Vec<ControlWork> {
    match (&control.travel, standing.at) {
        (Travel::Detents { places, .. }, Place::Detent(now)) if act == Act::Follow => {
            let each = face.h / places.len().max(1) as f32;
            let place = ((y - face.y) / each).floor().max(0.0) as usize;
            let place = place.min(places.len().saturating_sub(1));
            way(now, u8::try_from(place).unwrap_or(now))
        }
        (Travel::Range { least, most, .. }, Place::At(now)) => {
            let ends = (*least, *most);
            let value = caught(control, value_at(face, ends, y), |mark| {
                (height_on(face, ends, mark) - y).abs() <= NEAR_MARK
            });
            if value == now {
                Vec::new()
            } else {
                vec![ControlWork::To(value)]
            }
        }
        _ => Vec::new(),
    }
}

impl Hold {
    /// What the finger asks for that has moved to `at`.
    pub(crate) fn moved(
        &self,
        control: &Control,
        standing: Standing,
        at: [f32; 2],
    ) -> Vec<ControlWork> {
        let ([x, y], [from_x, from_y]) = (at, self.from);
        let far = match self.act {
            Act::Follow | Act::Slide => {
                return along(control, standing, (self.act, self.face), at);
            }
            Act::Roll => from_y - y,
            Act::Turn => (x - from_x) + (from_y - y),
            _ => return Vec::new(),
        };
        if let (Travel::Endless, Place::Turned(now)) = (&control.travel, standing.at) {
            let to = self.start + f64::from((far / ONE_STEP).round());
            let steps = (to - f64::from(now)) as i32;
            return if steps == 0 {
                Vec::new()
            } else {
                vec![ControlWork::Turn(steps)]
            };
        }
        let (Travel::Range { least, most, .. }, Place::At(now)) = (&control.travel, standing.at)
        else {
            return Vec::new();
        };
        let whole = most - least;
        let turned = self.start + f64::from(far / WHOLE_TURN) * whole;
        let value = caught(control, turned.clamp(*least, *most), |mark| {
            (mark - turned).abs() <= NEAR_TURNED * whole
        });
        if value == now {
            Vec::new()
        } else {
            vec![ControlWork::To(value)]
        }
    }

    /// Whether the finger at `at` has slid off what it was put on. A knob that is turned and
    /// a lever that slides through a range are not let go of by that.
    pub(crate) fn has_slid_off(&self, at: [f32; 2]) -> bool {
        let slip = match self.act {
            Act::Slide | Act::Roll | Act::Turn => return false,
            Act::Follow => SLIP_ALONG,
            _ => SLIP,
        };
        !self.zone.inset(-slip).contains(at)
    }
}

/// The nearest a control with a range comes to a shut guard that keeps it from crossing a
/// line: a lever that is pulled against its latch stands there.
pub(crate) fn against_the_guard(control: &Control, standing: Standing) -> Option<f64> {
    let Keeps::Crossing(line) = control.guard?.keeps else {
        return None;
    };
    match (&control.travel, standing.at) {
        (Travel::Range { least, most, .. }, Place::At(now)) => {
            let stop = if now < line {
                line - (most - least) * 1e-6
            } else {
                line
            };
            (*least <= stop && stop <= *most).then_some(stop)
        }
        _ => None,
    }
}

/// Whether anything of the control goes back by itself when a hand leaves it: a place or
/// its guard. Such a control is let go of whether or not it is seen at that place: the
/// aircraft may still be on the way there with what was asked before.
pub(crate) fn has_a_spring(control: &Control) -> bool {
    let guard = control.guard.is_some_and(|guard| guard.kind.springs_shut());
    let places = match &control.travel {
        Travel::Detents { places, .. } => places.iter().any(|place| place.springs_back),
        Travel::Fixed | Travel::Range { .. } | Travel::Endless => false,
    };
    guard || places
}

/// Why `control` was not moved, for the person who tried.
pub(crate) fn refusal(control: &Control, refused: Refused) -> String {
    let why = match (refused, control.guard) {
        (Refused::GuardShut, Some(guard)) => match guard.kind {
            GuardKind::Cover => "its cover is shut. Open it first.".to_owned(),
            GuardKind::Gate => "a gate is in the way. Open it first.".to_owned(),
            GuardKind::Lift => "its latch is down. Lift it first.".to_owned(),
            GuardKind::Pull => "it has to be pulled out first.".to_owned(),
            GuardKind::Wire => "it is wired. Break the wire first.".to_owned(),
        },
        (refused, _) => refused.to_string(),
    };
    engraved(&format!("{} not moved - {why}", control.label))
}

/// Where `control` stands now, for the person who moved it.
pub(crate) fn report(control: &Control, standing: Standing) -> String {
    let place = match (&control.travel, standing.at) {
        (Travel::Detents { places, .. }, Place::Detent(now)) => places
            .get(usize::from(now))
            .map(|place| engraved(&place.name))
            .unwrap_or_default(),
        (
            Travel::Range {
                least, most, unit, ..
            },
            Place::At(value),
        ) => format!("{} {}", number(value, most - least), plain(unit)),
        _ => String::new(),
    };
    let label = engraved(&control.label);
    format!("{label} - {place}")
        .trim_end_matches([' ', '-'])
        .to_owned()
}

#[cfg(test)]
mod tests;
