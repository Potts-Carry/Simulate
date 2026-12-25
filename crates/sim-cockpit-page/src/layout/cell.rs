//! One control or indicator of a sheet: its label and what is under it.

use sim_aircraft_systems::{Control, ControlKind, Indicator, IndicatorKind, Travel};

use super::body::Body;
use crate::drawing::Rect;
use crate::lettering::{engraved, letters_in, width, wrap};
use crate::view::Thing;

/// The shortest side of what a finger works, millimetres: a little more than a finger
/// needs, so that rounding never takes it below.
pub(crate) const TARGET: f32 = 9.5;
/// The height of the capitals of a label, and of a line of it, millimetres.
pub(crate) const LABEL: f32 = 1.6;
pub(crate) const LABEL_PITCH: f32 = 2.4;
/// The height of the capitals of everything smaller, and of a line of it, millimetres.
pub(crate) const SMALL: f32 = 1.4;
pub(crate) const SMALL_PITCH: f32 = 2.1;
/// What is left between the edge of a cell and what is in it.
pub(super) const PAD: f32 = 1.0;
/// The most lines of a label.
const LABEL_LINES: usize = 3;
/// The letters a line is made longer for, before a label is broken in its words.
const WIDEST: usize = 14;

/// What a control or an indicator looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    /// A bat between places that lie above one another.
    Switch,
    /// A lever in a slot with a notch for each place.
    Lever,
    /// A handle that comes out from place to place.
    Handle,
    /// A dial that is turned from place to place.
    Dial,
    /// A knob that is turned through a range, or without an end.
    Turn,
    /// A lever or a handle that slides through a range.
    Slide,
    /// A wheel that is rolled through a range.
    Wheel,
    /// A button, with its lamps in it.
    Press,
    /// A circuit breaker.
    Breaker,
    /// A plate on which nothing moves.
    Blank,
    /// A needle over a scale.
    Gauge,
    /// Digits in a window.
    Digits,
    /// A lamp.
    Lamp,
    /// A window in which a flag comes into view.
    Flag,
}

/// What a finger does in a zone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Act {
    /// Puts the control to the place of this number.
    Go(u8),
    /// Takes the control along from place to place, the first at the top.
    Follow,
    /// Takes the control along its range, the least value at the bottom.
    Slide,
    /// Rolls the control through its range by moving up and down.
    Roll,
    /// Turns the control through its range, or on without an end, by moving right or up,
    /// left or down.
    Turn,
    /// Turns the control one place, one step, or a small part of its range, up or down.
    Step {
        /// To the next place, and not to the one before.
        up: bool,
    },
    /// Pushes the button.
    Press,
    /// Pushes the breaker in, or pulls it out.
    Flip,
    /// Opens the guard, or shuts it.
    Guard,
    /// Nothing moves here, and the page says so.
    Nothing,
}

/// A rectangle in which a finger does something.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Zone {
    pub(crate) rect: Rect,
    pub(crate) act: Act,
}

/// The name of a place, or the caption of a lamp, in lines.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Name {
    pub(crate) lines: Vec<String>,
    pub(crate) rect: Rect,
}

/// One thing of a panel, laid out.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Cell {
    pub(crate) thing: Thing,
    pub(crate) look: Look,
    /// The whole cell.
    pub(crate) rect: Rect,
    /// What is written over it.
    pub(crate) label: Name,
    /// How far down the label goes; the rest of the row begins there.
    pub(crate) label_height: f32,
    pub(crate) guard: Option<Rect>,
    /// The lamps of a control, in their order.
    pub(crate) lamps: Vec<Name>,
    /// What moves.
    pub(crate) face: Rect,
    /// The names of the places, in their order.
    pub(crate) names: Vec<Name>,
    /// Where the value of a range, or the name of a button's place, is written.
    pub(crate) value: Option<Rect>,
    pub(crate) zones: Vec<Zone>,
}

