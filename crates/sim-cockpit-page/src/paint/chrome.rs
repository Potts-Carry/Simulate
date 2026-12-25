//! Draws what is around the sheet: the bar at the head, the panels to choose from, the
//! rail and the line in which the page answers.

use super::{BRIGHT, CAUTION, DIM, EDGE, GROUND, HOLLOW, PANE, PART, PLATE, POINTED, Pen, THIN};
use crate::drawing::{Align, Rect};
use crate::frame::{Frame, Rail, TAB};
use crate::layout::{LABEL, LABEL_PITCH};
use crate::lettering::{engraved, letters_in, width, wrap};

/// What the page always says of itself.
const ONLY: &str = "FOR SIMULATION ONLY";
/// The height of the capitals of a title, millimetres.
const TITLE: f32 = 2.1;

/// What is written around the sheet.
pub(crate) struct Chrome<'a> {
    pub(crate) frame: &'a Frame,
    /// The title of the open panel.
    pub(crate) title: &'a str,
    /// The line in which the page answers, and whether it says that something was refused.
    pub(crate) answer: Option<(&'a str, bool)>,
    /// The rail with how far down the thumb begins and ends, each as a share of the track.
    pub(crate) rail: Option<(Rail, [f32; 2])>,
    pub(crate) lists_shown: bool,
}

/// Draws everything around the sheet that does not scroll.
pub(crate) fn chrome(pen: &mut Pen, shown: &Chrome<'_>) {
    let frame = shown.frame;
    pen.boxed(frame.page, Some(GROUND), None);
    let words = frame.words;
    let [_, middle] = words.centre();
    let only = width(ONLY, LABEL);
    let name = "COCKPIT";
    let named = width(name, TITLE) + 4.0;
    let left = if words.w >= named + only {
        pen.text([words.x + 1.0, middle], TITLE, Align::Left, BRIGHT, name);
        words.x + named
    } else {
        words.x
    };
    pen.text([left, middle], LABEL, Align::Left, CAUTION, ONLY);
    if let Some(key) = frame.lists_key {
        let colour = if shown.lists_shown { POINTED } else { BRIGHT };
        pen.key(key, "CHECKLISTS", colour);
    }
    pen.key(frame.close_key, "CLOSE", BRIGHT);
    let title = Rect::new(
        frame.title.x + 0.6,
        frame.title.y,
        frame.title.w - 1.2,
        frame.title.h - 0.8,
    );
    pen.line_in(title, TITLE, Align::Left, BRIGHT, &engraved(shown.title));
    if let Some((rail, thumb)) = &shown.rail {
        draw_rail(pen, rail, *thumb);
    }
    pen.boxed(frame.foot, Some(PANE), Some((EDGE, THIN)));
    if let Some((answer, refused)) = shown.answer {
        let colour = if refused { CAUTION } else { BRIGHT };
        let inner = Rect::new(
            frame.foot.x + 1.0,
            frame.foot.y,
            frame.foot.w - 2.0,
            frame.foot.h,
        );
        let lines = wrap(answer, letters_in(inner.w, LABEL), 2);
        pen.block(
            inner,
            &lines,
            (LABEL, LABEL_PITCH + 0.4),
            Align::Left,
            colour,
        );
    }
}

fn draw_rail(pen: &mut Pen, rail: &Rail, [from, to]: [f32; 2]) {
    for (key, way) in [(rail.up, -1.0), (rail.down, 1.0)] {
        pen.boxed(key, Some(PART), Some((EDGE, THIN)));
        let [x, y] = key.centre();
        pen.area(
            &[
                [x, y + 1.6 * way],
                [x - 2.4, y - 1.4 * way],
                [x + 2.4, y - 1.4 * way],
            ],
            BRIGHT,
        );
    }
    let track = rail.track;
    pen.boxed(track, Some(HOLLOW), Some((EDGE, THIN)));
    let thumb = Rect::new(
        track.x + 1.5,
        track.y + track.h * from,
        track.w - 3.0,
        track.h * (to - from),
    );
    pen.boxed(thumb, Some(PART), Some((EDGE, THIN)));
}

/// Draws the list of panels, scrolled by `scroll`: `titles` in order, the open one of the
/// number `open`, and those the checklist points at in `pointed`.
pub(crate) fn tabs(
    pen: &mut Pen,
    area: Rect,
    (titles, open): (&[&str], usize),
    pointed: &[usize],
    scroll: f32,
) {
    pen.boxed(area, Some(PANE), None);
    pen.from([area.x, area.y - scroll]);
    for (at, title) in titles.iter().enumerate() {
        let rect = Rect::new(0.0, TAB * at as f32, area.w, TAB);
        if !pen.sees(rect) {
            continue;
        }
        let (fill, colour) = if at == open {
            (PART, BRIGHT)
        } else {
            (PLATE, DIM)
        };
        pen.boxed(rect, Some(fill), Some((EDGE, THIN)));
        if pointed.contains(&at) {
            pen.boxed(Rect::new(0.0, rect.y, 1.4, TAB), Some(POINTED), None);
        }
        let inner = Rect::new(2.2, rect.y, rect.w - 3.0, rect.h);
        let lines = wrap(&engraved(title), letters_in(inner.w, LABEL), 3);
        pen.block(inner, &lines, (LABEL, LABEL_PITCH), Align::Left, colour);
    }
    more(pen, area, scroll, TAB * titles.len() as f32);
}

/// An arrow at the top and at the bottom of `area` where there is more than is seen of the
/// `whole` height that is scrolled by `scroll`.
pub(crate) fn more(pen: &mut Pen, area: Rect, scroll: f32, whole: f32) {
    pen.from([0.0, 0.0]);
    let x = area.right() - 2.6;
    let above = (scroll > 0.1, area.y + 0.8, 1.0);
    let below = (whole - scroll > area.h + 0.1, area.bottom() - 0.8, -1.0);
    for (is_more, y, down) in [above, below] {
        if is_more {
            let base = y + 1.7 * down;
            pen.area(&[[x, y], [x - 1.5, base], [x + 1.5, base]], POINTED);
        }
    }
}
