//! The page as a person has it before them: what is open, how far it is scrolled, which
//! fingers are on it and what it last answered.

mod fingers;
mod works;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use sim_aircraft_systems::{Checklist, ControlId, Positions};
use sim_core::{CrewAction, SimInstant};

use crate::drawing::{Drawing, Rect};
use crate::frame::{Frame, Rail, TAB};
use crate::layout::{Act, PanelLayout};
use crate::paint::{self, Chrome, Marked, Pen};
use crate::pane::Pane;
use crate::runner::ChecklistRunner;
use crate::scale::Scale;
use crate::view::{CockpitView, Thing};
use fingers::Grip;

/// How far one row of the wheel scrolls, millimetres.
const WHEEL_ROW: f32 = 6.0;

/// What a finger, or a mouse button, just did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// It went down.
    Down,
    /// It moved while it was down.
    Move,
    /// It was lifted.
    Up,
    /// It was taken away by the system: it did not mean to end here.
    Cancel,
}

/// One finger on the page. The mouse with its button down is one as well.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageFinger {
    /// Which finger; the same from the moment it goes down until it is lifted.
    pub id: u64,
    /// What it did.
    pub phase: Phase,
    /// Where, pixels from the top left corner of the surface.
    pub at: [f32; 2],
}

/// What came of a finger.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PageAnswer {
    /// What the crew does by it, to be submitted to the aircraft in this order. Everything
    /// here was allowed by the cockpit's rules; what they refuse is on the page and not
    /// here.
    pub actions: Vec<CrewAction>,
    /// The page is to be closed.
    pub closes: bool,
}

/// The surface a page is drawn on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    /// Width and height, pixels.
    pub size: [f32; 2],
    /// How large its pixels are.
    pub scale: Scale,
    /// What of it something else covers at the left, the top, the right and the bottom,
    /// pixels.
    pub insets: [f32; 4],
}

/// The flat page of one aircraft's cockpit.
///
/// Its owner gives it the cockpit as it is ([`CockpitView`]) with every call, draws what
/// [`draw`](Self::draw) returns, hands it the fingers and the wheel, and submits what
/// [`finger`](Self::finger) returns. The page keeps nothing of the aircraft: it can be
/// thrown away at any moment, once its hands are taken off ([`let_go`](Self::let_go)).
#[derive(Debug, Clone)]
pub struct CockpitPage {
    surface: Surface,
    /// The number of the open panel.
    open: usize,
    /// How far the sheet of each panel that was scrolled is scrolled, millimetres.
    sheets: BTreeMap<usize, f32>,
    tabs: f32,
    pane: f32,
    lists_shown: bool,
    runner: ChecklistRunner,
    fingers: BTreeMap<u64, Grip>,
    /// Controls whose guard, one with a spring, was opened on the page and is held open.
    held_open: BTreeSet<ControlId>,
    /// Where the controls will stand once the aircraft has carried out what was asked at
    /// this instant, before it has.
    ahead: Option<(SimInstant, Positions)>,
    /// What the page last answered, and whether it says that something was refused.
    answer: Option<(String, bool)>,
}

/// The open sheet as it lies on the page.
struct OnPage {
    layout: PanelLayout,
    rail: Option<Rail>,
    /// Where the corner of the sheet lies on the page.
    origin: [f32; 2],
    scroll: f32,
}

impl OnPage {
    /// The share of the track at which the thumb begins and ends.
    fn thumb(&self, seen: f32) -> [f32; 2] {
        let whole = self.layout.height.max(1.0);
        [self.scroll / whole, ((self.scroll + seen) / whole).min(1.0)]
    }
}

impl CockpitPage {
    /// The page of an aircraft with the checklists `lists`, on a surface of `size` pixels.
    #[must_use]
    pub fn new(lists: Arc<[Checklist]>, size: [f32; 2], scale: Scale) -> Self {
        Self {
            surface: Surface {
                size,
                scale,
                insets: [0.0; 4],
            },
            open: 0,
            sheets: BTreeMap::new(),
            tabs: 0.0,
            pane: 0.0,
            lists_shown: !lists.is_empty(),
            runner: ChecklistRunner::new(lists),
            fingers: BTreeMap::new(),
            held_open: BTreeSet::new(),
            ahead: None,
            answer: None,
        }
    }

