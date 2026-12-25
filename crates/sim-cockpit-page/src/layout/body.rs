//! What is under the label of a control: the part that moves, the names of its places and
//! the zones in which a finger works it.

use sim_aircraft_systems::{Control, Mark, Travel};

use super::cell::{Act, Look, Name, PAD, SMALL, SMALL_PITCH, TARGET, Zone, lines, width_for};
use crate::drawing::Rect;
use crate::lettering::{cut, engraved, letters_in, width};

/// The width of a dial or a knob between its two ends, millimetres.
const DIAL: f32 = 12.0;
/// The height of a slot that a lever slides in through a range, millimetres.
const SLOT: f32 = 38.0;
/// How far the ends of a range are from the ends of its slot, millimetres.
pub(super) const SLOT_END: f32 = 3.0;
/// How wide the slot is with what slides in it, millimetres.
const SLOT_WIDTH: f32 = 11.0;
/// The height of a value written under a control, millimetres.
const VALUE: f32 = 3.0;
/// The most lines of the name of one place beside its place.
const NAME_LINES: usize = 3;
/// What is left between two names in one line, millimetres.
const NAME_GAP: f32 = 1.8;

/// The body of one control.
pub(super) struct Body {
    pub(super) face: Rect,
    pub(super) names: Vec<Name>,
    pub(super) lamps: Vec<Name>,
    pub(super) value: Option<Rect>,
    pub(super) zones: Vec<Zone>,
    /// How far down it goes.
    pub(super) bottom: f32,
}

/// The names of the places of `control`, or of the marks of its range.
fn names_of(control: &Control) -> Vec<String> {
    match &control.travel {
        Travel::Fixed | Travel::Endless => Vec::new(),
        Travel::Detents { places, .. } => {
            places.iter().map(|place| engraved(&place.name)).collect()
        }
        Travel::Range { marks, .. } => marks.iter().map(|mark| engraved(&mark.name)).collect(),
    }
}

/// How many places of `control` it stays at without a hand.
fn resting(control: &Control) -> usize {
    match &control.travel {
        Travel::Detents { places, .. } => places.iter().filter(|place| !place.springs_back).count(),
        Travel::Fixed | Travel::Range { .. } | Travel::Endless => 0,
    }
}

/// The widest of `names`, each in at most `rows` lines.
fn widest(names: &[String], rows: usize) -> f32 {
    let widths = names.iter().map(|name| width_for(name, rows, SMALL));
    widths.fold(0.0, f32::max)
}

/// The least width of the body of `control`, millimetres.
pub(super) fn need(control: &Control, look: Look) -> f32 {
    let names = names_of(control);
    let captions: Vec<String> = control
        .lamps
        .iter()
        .map(|lamp| engraved(&lamp.caption))
        .collect();
    let lamps = widest(&captions, 2) + 2.0;
    let guard = if control.guard.is_some() { 15.5 } else { 0.0 };
    let body = match look {
        Look::Switch | Look::Lever | Look::Handle => TARGET + widest(&names, 2) + 1.0,
        Look::Dial | Look::Turn => 2.0 * TARGET + DIAL,
        Look::Slide | Look::Wheel => {
            let marks = widest(&names, 1);
            SLOT_WIDTH + if names.is_empty() { 0.0 } else { marks + 3.0 }
        }
        Look::Press => {
            let stands = if resting(control) > 1 {
                widest(&names, 1)
            } else {
                0.0
            };
            stands.max(13.0)
        }
        Look::Blank => 14.0,
        // With its edges just two columns of the narrowest: there are many of them.
        Look::Breaker | Look::Gauge | Look::Digits | Look::Lamp | Look::Flag => 10.6,
    };
    body.max(lamps).max(guard)
}

/// `names` one after the other in centred lines of `area`, from its top on; returns where
/// they end.
fn flow(names: &[String], area: Rect) -> (Vec<Name>, f32) {
    let mut rows: Vec<(f32, Vec<(String, f32)>)> = Vec::new();
    for name in names {
        let name = cut(name, letters_in(area.w, SMALL));
        let wide = width(&name, SMALL);
        match rows.last_mut() {
            Some((taken, row)) if *taken + NAME_GAP + wide <= area.w => {
                *taken += NAME_GAP + wide;
                row.push((name, wide));
            }
            _ => rows.push((wide, vec![(name, wide)])),
        }
    }
    let (mut placed, mut top) = (Vec::new(), area.y);
    for (taken, row) in rows {
        let mut left = area.x + (area.w - taken) / 2.0;
        for (name, wide) in row {
            placed.push(Name {
                lines: vec![name],
                rect: Rect::new(left, top, wide, SMALL_PITCH),
            });
            left += wide + NAME_GAP;
        }
        top += SMALL_PITCH + 0.3;
    }
    (placed, top)
}

