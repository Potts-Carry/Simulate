//! The panel of installed avionics among the other views of the cockpit.

use sim_avionics_bay::InstalledAvionics;
use sim_geo::BodyEllipsoid;
use sim_render::OverlayQuad;

use super::CockpitRig;
use crate::avionics_panel::{AvionicsPanel, InstalledPanels, PanelFrame};
use crate::flight::Flight;
use crate::map_rig::MapLibreRig;

impl CockpitRig {
    /// Takes the `panels` of the makers that equip the flight.
    pub(crate) fn install_panels(&mut self, panels: InstalledPanels) {
        self.installed = panels;
    }

    /// The panels, to go on with whether or not one is shown.
    pub(crate) const fn installed_panels(&mut self) -> &mut InstalledPanels {
        &mut self.installed
    }

    /// Whether the instruments are where a panel can take their place.
    fn shows_panels(&self) -> bool {
        self.shows_instruments() && self.panels_apart.is_none()
    }

    fn shown_panel(&self) -> Option<&dyn AvionicsPanel> {
        self.installed.drawn().filter(|_| self.shows_panels())
    }

    /// The panel shown in place of the docked instruments, from the bottom up; nothing when
    /// they are shown themselves.
    pub(super) fn installed_quads(&self) -> Vec<OverlayQuad<'_>> {
        self.shown_panel()
            .map(AvionicsPanel::quads)
            .unwrap_or_default()
    }

    /// Whether a panel is shown in place of the docked instruments.
    #[must_use]
    pub(crate) fn dock_covered(&self) -> bool {
        !self.installed_quads().is_empty()
    }

    /// Whether the docked instruments give way, to a panel in their place or, on `earth`, to
    /// the screens of the flight deck while the crew can fly by them. In the one frame between
    /// those screens and the panel there is neither, rather than instruments of another kind.
    pub(super) fn dock_unseen(&self, earth: bool) -> bool {
        self.dock_covered()
            || (self.shown_panel().is_some() && self.installed.gave_way())
            || (earth
                && self
                    .maps
                    .as_ref()
                    .is_some_and(MapLibreRig::reads_cockpit_screens))
    }

    /// What the pictures on the flight deck of `flight` have to credit, while one is drawn.
    pub(crate) fn screen_credits(&self, flight: &Flight) -> Vec<&str> {
        let maps = self.maps.as_ref();
        let drawn = flight.world().body() == BodyEllipsoid::WGS84
            && maps.is_some_and(MapLibreRig::shows_screen_pictures);
        let panel = self.installed.drawn().filter(|_| drawn);
        panel.map(AvionicsPanel::credits).unwrap_or_default()
    }

    /// Whether such a panel leaves nothing else of the window to see.
    pub(super) fn window_covered(&self) -> bool {
        self.dock_covered() && self.shown_panel().is_some_and(AvionicsPanel::fills_window)
    }

    /// Whether another device shows a panel now.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn panel_shown_elsewhere(&self) -> bool {
        self.installed.shown_elsewhere()
    }

    /// Lets a `hand` work the panel shown and the avionics of the aircraft `flight` flies.
    /// Returns what it returns, or `false` without a panel to work.
    pub(crate) fn work_panel(
        &mut self,
        flight: &mut Flight,
        hand: impl FnOnce(&mut dyn AvionicsPanel, &mut dyn InstalledAvionics) -> bool,
    ) -> bool {
        self.dock_covered() && self.installed.work(flight, hand)
    }

    /// Draws the panel of the aircraft `flight` flies, if it has one and it is shown in the
    /// window or on screens of the flight deck that a camera sees.
    pub(super) fn draw_installed(&mut self, queue: &wgpu::Queue, flight: &Flight) {
        let on_earth = flight.world().body() == BodyEllipsoid::WGS84;
        let (supervisor, profile) = (&self.supervisor, flight.profile());
        let interior = self.show_cockpit_interior;
        let asked = self.maps.as_mut().is_some_and(|maps| {
            if !on_earth {
                maps.lose_cockpit_screens();
            }
            maps.ask_for_screens(supervisor, profile, interior)
        });
        let maps = self.maps.as_ref();
        let after_screens = maps.is_some_and(MapLibreRig::reads_cockpit_screens);
        let screens = maps.filter(|_| on_earth && asked);
        let screens = screens.map(MapLibreRig::screen_places);
        let screens = screens.unwrap_or_default();
        let unseen = !self.shows_panels() && screens.is_empty();
        if flight.avionics().is_some() && unseen {
            return;
        }
        let mut frame = PanelFrame::new(&self.device, queue, self.surface_size)
            .with_insets(self.safe_area)
            .with_cockpit_screens(screens);
        if let Some(maps) = maps {
            frame = frame.with_maps(maps.runtime(), maps.offline_dem_zoom());
        }
        self.installed.draw(flight, &frame, after_screens);
    }
}