    /// Fits the page to a surface of `size` pixels, of which the system covers `insets` at
    /// the left, the top, the right and the bottom.
    pub fn resize(&mut self, size: [f32; 2], scale: Scale, insets: [f32; 4]) {
        self.surface = Surface {
            size,
            scale,
            insets,
        };
    }

    /// The checklists as they are run on the page.
    #[must_use]
    pub fn runner(&self) -> &ChecklistRunner {
        &self.runner
    }

    /// Opens the checklist of the number `list` and shows the checklists. `false` when there
    /// is none.
    pub fn open_list(&mut self, list: usize) -> bool {
        let opened = self.runner.open(list);
        if opened {
            self.lists_shown = true;
            self.pane = 0.0;
        }
        opened
    }

    /// The number of the open panel.
    #[must_use]
    pub fn open_panel(&self) -> usize {
        self.open
    }

    /// What the page last answered, and whether it says that something was refused.
    #[must_use]
    pub fn answer(&self) -> Option<(&str, bool)> {
        let (answer, refused) = self.answer.as_ref()?;
        Some((answer, *refused))
    }

    fn frame(&self) -> Frame {
        let Surface {
            size,
            scale,
            insets,
        } = self.surface;
        let has_lists = !self.runner.lists().is_empty();
        Frame::new(
            size.map(|px| scale.mm(px)),
            insets.map(|px| scale.mm(px)),
            has_lists,
            self.lists_shown,
        )
    }

    /// The sheet of the open panel: as wide as the page has room for, and narrower by a rail
    /// when it is higher than what is seen of it.
    fn sheet(&self, view: &CockpitView<'_>, frame: &Frame) -> OnPage {
        let whole = PanelLayout::new(view.cockpit, self.open, frame.sheet.w);
        let beside = frame.beside_rail().filter(|_| whole.height > frame.sheet.h);
        let layout = match beside {
            Some(width) => PanelLayout::new(view.cockpit, self.open, width),
            None => whole,
        };
        let most = (layout.height - frame.sheet.h).max(0.0);
        let scroll = self.sheets.get(&self.open).copied().unwrap_or(0.0);
        let scroll = scroll.clamp(0.0, most);
        OnPage {
            layout,
            rail: beside.map(|_| frame.rail()),
            origin: [frame.sheet.x, frame.sheet.y - scroll],
            scroll,
        }
    }

    fn pane(&self, view: &CockpitView<'_>, frame: &Frame) -> Option<Pane> {
        frame.pane.map(|rect| Pane::new(&self.runner, view, rect))
    }

    /// Goes on with the open checklist as `view` shows the cockpit at `now`, and keeps its
    /// present item in sight. To be called once after every step of the flight, or in every
    /// frame.
    ///
    /// Until `now` changes, what was asked of the aircraft is not carried out yet. The page
    /// shows the controls as they will stand by then, so that a person can set up a cockpit
    /// while the simulation is held.
    pub fn update(&mut self, view: &CockpitView<'_>, now: SimInstant) {
        self.ahead = self.ahead.take().filter(|(asked, _)| *asked == now);
        if self.go_on(view, now) > 0 {
            self.see_present(view);
        }
    }

    /// Goes on with the open checklist, and returns how many of its items that finished.
    fn go_on(&mut self, view: &CockpitView<'_>, now: SimInstant) -> usize {
        let positions = self.ahead(view, now);
        let seen = CockpitView {
            positions: &positions,
            ..*view
        };
        self.runner.update(&seen, now)
    }

    /// `view` with the controls as they will stand once what was asked is carried out.
    fn foreseen<'a>(&'a self, view: &CockpitView<'a>) -> CockpitView<'a> {
        CockpitView {
            positions: self
                .ahead
                .as_ref()
                .map_or(view.positions, |(_, positions)| positions),
            ..*view
        }
    }