/// How `control` looks: by its kind, and by whether it moves at all, in detents, through a
/// range or without an end.
pub(crate) fn look_of(control: &Control) -> Look {
    use ControlKind::{Breaker, Button, Handle, Knob, Lever, Opening, Rotary, Toggle, Wheel};
    match (&control.travel, control.kind) {
        (Travel::Fixed, _) => Look::Blank,
        (Travel::Detents { .. }, Rotary | Knob | Wheel) => Look::Dial,
        (Travel::Detents { .. }, Button) => Look::Press,
        (Travel::Detents { .. }, Lever) => Look::Lever,
        (Travel::Detents { .. }, Handle) => Look::Handle,
        (Travel::Detents { places, .. }, Breaker) if places.len() == 2 => Look::Breaker,
        (Travel::Detents { .. }, Toggle | Opening | Breaker) => Look::Switch,
        (Travel::Range { .. }, Knob | Rotary | Button) => Look::Turn,
        (Travel::Endless, _) => Look::Turn,
        (Travel::Range { .. }, Wheel) => Look::Wheel,
        (Travel::Range { .. }, Toggle | Lever | Handle | Breaker | Opening) => Look::Slide,
    }
}

/// How many letters a line has to hold for `text`, already as it is written, to come out in
/// `rows` lines with no word broken; not more than a label is given.
pub(super) fn letters_for(text: &str, rows: usize) -> usize {
    let word = text
        .split_ascii_whitespace()
        .map(|word| word.chars().count())
        .max()
        .unwrap_or(1);
    let from = word.clamp(1, WIDEST);
    (from..=WIDEST)
        .find(|most| wrap(text, *most, usize::MAX).len() <= rows)
        .unwrap_or(WIDEST)
}

/// The width `text` takes in `rows` lines of capitals `size` high.
pub(super) fn width_for(text: &str, rows: usize, size: f32) -> f32 {
    width("M", size) * letters_for(text, rows) as f32
}

/// `text` in lines of capitals `size` high, not wider than `wide`.
pub(super) fn lines(text: &str, wide: f32, size: f32, most: usize) -> Vec<String> {
    wrap(text, letters_in(wide, size), most)
}

fn label_need(label: &str) -> f32 {
    width_for(&engraved(label), LABEL_LINES, LABEL) + 2.0 * PAD
}

/// The least width of the cell of `control`, millimetres.
pub(super) fn control_need(control: &Control) -> f32 {
    let body = super::body::need(control, look_of(control)) + 2.0 * PAD;
    body.max(label_need(&control.label))
}

fn indicator_look(indicator: &Indicator) -> Look {
    match indicator.kind {
        IndicatorKind::Gauge { .. } => Look::Gauge,
        IndicatorKind::Digits => Look::Digits,
        IndicatorKind::Lamp { .. } => Look::Lamp,
        IndicatorKind::Flag { .. } => Look::Flag,
    }
}

/// The least width of the cell of `indicator`, millimetres.
pub(super) fn indicator_need(indicator: &Indicator) -> f32 {
    let (body, label) = match indicator_look(indicator) {
        Look::Gauge => (24.0, label_need(&indicator.label)),
        Look::Lamp => (
            16.0,
            width_for(&engraved(&indicator.label), 2, LABEL) + 4.0 * PAD,
        ),
        _ => (17.0, label_need(&indicator.label)),
    };
    (body + 2.0 * PAD).max(label)
}

impl Cell {
    /// An empty cell `width` wide with its label.
    fn labelled(thing: Thing, look: Look, label: &str, width: f32) -> Self {
        let inner = width - 2.0 * PAD;
        let lines = lines(&engraved(label), inner, LABEL, LABEL_LINES);
        let high = lines.len() as f32 * LABEL_PITCH;
        let label_height = PAD + high + if lines.is_empty() { 0.0 } else { 0.5 };
        Self {
            thing,
            look,
            rect: Rect::new(0.0, 0.0, width, label_height + PAD),
            label: Name {
                lines,
                rect: Rect::new(PAD, PAD, inner, high),
            },
            label_height,
            guard: None,
            lamps: Vec::new(),
            face: Rect::default(),
            names: Vec::new(),
            value: None,
            zones: Vec::new(),
        }
    }

