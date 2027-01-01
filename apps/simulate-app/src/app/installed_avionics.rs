//! Installed avionics in the window: the pointer, the fingers and the wheel on their panel,
//! and their frame among the others.

use winit::event::TouchPhase;

use super::FlightApp;
use super::pointer::PointerDrag;
use crate::avionics_panel::{Finger, FingerPhase};
use crate::keyboard::CockpitAction;
use crate::panel_desk;

impl FlightApp {
    /// Takes a press of the mouse if it is on the panel.
    pub(super) fn panel_pressed(&mut self) -> bool {
        let taken = self.panel_finger(Finger::MOUSE, FingerPhase::Down, self.cursor_px);
        if taken {
            self.hub.drag = Some(PointerDrag::Panel);
        }
        taken
    }

    pub(super) fn panel_dragged(&mut self, to: [f64; 2]) {
        self.panel_finger(Finger::MOUSE, FingerPhase::Move, to);
    }

    pub(super) fn panel_released(&mut self) {
        self.panel_finger(Finger::MOUSE, FingerPhase::Up, self.cursor_px);
    }

    /// Takes a finger if it is on the panel, or was put down there.
    pub(super) fn panel_touched(&mut self, id: u64, phase: TouchPhase, at_px: [f64; 2]) -> bool {
        let phase = match phase {
            TouchPhase::Started => FingerPhase::Down,
            TouchPhase::Moved => FingerPhase::Move,
            TouchPhase::Ended => FingerPhase::Up,
            TouchPhase::Cancelled => FingerPhase::Cancel,
        };
        let under_something = phase == FingerPhase::Down
            && (self.esc_menu.is_open()
                || self
                    .efb_chrome()
                    .is_some_and(|chrome| chrome.hit(at_px, self.surface_size()).is_some()));
        !under_something && self.panel_finger(id, phase, at_px)
    }

    fn panel_finger(&mut self, id: u64, phase: FingerPhase, at_px: [f64; 2]) -> bool {
        let finger = Finger { id, phase, at_px };
        self.cockpit_rig.as_mut().is_some_and(|rig| {
            rig.work_panel(&mut self.flight, |panel, avionics| {
                panel.touch(avionics, finger)
            })
        })
    }

    /// Turns the knob under the cursor by the mouse wheel. Returns whether the cursor is on
    /// the panel.
    pub(super) fn panel_wheel(&mut self, rows: f64) -> bool {
        let at_px = self.cursor_px;
        self.cockpit_rig.as_mut().is_some_and(|rig| {
            rig.work_panel(&mut self.flight, |panel, avionics| {
                panel.turn(avionics, at_px, -rows)
            })
        })
    }

    /// Does what a key of the keyboard stands for on the avionics. Returns whether nothing
    /// else is to be done for it.
    pub(super) fn panel_key(&mut self, action: CockpitAction) -> bool {
        self.desk
            .press_key(action, &mut self.flight, self.cockpit_rig.as_mut())
    }

    /// Hands the tablet's autopilot over to the avionics'.
    pub(super) fn hand_autopilot_over(&mut self) {
        self.flight.light_sky_at(self.sky.chosen_utc());
        let tablet = (&mut self.efb_workspace, &self.catalog);
        if self.desk.hand_autopilot_over(&mut self.flight, tablet) {
            self.sync_efb_route_to_rig();
        }
    }

    /// Shows the tablet's route flown to the point the avionics fly to.
    pub(super) fn follow_active_point(&mut self) {
        panel_desk::follow_active_point(&self.flight, &mut self.efb_workspace);
    }

    /// Everything that passes between the avionics and the rest of the app in one frame.
    pub(super) fn step_installed_avionics(&mut self) {
        let tablet = (&mut self.efb_workspace, &self.catalog);
        let rig = self.cockpit_rig.as_mut();
        if self.desk.step(&mut self.flight, rig, tablet) {
            self.sync_efb_route_to_rig();
        }
    }

    /// Takes the power from the avionics as the app closes.
    pub(super) fn switch_avionics_off(&mut self) {
        self.desk
            .switch_off(&mut self.flight, self.cockpit_rig.as_mut());
    }

    /// Whether another device shows the panel now.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn panel_shown_elsewhere(&self) -> bool {
        self.cockpit_rig
            .as_ref()
            .is_some_and(crate::cockpit_rig::CockpitRig::panel_shown_elsewhere)
    }
}