    /// Scrolls the checklist so that its present item is seen, or its end once it is
    /// finished.
    fn see_present(&mut self, view: &CockpitView<'_>) {
        let frame = self.frame();
        let Some(pane) = self.pane(view, &frame) else {
            return;
        };
        let most = (pane.height - pane.view.h).max(0.0);
        let present = self.runner.present().and_then(|item| pane.row_of(item));
        self.pane = match present {
            // The row before stays in sight as well: it was just done.
            Some(row) => (row.y - row.h).clamp(0.0, most),
            None => most,
        };
    }

    /// What the present item of the open checklist is about.
    fn pointed(&self, view: &CockpitView<'_>) -> Vec<Thing> {
        let list = self.runner.open_list();
        let present = self.runner.present();
        list.zip(present)
            .and_then(|(list, item)| list.items.get(item))
            .map(|item| view.pointed_at(item))
            .unwrap_or_default()
    }

    /// Opens the panel `thing` is on and scrolls it into sight.
    pub fn show(&mut self, view: &CockpitView<'_>, thing: Thing) -> Vec<CrewAction> {
        let mut actions = Vec::new();
        if thing.panel() != self.open {
            actions = self.lift_from_sheet(view);
            self.open = thing.panel();
        }
        let frame = self.frame();
        let sheet = self.sheet(view, &frame);
        if let Some(cell) = sheet.layout.place(thing) {
            let seen = sheet.scroll <= cell.y && cell.bottom() <= sheet.scroll + frame.sheet.h;
            if !seen {
                let middle = cell.y - (frame.sheet.h - cell.h) / 2.0;
                self.sheets.insert(self.open, middle.max(0.0));
            }
        }
        let tab = TAB * self.open as f32;
        if tab < self.tabs {
            self.tabs = tab;
        } else if tab + TAB > self.tabs + frame.tabs.h {
            self.tabs = tab + TAB - frame.tabs.h;
        }
        actions
    }

    /// The wheel was turned by `rows`, downwards positive, with the pointer at `at`. It
    /// scrolls what is under the pointer and never works a control: a sheet that scrolls
    /// would otherwise turn whatever comes to lie under the pointer.
    pub fn wheel(&mut self, view: &CockpitView<'_>, at: [f32; 2], rows: f32) {
        let frame = self.frame();
        let at = at.map(|px| self.surface.scale.mm(px));
        let far = rows * WHEEL_ROW;
        if frame.tabs.contains(at) {
            self.scroll_tabs(view, &frame, far);
        } else if frame.pane.is_some_and(|pane| pane.contains(at)) {
            self.scroll_pane(view, &frame, far);
        } else if frame.sheet.contains(at) {
            self.scroll_sheet(view, &frame, far);
        }
    }

    fn scroll_tabs(&mut self, view: &CockpitView<'_>, frame: &Frame, far: f32) {
        let most = TAB * view.cockpit.panels.len() as f32 - frame.tabs.h;
        self.tabs = (self.tabs + far).clamp(0.0, most.max(0.0));
    }

    fn scroll_pane(&mut self, view: &CockpitView<'_>, frame: &Frame, far: f32) {
        if let Some(pane) = self.pane(view, frame) {
            let most = (pane.height - pane.view.h).max(0.0);
            self.pane = (self.pane.min(most) + far).clamp(0.0, most);
        }
    }

    fn scroll_sheet(&mut self, view: &CockpitView<'_>, frame: &Frame, far: f32) {
        let sheet = self.sheet(view, frame);
        let most = (sheet.layout.height - frame.sheet.h).max(0.0);
        self.sheets
            .insert(self.open, (sheet.scroll + far).clamp(0.0, most));
    }

    /// `rect` of the open sheet in pixels of the surface, as far as it is seen.
    fn seen(&self, frame: &Frame, sheet: &OnPage, rect: Rect) -> Option<Rect> {
        let [x, y] = sheet.origin;
        let rect = rect.moved(x, y);
        let top = rect.y.max(frame.sheet.y);
        let bottom = rect.bottom().min(frame.sheet.bottom());
        let px = |mm: f32| self.surface.scale.px(mm);
        (top < bottom).then(|| Rect::new(px(rect.x), px(top), px(rect.w), px(bottom - top)))
    }