/// Where on a slot from `top` down to `bottom` the value `at` of a range lies; the least
/// value at the bottom.
pub(crate) fn height_on(slot: Rect, (least, most): (f64, f64), at: f64) -> f32 {
    let share = ((at - least) / (most - least)).clamp(0.0, 1.0) as f32;
    slot.bottom() - SLOT_END - share * (slot.h - 2.0 * SLOT_END)
}

/// The value of a range at the height `y` of its slot.
pub(crate) fn value_at(slot: Rect, (least, most): (f64, f64), y: f32) -> f64 {
    let way = slot.h - 2.0 * SLOT_END;
    let share = f64::from(((slot.bottom() - SLOT_END - y) / way).clamp(0.0, 1.0));
    least + share * (most - least)
}

/// The names of the `marks` of a range beside its slot, each at the height of its mark or as
/// near to it as the others let it be.
fn beside(slot: Rect, (least, most): (f64, f64), marks: &[Mark], area: Rect) -> Vec<Name> {
    let letters = letters_in(area.w, SMALL);
    // From the greatest mark, at the top, down; then up again from the bottom.
    let mut tops: Vec<f32> = Vec::new();
    for mark in marks.iter().rev() {
        let wished = height_on(slot, (least, most), mark.at) - SMALL_PITCH / 2.0;
        let above = tops.last().map_or(area.y, |top| top + SMALL_PITCH);
        tops.push(wished.max(above));
    }
    let mut below = area.bottom();
    for top in tops.iter_mut().rev() {
        *top = top.min(below - SMALL_PITCH);
        below = *top;
    }
    marks
        .iter()
        .zip(tops.iter().rev())
        .map(|(mark, top)| Name {
            lines: vec![cut(&engraved(&mark.name), letters)],
            rect: Rect::new(area.x, *top, area.w, SMALL_PITCH),
        })
        .collect()
}

impl Body {
    /// The body of `control` in `area`, whose height is not yet known.
    pub(super) fn new(control: &Control, look: Look, area: Rect) -> Self {
        let names = names_of(control);
        match look {
            Look::Switch | Look::Lever | Look::Handle => Self::upright(&names, look, area),
            Look::Dial => Self::dial(&names, area),
            Look::Turn => Self::turn(&names, area),
            Look::Slide | Look::Wheel => Self::slide(control, look, area),
            Look::Press => Self::press(control, area),
            Look::Breaker => {
                let zone = Rect::new(area.x, area.y, area.w, TARGET);
                Self::plain(zone, Act::Flip)
            }
            _ => {
                let zone = Rect::new(area.x, area.y, area.w, TARGET);
                Self::plain(zone, Act::Nothing)
            }
        }
    }

    fn plain(face: Rect, act: Act) -> Self {
        Self {
            face,
            names: Vec::new(),
            lamps: Vec::new(),
            value: None,
            zones: vec![Zone { rect: face, act }],
            bottom: face.bottom(),
        }
    }

    /// Places above one another, the first at the top, with their names to the right.
    fn upright(names: &[String], look: Look, area: Rect) -> Self {
        let beside = widest(names, 2).min(area.w - TARGET - 1.0);
        let left = area.x + (area.w - TARGET - 1.0 - beside) / 2.0;
        let high = TARGET * names.len() as f32;
        let row = |at: usize, x: f32, w: f32| Rect::new(x, area.y + TARGET * at as f32, w, TARGET);
        let zones = if look == Look::Switch {
            (0..names.len())
                .zip(0..=u8::MAX)
                .map(|(at, place)| Zone {
                    rect: row(at, area.x, area.w),
                    act: Act::Go(place),
                })
                .collect()
        } else {
            vec![Zone {
                rect: Rect::new(area.x, area.y, area.w, high),
                act: Act::Follow,
            }]
        };
        let named = names.iter().enumerate().map(|(at, name)| Name {
            lines: lines(name, beside, SMALL, NAME_LINES),
            rect: row(at, left + TARGET + 1.0, beside),
        });
        Self {
            face: Rect::new(left, area.y, TARGET, high),
            names: named.collect(),
            lamps: Vec::new(),
            value: None,
            zones,
            bottom: area.y + high,
        }
    }

