//! The checklists as they are shown: all of them to choose from, or the open one item by
//! item.

use sim_aircraft_systems::{ChecklistKind, Item};
use sim_core::SimInstant;

use crate::drawing::Rect;
use crate::layout::{LABEL, LABEL_PITCH, SMALL_PITCH, TARGET};
use crate::lettering::{engraved, letters_in, width, wrap};
use crate::runner::{ChecklistRunner, ItemState, is_said};
use crate::view::CockpitView;

/// What is left at the edges of the pane, millimetres.
const PAD: f32 = 1.2;
/// The height of the line that says how far a list has come, millimetres.
const FOOT: f32 = 4.6;
/// The width of the box in which an item is ticked, millimetres.
const BOX: f32 = TARGET;

/// What a key of the pane does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PaneKey {
    /// Opens the list of this number.
    Open(usize),
    /// Closes the open list and shows all of them.
    All,
    /// Begins the open list anew.
    Restart,
    /// Goes to the control of the present item.
    Show,
    /// Goes to the control of the item of this number.
    Item(usize),
    /// Ticks the item of this number by hand, or takes the tick back.
    Tick(usize),
}

/// One item of the open list, as it is shown.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ItemRow {
    pub(crate) item: usize,
    pub(crate) state: ItemState,
    /// It is ticked by hand.
    pub(crate) by_hand: bool,
    /// Its condition is an assumption of who wrote the list down.
    pub(crate) assumed: bool,
    pub(crate) call: Vec<String>,
    pub(crate) answer: Vec<String>,
    /// The answer stands in the line of the call.
    pub(crate) one_line: bool,
    /// What is said about the item, in small letters.
    pub(crate) notes: String,
    /// How high the words are.
    pub(crate) high: f32,
    pub(crate) rect: Rect,
}

/// One list to choose, as it is shown.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ListRow {
    pub(crate) list: usize,
    pub(crate) kind: ChecklistKind,
    pub(crate) title: Vec<String>,
    pub(crate) notes: String,
    pub(crate) rect: Rect,
}

/// What the pane shows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Rows {
    Lists(Vec<ListRow>),
    Items(Vec<ItemRow>),
}

/// The pane, laid out. The rows are in millimetres from the top of what is scrolled, all
/// else from the corner of the page.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pane {
    pub(crate) rect: Rect,
    pub(crate) title: Vec<String>,
    pub(crate) title_at: Rect,
    pub(crate) kind: ChecklistKind,
    pub(crate) keys: Vec<(Rect, PaneKey, &'static str)>,
    /// What is seen of the rows.
    pub(crate) view: Rect,
    pub(crate) rows: Rows,
    /// How high all the rows are.
    pub(crate) height: f32,
    pub(crate) foot: Rect,
    pub(crate) progress: String,
}

/// `at` as the time that has passed in the flight.
pub(crate) fn flight_time(at: SimInstant) -> String {
    let (seconds, _) = at.seconds_and_subsec_ticks();
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    format!("{hours}H{minutes:02}M{:02}S", seconds % 60)
}

/// How the kind of a list is written.
pub(crate) fn kind_words(kind: ChecklistKind) -> &'static str {
    match kind {
        ChecklistKind::Normal => "NORMAL",
        ChecklistKind::Abnormal => "ABNORMAL",
        ChecklistKind::Emergency => "EMERGENCY",
    }
}

/// How far the list of the number `list` has come, in words.
fn progress(runner: &ChecklistRunner, list: usize) -> String {
    let items = runner.lists().get(list).map_or(0, |list| list.items.len());
    match runner.finished_at(list) {
        Some(at) => format!("FINISHED AT {}", flight_time(at)),
        None => format!("{} OF {items} DONE", runner.done(list)),
    }
}