    /// Where on the surface the cell of `thing` is, pixels; none when its panel is not open
    /// or it is scrolled out of sight.
    #[must_use]
    pub fn place_of(&self, view: &CockpitView<'_>, thing: Thing) -> Option<Rect> {
        let frame = self.frame();
        let sheet = self.sheet(view, &frame);
        self.seen(&frame, &sheet, sheet.layout.place(thing)?)
    }

    /// The rectangles on the surface in which a finger works `thing`, pixels, as far as they
    /// are seen: the guard first, where there is one, and then the places in their order,
    /// or down and up.
    #[must_use]
    pub fn targets_of(&self, view: &CockpitView<'_>, thing: Thing) -> Vec<Rect> {
        let frame = self.frame();
        let sheet = self.sheet(view, &frame);
        let targets = sheet.layout.targets(thing).into_iter();
        targets
            .filter_map(|rect| self.seen(&frame, &sheet, rect))
            .collect()
    }

    /// The controls that a finger is on, the guards left out.
    fn touched(&self) -> BTreeSet<ControlId> {
        let holds = self.fingers.values().filter_map(|grip| match grip {
            Grip::Control(hold) if hold.act != Act::Guard => Some(hold.control),
            _ => None,
        });
        holds.collect()
    }

    /// The picture of the page, after an [`update`](Self::update) with the same `view`. The
    /// same page with the same `view` is always the same picture.
    #[must_use]
    pub fn draw(&self, view: &CockpitView<'_>) -> Drawing {
        let view = &self.foreseen(view);
        let frame = self.frame();
        let sheet = self.sheet(view, &frame);
        let pane = self.pane(view, &frame);
        let pointed = self.pointed(view);
        let scale = self.surface.scale;
        let titles: Vec<&str> = view
            .cockpit
            .panels
            .iter()
            .map(|panel| panel.title.as_str())
            .collect();

        let mut around = Pen::new(scale, frame.page);
        let shown = Chrome {
            frame: &frame,
            title: titles.get(self.open).copied().unwrap_or_default(),
            answer: self.answer(),
            rail: sheet.rail.map(|rail| (rail, sheet.thumb(frame.sheet.h))),
            lists_shown: self.lists_shown,
        };
        paint::chrome(&mut around, &shown);
        if let Some(pane) = &pane {
            paint::pane(&mut around, pane);
        }

        let mut tabs = Pen::new(scale, frame.tabs);
        let panels: Vec<usize> = pointed.iter().map(|thing| thing.panel()).collect();
        paint::tabs(
            &mut tabs,
            frame.tabs,
            (&titles, self.open),
            &panels,
            self.tabs,
        );

        let mut cells = Pen::new(scale, frame.sheet);
        self.draw_cells(&mut cells, view, &sheet, &pointed);
        if sheet.rail.is_none() {
            paint::more(&mut cells, frame.sheet, sheet.scroll, sheet.layout.height);
        }

        let mut sheets = vec![around.done(), tabs.done(), cells.done()];
        if let Some(pane) = &pane {
            let mut rows = Pen::new(scale, pane.view);
            let most = (pane.height - pane.view.h).max(0.0);
            paint::rows(&mut rows, pane, self.pane.min(most));
            sheets.push(rows.done());
        }
        Drawing {
            size: self.surface.size,
            sheets,
        }
    }

    fn draw_cells(&self, pen: &mut Pen, view: &CockpitView<'_>, sheet: &OnPage, pointed: &[Thing]) {
        let touched = self.touched();
        pen.from(sheet.origin);
        for cell in &sheet.layout.cells {
            if !pen.sees(cell.rect) {
                continue;
            }
            let is_pointed = pointed.contains(&cell.thing);
            match cell.thing {
                Thing::Control(id) => {
                    if let Some(found) = view.control(id) {
                        let marked = Marked {
                            pointed: is_pointed,
                            touched: touched.contains(&id),
                        };
                        paint::control(pen, view, cell, found, marked);
                    }
                }
                Thing::Indicator { panel, at } => {
                    if let Some(found) = view.indicator(panel, at) {
                        paint::indicator(pen, view, cell, found, is_pointed);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
