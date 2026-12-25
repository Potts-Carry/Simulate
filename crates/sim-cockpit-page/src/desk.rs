//! The page as a window has it: opened and closed by a key, fitted to the window in every
//! frame, and begun anew with every flight.

use std::sync::Arc;

use sim_aircraft_systems::Checklist;
use sim_core::{CrewAction, SimInstant};

use crate::drawing::Drawing;
use crate::page::{CockpitPage, PageFinger, Surface};
use crate::view::CockpitView;

/// The cockpit of the flight that a window shows, at one instant.
#[derive(Debug, Clone, Copy)]
pub struct Flown<'a> {
    /// The number of the flight: another number is another flight, whose page begins anew.
    pub flight: u64,
    /// The cockpit as it is.
    pub view: CockpitView<'a>,
    /// The checklists of the aircraft.
    pub lists: &'a Arc<[Checklist]>,
    /// The instant.
    pub now: SimInstant,
}

/// The page of the aircraft flown, open or closed.
///
/// Its owner calls [`step`](Self::step) once in every frame, before it
/// [`draw`](Self::draw)s, and submits the actions that the other calls return to the
/// aircraft, in their order. An aircraft without systems has no [`Flown`] and no page:
/// nothing opens it, and a page that was open is gone. A closed page keeps its place, and
/// its checklists go on.
#[derive(Debug, Clone, Default)]
pub struct PageDesk {
    /// Kept from the first opening in a flight to the flight's end.
    page: Option<CockpitPage>,
    flight: u64,
    open: bool,
}

impl PageDesk {
    /// Whether the page is open.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// The page, once it was opened in this flight.
    #[must_use]
    pub const fn page(&self) -> Option<&CockpitPage> {
        self.page.as_ref()
    }

    /// Opens the page if it is closed and closes it if it is open. An aircraft without
    /// systems opens nothing.
    pub fn toggle(&mut self, flown: Option<&Flown<'_>>) -> Vec<CrewAction> {
        if self.open {
            self.close(flown)
        } else {
            self.open = flown.is_some();
            Vec::new()
        }
    }

    /// Closes the page and takes every hand off it.
    pub fn close(&mut self, flown: Option<&Flown<'_>>) -> Vec<CrewAction> {
        self.open = false;
        self.let_go(flown)
    }

    /// Takes every hand off the page, and leaves it as it is. For when the window loses its
    /// focus or something covers the page.
    pub fn let_go(&mut self, flown: Option<&Flown<'_>>) -> Vec<CrewAction> {
        let page = self.page_of(flown);
        page.map(|(page, flown)| page.let_go(&flown.view))
            .unwrap_or_default()
    }

    /// Goes on by a frame: fits the page to `surface`, begins it anew when another flight
    /// has begun, and has its checklists see the cockpit.
    pub fn step(&mut self, flown: Option<&Flown<'_>>, surface: Surface) {
        let Some(flown) = flown else {
            *self = Self::default();
            return;
        };
        if self.flight != flown.flight {
            self.page = None;
            self.flight = flown.flight;
        }
        if self.page.is_none() && self.open {
            let lists = Arc::clone(flown.lists);
            self.page = Some(CockpitPage::new(lists, surface.size, surface.scale));
        }
        if let Some(page) = &mut self.page {
            page.resize(surface.size, surface.scale, surface.insets);
            page.update(&flown.view, flown.now);
        }
    }

    /// Takes what a finger did on the open page. The key that closes the page closes it.
    pub fn finger(&mut self, flown: Option<&Flown<'_>>, finger: PageFinger) -> Vec<CrewAction> {
        if !self.open {
            return Vec::new();
        }
        let Some((page, flown)) = self.page_of(flown) else {
            return Vec::new();
        };
        let answer = page.finger(&flown.view, flown.now, finger);
        self.open = !answer.closes;
        answer.actions
    }

    /// Takes the wheel, turned by `rows` downwards with the pointer at the pixel `at`.
    pub fn wheel(&mut self, flown: Option<&Flown<'_>>, at: [f32; 2], rows: f32) {
        if self.open
            && let Some((page, flown)) = self.page_of(flown)
        {
            page.wheel(&flown.view, at, rows);
        }
    }

    /// The picture of the open page; none while it is closed.
    #[must_use]
    pub fn draw(&self, flown: Option<&Flown<'_>>) -> Option<Drawing> {
        let flown = flown.filter(|flown| self.open && flown.flight == self.flight)?;
        Some(self.page.as_ref()?.draw(&flown.view))
    }

    /// The page with the flight it is of. A page of a flight that has ended is not worked:
    /// its cockpit may be another one.
    fn page_of<'p, 'f, 'v>(
        &'p mut self,
        flown: Option<&'f Flown<'v>>,
    ) -> Option<(&'p mut CockpitPage, &'f Flown<'v>)> {
        let flown = flown.filter(|flown| flown.flight == self.flight)?;
        Some((self.page.as_mut()?, flown))
    }
}

#[cfg(test)]
mod tests;
