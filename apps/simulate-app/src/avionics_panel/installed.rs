//! The panels of all makers, and the one of the aircraft flown.

use sim_avionics_bay::InstalledAvionics;

use super::{AvionicsPanel, PanelFrame, Unit};
use crate::equipment::Panels;
use crate::flight::Flight;
use crate::map_rig::HandedScreens;

/// One panel for every maker, in the makers' order.
#[derive(Default)]
pub(crate) struct InstalledPanels {
    panels: Panels,
    /// The one of the aircraft last drawn, if it has avionics.
    drawn: Option<usize>,
    /// Whether the crew flew by the screens of the flight deck just before it was last drawn.
    after_screens: bool,
    /// Whether it took the place of the dock when the crew last had no such screen in view,
    /// nor would have had one with the head straight ahead.
    covers: bool,
}

impl InstalledPanels {
    pub(crate) fn new(panels: Panels) -> Self {
        Self {
            panels,
            ..Self::default()
        }
    }

    /// The panel of the aircraft last drawn.
    pub(crate) fn drawn(&self) -> Option<&dyn AvionicsPanel> {
        Some(self.panels.get(self.drawn?)?.as_ref())
    }

    /// Whether the panel last drawn may have left the window to screens that the crew flew by
    /// just before. It cannot know yet if they are out of view, and comes back a frame later.
    pub(crate) const fn gave_way(&self) -> bool {
        self.after_screens && self.covers
    }

    /// What the panel last drawn has for the screens of the flight deck.
    pub(crate) fn cockpit_screens(&self, flight: &Flight) -> HandedScreens<'_> {
        let panel = self.drawn().zip(flight.avionics_id());
        panel.map_or_else(HandedScreens::default, |(panel, id)| HandedScreens {
            unit: id.number,
            screens: panel.cockpit_screens(),
        })
    }

    /// Whether another device shows one of them now.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn shown_elsewhere(&self) -> bool {
        self.panels.iter().any(|panel| panel.shown_elsewhere())
    }

    pub(crate) fn drop_maps(&mut self) {
        for panel in &mut self.panels {
            panel.drop_maps();
        }
    }

    /// Has every panel go on by one frame, the one of the aircraft `flight` flies with its
    /// avionics.
    pub(crate) fn attend(&mut self, flight: &mut Flight) {
        let id = flight.avionics_id();
        for (maker, panel) in self.panels.iter_mut().enumerate() {
            let unit = id
                .filter(|id| id.maker == maker)
                .and_then(|id| Some((id.number, flight.avionics_mut()?)));
            panel.attend(unit.map(|(number, avionics)| Unit { number, avionics }));
        }
    }

    /// Lets a `hand` work the panel of the aircraft `flight` flies, if that is the one drawn.
    /// Returns what it returns, or `false` without a panel to work.
    pub(crate) fn work(
        &mut self,
        flight: &mut Flight,
        hand: impl FnOnce(&mut dyn AvionicsPanel, &mut dyn InstalledAvionics) -> bool,
    ) -> bool {
        let maker = flight.avionics_id().map(|id| id.maker);
        let maker = maker.filter(|maker| self.drawn == Some(*maker));
        let panel = maker.and_then(|maker| self.panels.get_mut(maker));
        match (panel, flight.avionics_mut()) {
            (Some(panel), Some(avionics)) => hand(panel.as_mut(), avionics),
            _ => false,
        }
    }

    /// The panel of the aircraft `flight` flies, drawn or not.
    pub(crate) fn of(&mut self, flight: &Flight) -> Option<&mut dyn AvionicsPanel> {
        let panel = self.panels.get_mut(flight.avionics_id()?.maker)?;
        Some(panel.as_mut())
    }

    /// Draws the panel of the aircraft `flight` flies, if it has one, in a frame
    /// `after_screens` that the crew flew by.
    pub(crate) fn draw(&mut self, flight: &Flight, frame: &PanelFrame<'_>, after_screens: bool) {
        let maker = flight.avionics_id().map(|id| id.maker);
        self.covers &= self.drawn == maker;
        self.drawn = maker;
        self.after_screens = after_screens;
        let panel = self.drawn.and_then(|maker| self.panels.get_mut(maker));
        if let (Some(panel), Some(avionics)) = (panel, flight.avionics()) {
            panel.draw(avionics, frame);
            let places = frame.cockpit_screens();
            let mut places = places.iter();
            if !places.any(|place| place.in_view || place.in_view_ahead) {
                self.covers = !panel.quads().is_empty();
            }
        }
    }
}