    /// The cell of `control`, `width` wide, with its corner at the origin.
    pub(super) fn of_control(thing: Thing, control: &Control, width: f32) -> Self {
        let look = look_of(control);
        let mut cell = Self::labelled(thing, look, &control.label, width);
        let inner = width - 2.0 * PAD;
        let mut top = cell.label_height;
        if control.guard.is_some() {
            let guard = Rect::new(PAD, top, inner, TARGET);
            cell.guard = Some(guard);
            cell.zones.push(Zone {
                rect: guard,
                act: Act::Guard,
            });
            top = guard.bottom() + 0.6;
        }
        if look != Look::Press {
            for lamp in &control.lamps {
                let lines = lines(&engraved(&lamp.caption), inner - 1.0, SMALL, 2);
                let high = lines.len().max(1) as f32 * SMALL_PITCH + 1.2;
                let rect = Rect::new(PAD, top, inner, high);
                cell.lamps.push(Name { lines, rect });
                top = rect.bottom() + 0.6;
            }
        }
        let body = Body::new(control, look, Rect::new(PAD, top, inner, 0.0));
        cell.face = body.face;
        cell.names = body.names;
        cell.lamps.extend(body.lamps);
        cell.value = body.value;
        cell.zones.extend(body.zones);
        cell.rect.h = body.bottom + PAD;
        cell
    }

    /// The cell of `indicator`, `width` wide, with its corner at the origin.
    pub(super) fn of_indicator(thing: Thing, indicator: &Indicator, width: f32) -> Self {
        let look = indicator_look(indicator);
        let inner = width - 2.0 * PAD;
        if look == Look::Lamp {
            let mut cell = Self::labelled(thing, look, "", width);
            let lines = lines(&engraved(&indicator.label), inner - 2.0 * PAD, LABEL, 2);
            let high = (lines.len() as f32 * LABEL_PITCH + 3.0).max(7.0);
            cell.face = Rect::new(PAD, PAD, inner, high);
            cell.lamps.push(Name {
                lines,
                rect: cell.face,
            });
            cell.rect.h = cell.face.bottom() + PAD;
            return cell;
        }
        let mut cell = Self::labelled(thing, look, &indicator.label, width);
        let high = if look == Look::Gauge { 13.0 } else { 6.0 };
        cell.face = Rect::new(PAD, cell.label_height, inner, high);
        let mut bottom = cell.face.bottom();
        if look == Look::Gauge {
            let value = Rect::new(PAD, bottom, inner, 3.2);
            cell.value = Some(value);
            bottom = value.bottom();
        }
        cell.rect.h = bottom + PAD;
        cell
    }

    /// Moves everything in the cell down, and leaves the cell where it is.
    pub(super) fn lower(&mut self, by: f32) {
        self.move_contents(0.0, by);
    }

    /// Moves the cell with everything in it.
    pub(super) fn shift(&mut self, dx: f32, dy: f32) {
        self.rect = self.rect.moved(dx, dy);
        self.move_contents(dx, dy);
    }

    fn move_contents(&mut self, dx: f32, dy: f32) {
        let names = self.names.iter_mut().chain(self.lamps.iter_mut());
        for name in names.chain(std::iter::once(&mut self.label)) {
            name.rect = name.rect.moved(dx, dy);
        }
        for zone in &mut self.zones {
            zone.rect = zone.rect.moved(dx, dy);
        }
        self.face = self.face.moved(dx, dy);
        self.guard = self.guard.map(|rect| rect.moved(dx, dy));
        self.value = self.value.map(|rect| rect.moved(dx, dy));
    }
}
