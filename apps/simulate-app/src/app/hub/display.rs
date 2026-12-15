//! Flight tab display settings and last interactive presentation readouts.

use super::FlightApp;
use crate::cockpit_rig::Performance;
use crate::esc_menu::view::CockpitOption;

impl FlightApp {
    /// Apply the selected Flight tab toggle without changing simulation time.
    pub(super) fn toggle_cockpit(&mut self, option: CockpitOption) {
        match (option, self.cockpit_rig.as_mut()) {
            (CockpitOption::AdaptiveScenery, _) => {
                self.hub.presentation.adaptive = !self.hub.presentation.adaptive;
                return;
            }
            (CockpitOption::PerformanceOverlay, _) => {
                self.hub.presentation.overlay = !self.hub.presentation.overlay;
                return;
            }
            (CockpitOption::Glance, _) => {
                self.touch.toggle_glance();
                self.look.reset();
                return;
            }
            (_, None) => return,
            (CockpitOption::Cabin, Some(rig)) => {
                rig.toggle_cockpit_interior();
                return;
            }
            (CockpitOption::Pfd, Some(rig)) => rig.toggle_pfd(),
            (CockpitOption::Hsi, Some(rig)) => rig.toggle_hsi(),
            (CockpitOption::Hud, Some(rig)) => rig.toggle_conformal_hud(),
        };
        self.sync_hub_layout();
    }

    /// Last interactive measurements for the paused Earth flight.
    pub(super) fn window_report(&self) -> Option<Performance> {
        if self.flight.in_space() || self.flight.world().body() != sim_geo::BodyEllipsoid::WGS84 {
            return None;
        }
        self.cockpit_rig.as_ref()?.performance()
    }

    /// Simulation time of the most recently rendered optical exposure.
    pub(super) fn last_optical_seconds(&self) -> Option<f64> {
        let stamp = self.cockpit_rig.as_ref()?.maps()?.last_sensor_stamp()?;
        Some(
            stamp
                .instant
                .duration_since(sim_core::SimInstant::START)
                .as_seconds(),
        )
    }
}
