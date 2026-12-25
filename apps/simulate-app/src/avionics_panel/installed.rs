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
}

impl InstalledPanels {
    pub(crate) fn new(panels: Panels) -> Self {
        Self {
            panels,
            drawn: None,
        }
    }

    /// The panel of the aircraft last drawn.
    pub(crate) fn drawn(&self) -> Option<&dyn AvionicsPanel> {
        Some(self.panels.get(self.drawn?)?.as_ref())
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

    /// Draws the panel of the aircraft `flight` flies, if it has one.
    pub(crate) fn draw(&mut self, flight: &Flight, frame: &PanelFrame<'_>) {
        self.drawn = flight.avionics_id().map(|id| id.maker);
        let panel = self.drawn.and_then(|maker| self.panels.get_mut(maker));
        if let (Some(panel), Some(avionics)) = (panel, flight.avionics()) {
            panel.draw(avionics, frame);
        }
    }
}
