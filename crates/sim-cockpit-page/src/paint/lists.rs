//! Draws the checklists.

use sim_aircraft_systems::ChecklistKind;

use super::{
    BRIGHT, CAUTION, DIM, DONE, EDGE, GUARD, HOLLOW, PANE, PART, PLATE, POINTED, Pen, THICK, THIN,
};
use crate::drawing::{Align, Rect, Rgba8};
use crate::layout::{LABEL, LABEL_PITCH, SMALL, SMALL_PITCH};
use crate::lettering::width;
use crate::pane::{ItemRow, ListRow, Pane, Rows, call_width};
use crate::runner::ItemState;

fn kind_colour(kind: ChecklistKind) -> Rgba8 {
    match kind {
        ChecklistKind::Normal => DIM,
        ChecklistKind::Abnormal => CAUTION,
        ChecklistKind::Emergency => GUARD,
    }
}

/// Draws what of the pane does not scroll.
pub(crate) fn pane(pen: &mut Pen, pane: &Pane) {
    pen.boxed(pane.rect, Some(PANE), Some((EDGE, THIN)));
    let bar = Rect::new(pane.rect.x, pane.rect.y, pane.rect.w, 0.9);
    pen.boxed(bar, Some(kind_colour(pane.kind)), None);
    pen.block(
        pane.title_at,
        &pane.title,
        (LABEL, LABEL_PITCH),
        Align::Left,
        BRIGHT,
    );
    for (rect, _, words) in &pane.keys {
        pen.key(*rect, words, BRIGHT);
    }
    pen.line_in(pane.foot, SMALL, Align::Left, DIM, &pane.progress);
}

/// Draws the rows of the pane, scrolled by `scroll`.
pub(crate) fn rows(pen: &mut Pen, pane: &Pane, scroll: f32) {
    pen.from([pane.view.x, pane.view.y - scroll]);
    match &pane.rows {
        Rows::Lists(rows) => {
            for row in rows.iter() {
                if pen.sees(row.rect) {
                    list(pen, row);
                }
            }
        }
        Rows::Items(rows) => {
            for row in rows.iter() {
                if pen.sees(row.rect) {
                    item(pen, row);
                }
            }
        }
    }
    super::more(pen, pane.view, scroll, pane.height);
}

fn list(pen: &mut Pen, row: &ListRow) {
    pen.boxed(row.rect, Some(PLATE), Some((EDGE, THIN)));
    let bar = Rect::new(row.rect.x, row.rect.y, 1.2, row.rect.h);
    pen.boxed(bar, Some(kind_colour(row.kind)), None);
    let titled = row.title.len() as f32 * LABEL_PITCH;
    let spare = (row.rect.h - titled - SMALL_PITCH) / 2.0;
    let inner = Rect::new(
        row.rect.x + 2.4,
        row.rect.y + spare,
        row.rect.w - 4.8,
        titled,
    );
    pen.block(inner, &row.title, (LABEL, LABEL_PITCH), Align::Left, BRIGHT);
    let below = Rect::new(inner.x, inner.bottom(), inner.w, SMALL_PITCH);
    pen.line_in(below, SMALL, Align::Left, DIM, &row.notes);
}

/// The box of an item: empty, or with its tick.
fn tick_box(pen: &mut Pen, row: &ItemRow) {
    let [x, y] = row.box_at().centre();
    let rect = Rect::new(x - 2.4, y - 2.4, 4.8, 4.8);
    // A box that a hand ticks is raised like a key; one the cockpit ticks is not.
    let (fill, edge) = if row.by_hand {
        (PART, (BRIGHT, 2.0 * THIN))
    } else {
        (HOLLOW, (EDGE, THIN))
    };
    pen.boxed(rect, Some(fill), Some(edge));
    let colour = match row.state {
        ItemState::Done => DONE,
        ItemState::Lapsed => CAUTION,
        ItemState::Ahead => DIM,
        ItemState::Later => return,
        ItemState::Present => {
            if !row.by_hand {
                pen.area(
                    &[[x - 1.1, y - 1.7], [x + 1.7, y], [x - 1.1, y + 1.7]],
                    POINTED,
                );
            }
            return;
        }
    };
    let tick = [[x - 1.6, y + 0.1], [x - 0.4, y + 1.4], [x + 1.7, y - 1.5]];
    pen.path(&tick, colour, THICK);
}

fn item(pen: &mut Pen, row: &ItemRow) {
    let present = row.state == ItemState::Present;
    let fill = if present { PART } else { PLATE };
    pen.boxed(row.rect, Some(fill), Some((EDGE, THIN)));
    if present {
        pen.boxed(row.rect.inset(0.3), None, Some((POINTED, 2.0 * THIN)));
    }
    tick_box(pen, row);
    let words = row.words();
    let colour = match row.state {
        ItemState::Done | ItemState::Later | ItemState::Ahead => DIM,
        ItemState::Present | ItemState::Lapsed => BRIGHT,
    };
    let sized = (LABEL, LABEL_PITCH);
    let called = Rect::new(
        words.x,
        words.y,
        words.w,
        row.call.len() as f32 * LABEL_PITCH,
    );
    pen.block(called, &row.call, sized, Align::Left, colour);
    let mut below = called.bottom();
    let answer = row.answer.len() as f32 * LABEL_PITCH;
    if row.one_line {
        pen.block(called, &row.answer, sized, Align::Right, colour);
        leader(pen, row, called);
    } else {
        let rect = Rect::new(words.x, below, words.w, answer);
        pen.block(rect, &row.answer, sized, Align::Right, colour);
        below = rect.bottom();
    }
    if !row.notes.is_empty() {
        let rect = Rect::new(words.x, below, words.w, SMALL_PITCH);
        let warns = row.assumed || row.state == ItemState::Lapsed;
        let colour = if warns { CAUTION } else { POINTED };
        pen.line_in(rect, SMALL, Align::Left, colour, &row.notes);
    }
}

/// The dots from the call to its answer.
fn leader(pen: &mut Pen, row: &ItemRow, line: Rect) {
    let from = line.x + call_width(row) + 1.0;
    let to = line.right() - row.answer.first().map_or(0.0, |text| width(text, LABEL)) - 1.0;
    let y = line.centre()[1] + 0.6;
    let mut x = from;
    while x < to {
        pen.boxed(Rect::new(x, y, 0.25, 0.25), Some(EDGE), None);
        x += 1.4;
    }
}