/// What is said about an item beside what is called.
fn notes(item: &Item, state: ItemState, by_hand: bool) -> String {
    let mut notes = Vec::new();
    if item.assumed {
        notes.push("ASSUMED");
    }
    match state {
        ItemState::Lapsed => notes.push("DONE, NO LONGER SO"),
        ItemState::Ahead => notes.push("ALREADY SO"),
        ItemState::Present if by_hand => notes.push("TICK BY HAND"),
        ItemState::Present | ItemState::Later | ItemState::Done => {}
    }
    engraved(&notes.join(" / "))
}

impl ItemRow {
    /// The row of `item`, `wide` millimetres wide, with its top at `top`.
    fn new(at: usize, item: &Item, state: ItemState, (wide, top): (f32, f32)) -> Self {
        let text = wide - BOX - 2.0 * PAD;
        let letters = letters_in(text, LABEL);
        let (call, answer) = (engraved(&item.call), engraved(&item.answer));
        // Three letters at least stay between the two, for the dots.
        let one_line = call.chars().count() + answer.chars().count() + 3 <= letters;
        let call = wrap(&call, letters, 4);
        let answer = wrap(&answer, letters, 4);
        let by_hand = is_said(item);
        let notes = notes(item, state, by_hand);
        let mut high = call.len() as f32 * LABEL_PITCH;
        if !one_line {
            high += answer.len() as f32 * LABEL_PITCH;
        }
        if !notes.is_empty() {
            high += SMALL_PITCH;
        }
        Self {
            item: at,
            state,
            by_hand,
            assumed: item.assumed,
            call,
            answer,
            one_line,
            notes,
            high,
            rect: Rect::new(0.0, top, wide, (high + 2.0 * PAD).max(TARGET + 0.4)),
        }
    }

    /// Where the item is ticked.
    pub(crate) fn box_at(&self) -> Rect {
        Rect::new(self.rect.x, self.rect.y, BOX, self.rect.h)
    }

    /// Where the words of the item are, in the middle of its height.
    pub(crate) fn words(&self) -> Rect {
        let left = self.rect.x + BOX + PAD;
        let top = self.rect.y + (self.rect.h - self.high) / 2.0;
        Rect::new(left, top, self.rect.right() - PAD - left, self.high)
    }
}

impl Pane {
    /// Lays out the open list of `runner`, or all lists when none is open, in `rect`.
    pub(crate) fn new(runner: &ChecklistRunner, view: &CockpitView<'_>, rect: Rect) -> Self {
        let inner = rect.inset(PAD);
        let foot = Rect::new(inner.x, rect.bottom() - FOOT, inner.w, FOOT);
        let open = runner.opened().zip(runner.open_list());
        let Some((number, list)) = open else {
            let title_at = Rect::new(inner.x, inner.y, inner.w, LABEL_PITCH + 1.0);
            let (rows, height) = Self::lists(runner, rect.w);
            let top = title_at.bottom() + PAD;
            return Self {
                rect,
                title: vec!["CHECKLISTS".to_owned()],
                title_at,
                kind: ChecklistKind::Normal,
                keys: Vec::new(),
                view: Rect::new(rect.x, top, rect.w, (foot.y - top).max(1.0)),
                rows: Rows::Lists(rows),
                height,
                foot,
                progress: format!("{} LISTS", runner.lists().len()),
            };
        };
        let title = wrap(&engraved(&list.title), letters_in(inner.w, LABEL), 2);
        let high = title.len().max(1) as f32 * LABEL_PITCH + 1.4;
        let title_at = Rect::new(inner.x, inner.y, inner.w, high);
        let keys = Self::keys(Rect::new(inner.x, title_at.bottom(), inner.w, TARGET));
        let top = title_at.bottom() + TARGET + PAD;
        let mut rows: Vec<ItemRow> = Vec::new();
        let mut height = 0.0;
        for (at, item) in list.items.iter().enumerate() {
            let state = runner.state(view, at).unwrap_or(ItemState::Later);
            let row = ItemRow::new(at, item, state, (rect.w, height));
            height = row.rect.bottom();
            rows.push(row);
        }
        Self {
            rect,
            title,
            title_at,
            kind: list.kind,
            keys,
            view: Rect::new(rect.x, top, rect.w, (foot.y - top).max(1.0)),
            rows: Rows::Items(rows),
            height,
            foot,
            progress: progress(runner, number),
        }
    }

