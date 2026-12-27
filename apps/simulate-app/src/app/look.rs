//! Turning the pilot's head: the key that goes through the views of the cockpit, and the
//! mouse with the middle button, or the right one where it holds no guard.

use sim_scenario::OperatorViewportMode;
use tracing::info;

use super::FlightApp;
use super::pointer::PointerDrag;
use super::touch::look_delta_rad;
use crate::camera_view::{LookOffset, RestingView};

impl FlightApp {
    /// Where the head turns to in `mode` with the stick released. The view through the HUD
    /// stays on it.
    pub(super) fn resting_look(&self, mode: OperatorViewportMode) -> LookOffset {
        if mode == OperatorViewportMode::Cockpit {
            self.touch.resting.look(self.flight.panel_look())
        } else {
            LookOffset::default()
        }
    }

    /// Gives the aircraft that flies now the view it was left with, and keeps a new one once
    /// the mouse lets go of it.
    pub(super) fn keep_resting_look(&mut self) {
        let vehicle = self.flight.free_vehicle();
        let aircraft = vehicle.and_then(|vehicle| self.flight.vehicle_aircraft_id(vehicle));
        if let Some(aircraft) = aircraft
            && !matches!(self.hub.drag, Some(PointerDrag::Look { .. }))
        {
            let touch = &mut self.touch;
            touch.kept.follow(aircraft, &mut touch.resting);
        }
    }

    /// Back to the view a flight starts with.
    pub(super) fn reset_look(&mut self) {
        self.look.reset();
        self.touch.resting = RestingView::Ahead;
        self.touch.clear_manual_look();
    }

    /// Goes on to the next view of the cockpit.
    pub(super) fn cycle_cockpit_look(&mut self) {
        if self.view_and_time_scale().0 != OperatorViewportMode::Cockpit {
            return;
        }
        self.touch.resting = self.touch.resting.next(self.flight.panel_look());
        self.touch.clear_manual_look();
        info!(view = ?self.touch.resting, "turned to the next cockpit view");
    }

    /// Takes hold of the view with the mouse, unless something else is under it.
    pub(super) fn look_pressed(&mut self) {
        let covered = self.esc_menu.is_open()
            || self.warmup.is_holding()
            || self.cockpit_page.is_open()
            || self.cockpit_3d_over_efb(self.cursor_px);
        if self.hub.drag.is_none() && !covered {
            let last = self.cursor_px;
            self.hub.drag = Some(PointerDrag::Look { last });
        }
    }

    /// Turns the view with the mouse, and leaves it there.
    pub(super) fn look_dragged(&mut self, last: [f64; 2], to: [f64; 2]) {
        let moved = [to[0] - last[0], to[1] - last[1]];
        let [dyaw, dpitch] = look_delta_rad(moved, self.surface_size());
        self.touch.clear_manual_look();
        self.look.nudge(dyaw, dpitch);
        if self.view_and_time_scale().0 == OperatorViewportMode::Cockpit {
            self.touch.resting = RestingView::Turned(self.look);
        }
    }

    /// Lets go of the view.
    pub(super) fn look_released(&mut self) {
        if matches!(self.hub.drag, Some(PointerDrag::Look { .. })) {
            self.hub.drag = None;
        }
    }
}
