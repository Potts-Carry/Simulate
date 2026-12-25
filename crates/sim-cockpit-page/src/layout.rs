//! Where everything of one panel goes on its sheet.
//!
//! A cockpit says what is on a panel and in which order, and not where. The sheet keeps the
//! order: first the panel's indicators, then its controls, from left to right in rows, as
//! many to a row as the width holds. A sheet is as wide as the page lets it be and as high
//! as it needs, and the page scrolls it. Everything is in millimetres, so that a sheet is
//! the same on every screen that is as wide.

mod body;
mod cell;

use sim_aircraft_systems::{Cockpit, ControlId};

use crate::drawing::Rect;
use crate::view::Thing;

pub(crate) use body::{height_on, value_at};
pub(crate) use cell::{
    Act, Cell, LABEL, LABEL_PITCH, Look, Name, SMALL, SMALL_PITCH, TARGET, Zone,
};

/// The width the columns of a sheet have at least, millimetres. A cell takes several.
const COLUMN: f32 = 7.0;
/// What is left between two cells, millimetres.
const GAP: f32 = 1.4;

/// One panel, laid out for one width. Lengths are millimetres from the top left corner of
/// the sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelLayout {
    /// How wide the sheet is.
    pub width: f32,
    /// How high the sheet is.
    pub height: f32,
    pub(crate) cells: Vec<Cell>,
}

/// A row that is being filled.
struct Row {
    top: f32,
    columns: usize,
    cells: Vec<Cell>,
}

impl Row {
    fn new(top: f32) -> Self {
        Self {
            top,
            columns: 0,
            cells: Vec::new(),
        }
    }

    /// Puts what is under the labels of the row on one line, gives every cell the height of
    /// the row, and returns the top of the next.
    fn close(self, into: &mut Vec<Cell>) -> f32 {
        let under = |cell: &Cell| cell.label_height;
        let label = self.cells.iter().map(under).fold(0.0, f32::max);
        let height = self
            .cells
            .iter()
            .map(|cell| cell.rect.h + label - cell.label_height)
            .fold(0.0, f32::max);
        for mut cell in self.cells {
            let down = label - cell.label_height;
            cell.lower(down);
            cell.rect.h = height;
            cell.shift(0.0, self.top);
            into.push(cell);
        }
        if height > 0.0 {
            self.top + height + GAP
        } else {
            self.top
        }
    }
}

impl PanelLayout {
    /// Lays out the panel of the number `panel` of `cockpit` on a sheet `width` millimetres
    /// wide. A panel the cockpit does not have is an empty sheet.
    #[must_use]
    pub fn new(cockpit: &Cockpit, panel: usize, width: f32) -> Self {
        let columns = ((width / COLUMN).floor() as usize).max(1);
        let column = width / columns as f32;
        let mut cells = Vec::new();
        let mut row = Row::new(0.0);
        let mut place = |need: f32, build: &dyn Fn(f32) -> Cell, new_row: bool| {
            let take = (((need + GAP) / column - 1e-3).ceil() as usize).clamp(1, columns);
            if new_row || row.columns + take > columns {
                let next = std::mem::replace(&mut row, Row::new(0.0)).close(&mut cells);
                row.top = next;
            }
            let mut cell = build(take as f32 * column - GAP);
            cell.shift(row.columns as f32 * column, 0.0);
            row.columns += take;
            row.cells.push(cell);
        };
        if let Some(on) = cockpit.panels.get(panel) {
            for (at, indicator) in on.indicators.iter().enumerate() {
                let thing = Thing::Indicator { panel, at };
                let build = |width| Cell::of_indicator(thing, indicator, width);
                place(cell::indicator_need(indicator), &build, false);
            }
            let mut first = !on.indicators.is_empty();
            for (control, at) in on.controls.iter().zip(0..=u16::MAX) {
                let id = ControlId {
                    panel: u16::try_from(panel).unwrap_or(u16::MAX),
                    control: at,
                };
                let build = |width| Cell::of_control(Thing::Control(id), control, width);
                place(cell::control_need(control), &build, first);
                first = false;
            }
        }
        let end = row.close(&mut cells);
        Self {
            width,
            height: (end - GAP).max(0.0),
            cells,
        }
    }

    /// Where the cell of `thing` is, when it is on this panel.
    #[must_use]
    pub fn place(&self, thing: Thing) -> Option<Rect> {
        self.cell(thing).map(|cell| cell.rect)
    }

    /// Everything on the panel in its order, with the rectangle of its cell.
    pub fn things(&self) -> impl Iterator<Item = (Thing, Rect)> {
        self.cells.iter().map(|cell| (cell.thing, cell.rect))
    }

    /// The rectangles in which a finger works `thing`: one for each thing it can do there.
    #[must_use]
    pub fn targets(&self, thing: Thing) -> Vec<Rect> {
        self.cell(thing)
            .map(|cell| cell.zones.iter().map(|zone| zone.rect).collect())
            .unwrap_or_default()
    }

    pub(crate) fn cell(&self, thing: Thing) -> Option<&Cell> {
        self.cells.iter().find(|cell| cell.thing == thing)
    }

    /// The cell at `at` and what a finger does there; none beside every control.
    pub(crate) fn hit(&self, at: [f32; 2]) -> Option<(&Cell, Zone)> {
        let cell = self.cells.iter().find(|cell| cell.rect.contains(at))?;
        let zone = cell.zones.iter().find(|zone| zone.rect.contains(at))?;
        Some((cell, *zone))
    }
}

#[cfg(test)]
mod tests;