    fn keys(area: Rect) -> Vec<(Rect, PaneKey, &'static str)> {
        let each = (area.w - 2.0 * PAD) / 3.0;
        [
            (PaneKey::All, "ALL LISTS"),
            (PaneKey::Restart, "RESTART"),
            (PaneKey::Show, "SHOW ME"),
        ]
        .into_iter()
        .zip([0.0, 1.0, 2.0])
        .map(|((key, words), nth)| {
            let x = area.x + nth * (each + PAD);
            (Rect::new(x, area.y, each, area.h), key, words)
        })
        .collect()
    }

    fn lists(runner: &ChecklistRunner, wide: f32) -> (Vec<ListRow>, f32) {
        let mut rows = Vec::new();
        let mut top = 0.0;
        let letters = letters_in(wide - 4.0 * PAD, LABEL);
        for (number, list) in runner.lists().iter().enumerate() {
            let title = wrap(&engraved(&list.title), letters, 2);
            let words = kind_words(list.kind);
            let notes = format!("{words} / {}", progress(runner, number));
            let high = title.len() as f32 * LABEL_PITCH + SMALL_PITCH + 2.0 * PAD;
            let rect = Rect::new(0.0, top, wide, high.max(TARGET + 0.4));
            top = rect.bottom();
            rows.push(ListRow {
                list: number,
                kind: list.kind,
                title,
                notes,
                rect,
            });
        }
        (rows, top)
    }

    /// Where the row of the item `item` is.
    pub(crate) fn row_of(&self, item: usize) -> Option<Rect> {
        match &self.rows {
            Rows::Items(rows) => rows.get(item).map(|row| row.rect),
            Rows::Lists(_) => None,
        }
    }

    /// The key at `at`, for rows that are scrolled by `scroll`, with its rectangle on the
    /// page.
    pub(crate) fn key_at(&self, at: [f32; 2], scroll: f32) -> Option<(PaneKey, Rect)> {
        let fixed = self.keys.iter().find(|(rect, ..)| rect.contains(at));
        if let Some((rect, key, _)) = fixed {
            return Some((*key, *rect));
        }
        if !self.view.contains(at) {
            return None;
        }
        let [x, y] = at;
        let within = [x - self.view.x, y - self.view.y + scroll];
        let on_page = |rect: Rect| rect.moved(self.view.x, self.view.y - scroll);
        match &self.rows {
            Rows::Lists(rows) => rows
                .iter()
                .find(|row| row.rect.contains(within))
                .map(|row| (PaneKey::Open(row.list), on_page(row.rect))),
            Rows::Items(rows) => {
                let row = rows.iter().find(|row| row.rect.contains(within))?;
                if row.by_hand && row.box_at().contains(within) {
                    Some((PaneKey::Tick(row.item), on_page(row.box_at())))
                } else {
                    Some((PaneKey::Item(row.item), on_page(row.rect)))
                }
            }
        }
    }
}

/// The width the words of a call take, so that dots can lead from it to the answer.
pub(crate) fn call_width(row: &ItemRow) -> f32 {
    row.call.first().map_or(0.0, |call| width(call, LABEL))
}

#[cfg(test)]
mod tests {
    use sim_core::TickSpan;

    use super::*;

    #[test]
    fn the_time_of_a_flight_is_written_in_signs_the_page_has() {
        let at = |seconds| {
            let span = TickSpan::from_seconds_and_subsec_ticks(seconds, 5);
            flight_time(SimInstant::START.advanced(span))
        };
        assert_eq!(at(0), "0H00M00S");
        assert_eq!(at(3_723), "1H02M03S");
    }
}