    /// The round part in the middle, and the ends to the left and the right of it.
    fn round(area: Rect) -> (Rect, Rect, Rect) {
        let middle = Rect::new(area.x + (area.w - DIAL) / 2.0, area.y, DIAL, DIAL);
        let left = Rect::new(area.x, area.y, middle.x - area.x, DIAL);
        let right = Rect::new(middle.right(), area.y, area.right() - middle.right(), DIAL);
        (left, middle, right)
    }

    fn dial(names: &[String], area: Rect) -> Self {
        let (left, face, right) = Self::round(area);
        let half = |rect: Rect, x: f32, up: bool| Zone {
            rect: Rect::new(x, rect.y, rect.w + face.w / 2.0, rect.h),
            act: Act::Step { up },
        };
        let below = Rect::new(area.x, face.bottom() + 0.8, area.w, 0.0);
        let (names, bottom) = flow(names, below);
        Self {
            face,
            names,
            lamps: Vec::new(),
            value: None,
            zones: vec![
                half(left, left.x, false),
                half(right, right.x - face.w / 2.0, true),
            ],
            bottom,
        }
    }

    fn turn(names: &[String], area: Rect) -> Self {
        let (left, face, right) = Self::round(area);
        let value = Rect::new(area.x, face.bottom() + 0.4, area.w, VALUE);
        let (names, bottom) = flow(names, Rect::new(area.x, value.bottom() + 0.4, area.w, 0.0));
        Self {
            face,
            names,
            lamps: Vec::new(),
            value: Some(value),
            zones: vec![
                Zone {
                    rect: left,
                    act: Act::Step { up: false },
                },
                Zone {
                    rect: face,
                    act: Act::Turn,
                },
                Zone {
                    rect: right,
                    act: Act::Step { up: true },
                },
            ],
            bottom,
        }
    }

    fn slide(control: &Control, look: Look, area: Rect) -> Self {
        let (ends, marks) = match &control.travel {
            Travel::Range {
                least, most, marks, ..
            } => ((*least, *most), marks.as_slice()),
            Travel::Fixed | Travel::Detents { .. } | Travel::Endless => ((0.0, 1.0), [].as_slice()),
        };
        let wide = widest(&names_of(control), 1);
        let beside_width = if marks.is_empty() { 0.0 } else { wide + 3.0 };
        let spare = (area.w - SLOT_WIDTH - beside_width).max(0.0);
        let face = Rect::new(area.x + spare / 2.0, area.y, SLOT_WIDTH, SLOT);
        let names_at = Rect::new(
            face.right() + 3.0,
            area.y,
            (area.right() - face.right() - 3.0).max(1.0),
            SLOT,
        );
        let value = Rect::new(area.x, face.bottom(), area.w, VALUE);
        Self {
            face,
            names: beside(face, ends, marks, names_at),
            lamps: Vec::new(),
            value: Some(value),
            zones: vec![Zone {
                rect: Rect::new(area.x, area.y, area.w, SLOT),
                act: if look == Look::Wheel {
                    Act::Roll
                } else {
                    Act::Slide
                },
            }],
            bottom: value.bottom(),
        }
    }

    /// The cap of a button, with its lamps above one another in it.
    fn press(control: &Control, area: Rect) -> Self {
        let mut lamps = Vec::new();
        let mut top = area.y + PAD;
        for lamp in &control.lamps {
            let lines = lines(&engraved(&lamp.caption), area.w - 2.0 * PAD, SMALL, 2);
            let high = lines.len().max(1) as f32 * SMALL_PITCH + 1.2;
            let rect = Rect::new(area.x + PAD, top, area.w - 2.0 * PAD, high);
            top = rect.bottom() + 0.5;
            lamps.push(Name { lines, rect });
        }
        // Few lamps share the height a finger needs.
        let spare = (area.y + TARGET + PAD - top).max(0.0);
        let each = spare / lamps.len().max(1) as f32;
        for (nth, lamp) in lamps.iter_mut().enumerate() {
            lamp.rect.y += each * nth as f32;
            lamp.rect.h += each;
        }
        let face = Rect::new(area.x, area.y, area.w, top + spare - 0.5 + PAD - area.y);
        let named = resting(control) > 1;
        let value = Rect::new(area.x, face.bottom() + 0.4, area.w, VALUE);
        Self {
            face,
            names: Vec::new(),
            lamps,
            value: named.then_some(value),
            zones: vec![Zone {
                rect: face,
                act: Act::Press,
            }],
            bottom: if named { value.bottom() } else { face.bottom() },
        }
    }
}
