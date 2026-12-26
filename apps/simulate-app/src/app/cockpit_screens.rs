//! The mouse and the fingers on the screens of the drawn flight deck.

use winit::event::TouchPhase;

use super::FlightApp;
use super::pointer::PointerDrag;
use crate::avionics_panel::{Finger, FingerPhase};
use crate::cockpit_rig::SightedFinger;

impl FlightApp {
    /// Takes a press of the mouse if a screen under the cursor takes it.
    pub(super) fn screen_pressed(&mut self) -> bool {
        let taken = self.cockpit_in_reach()
            && self.screen_finger(Finger::MOUSE, FingerPhase::Down, self.cursor_px);
        if taken {
            self.hub.drag = Some(PointerDrag::Screen);
        }
        taken
    }

    pub(super) fn screen_dragged(&mut self, to: [f64; 2]) {
        self.screen_finger(Finger::MOUSE, FingerPhase::Move, to);
    }

    pub(super) fn screen_released(&mut self) {
        self.screen_finger(Finger::MOUSE, FingerPhase::Up, self.cursor_px);
    }

    /// Takes a finger that a screen takes, or that was put down on one.
    pub(super) fn screen_touched(&mut self, id: u64, phase: TouchPhase, at_px: [f64; 2]) -> bool {
        let phase = match phase {
            TouchPhase::Started => FingerPhase::Down,
            TouchPhase::Moved => FingerPhase::Move,
            TouchPhase::Ended => FingerPhase::Up,
            TouchPhase::Cancelled => FingerPhase::Cancel,
        };
        let elsewhere = phase == FingerPhase::Down
            && (!self.cockpit_in_reach()
                || !self.touch.is_idle()
                || self.efb_workspace.ad_hoc.pick_mode.is_world_3d()
                || self.cockpit_3d_over_efb(at_px));
        !elsewhere && self.screen_finger(id, phase, at_px)
    }

    fn screen_finger(&mut self, id: u64, phase: FingerPhase, at_px: [f64; 2]) -> bool {
        let sight = self.cockpit_3d_ray(at_px);
        let control_m = sight
            .filter(|_| phase == FingerPhase::Down)
            .and_then(|ray| self.cockpit_3d_control_m(ray));
        let finger = SightedFinger {
            id,
            phase,
            sight,
            control_m,
        };
        self.cockpit_rig
            .as_mut()
            .is_some_and(|rig| rig.touch_screen(&mut self.flight, finger))
    }

    /// Takes every finger off the screens, which ask for nothing then.
    pub(super) fn let_go_of_screens(&mut self) {
        if let Some(rig) = self.cockpit_rig.as_mut() {
            rig.let_go_of_screens(&mut self.flight);
        }
        if self.hub.drag == Some(PointerDrag::Screen) {
            self.hub.drag = None;
        }
    }
}
