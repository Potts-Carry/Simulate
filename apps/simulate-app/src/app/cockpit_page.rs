//! The flat page of the cockpit in the window: the key and the menu's button that open and
//! close it, the mouse, the fingers and the wheel on it, and its place over the view.
//!
//! What the page is and does is in `sim-cockpit-page`. An aircraft without systems has no
//! such page, and nothing here does anything then.

use sim_cockpit_page::{Drawing, PageFinger, Phase, Scale, Surface};
use sim_core::CrewAction;
use tracing::{debug, info};
use winit::event::TouchPhase;

use super::FlightApp;
use super::pointer::PointerDrag;
use super::surface_scale::capped_surface_size;
use crate::avionics_panel::Finger;
use crate::cockpit_rig::SafeAreaInsets;
use crate::esc_menu::attribution_bottom_px;

/// What the row of buttons that a handheld browser lays over the head of the window takes
/// of it, logical pixels.
#[cfg(target_arch = "wasm32")]
const TOUCH_BUTTONS_PX: f64 = 56.0;

impl FlightApp {
    /// Whether the page is what the window shows: it is open, and neither the hub nor the
    /// card of the loading scenery is over it.
    pub(super) const fn cockpit_page_in_sight(&self) -> bool {
        self.cockpit_page.is_open() && !self.esc_menu.is_open() && !self.warmup.is_holding()
    }

    /// Whether the page is open; `None` in an aircraft that has none.
    pub(super) fn cockpit_page_open(&self) -> Option<bool> {
        self.flight.cockpit_flown()?;
        Some(self.cockpit_page.is_open())
    }

    /// Opens or closes the page. Whatever the mouse or a finger was doing ends with it.
    pub(super) fn toggle_cockpit_page(&mut self) {
        let was_open = self.cockpit_page.is_open();
        let flown = self.flight.cockpit_flown();
        let actions = self.cockpit_page.toggle(flown.as_ref());
        self.work_cockpit(actions);
        let open = self.cockpit_page.is_open();
        if open == was_open {
            return;
        }
        self.cancel_cockpit_3d();
        if matches!(self.hub.drag.take(), Some(PointerDrag::Panel)) {
            self.panel_released();
        }
        self.touch.cancel_active();
        if !open {
            self.flight.take_hands_off();
        }
        info!(open, "toggled the flat page of the cockpit");
    }

    /// Takes every hand off the cockpit: off the parts of the 3D cockpit, off the page, and
    /// off whatever else holds a control. For when the window loses its focus or the hub opens.
    pub(super) fn take_hands_off(&mut self) {
        self.cancel_cockpit_3d();
        let flown = self.flight.cockpit_flown();
        let actions = self.cockpit_page.let_go(flown.as_ref());
        self.work_cockpit(actions);
        self.flight.take_hands_off();
    }

    /// Submits what the crew does to the aircraft, in its order.
    fn work_cockpit(&mut self, actions: Vec<CrewAction>) {
        for action in actions {
            if !self.flight.work(action) {
                debug!(?action, "the aircraft did not take what the crew did");
            }
        }
    }

    /// Goes on by a frame, after the flight has: the page has the size of the window and
    /// its checklists see the cockpit. Nothing until the page is opened.
    pub(super) fn step_cockpit_page(&mut self) {
        if !self.cockpit_page.is_open() && self.cockpit_page.page().is_none() {
            return;
        }
        let surface = self.cockpit_page_surface();
        let flown = self.flight.cockpit_flown();
        self.cockpit_page.step(flown.as_ref(), surface);
    }

    /// The window as the page is laid out on it: clear of the edges the system covers, of
    /// the attribution that stays over everything, and of a handheld browser's buttons.
    fn cockpit_page_surface(&self) -> Surface {
        let surface_px = self.surface_size();
        let size = surface_px.map(|px| px as f32);
        let ratio = self.window.as_ref().map_or(1.0, |window| {
            let raw = window.inner_size();
            let raw = [raw.width, raw.height];
            let (_, ratio) = capped_surface_size(raw, window.scale_factor(), self.handheld);
            ratio
        });
        let attribution = self.google_3dtiles_attribution();
        let caption = attribution.map_or(0.0, |text| attribution_bottom_px(&text, surface_px));
        #[cfg(target_arch = "wasm32")]
        let buttons = if self.touch_cockpit.is_some() {
            (TOUCH_BUTTONS_PX * ratio) as f32
        } else {
            0.0
        };
        #[cfg(not(target_arch = "wasm32"))]
        let buttons = 0.0_f32;
        let safe = self
            .cockpit_rig
            .as_ref()
            .map_or(SafeAreaInsets::NONE, |rig| rig.safe_area());
        let [left, top, right, bottom] = safe.margins_px(size, [0.0; 4]);
        Surface {
            size,
            scale: Scale::of_window(ratio),
            insets: [left, (top + buttons).max(caption), right, bottom],
        }
    }

    /// The picture of the page, while it is in sight.
    pub(super) fn cockpit_page_picture(&self) -> Option<Drawing> {
        if !self.cockpit_page_in_sight() {
            return None;
        }
        self.cockpit_page.draw(self.flight.cockpit_flown().as_ref())
    }

    /// Takes a press of the mouse, wherever it is, while the page is in sight.
    pub(super) fn page_pressed(&mut self) -> bool {
        let taken = self.cockpit_page_in_sight();
        if taken {
            self.hub.drag = Some(PointerDrag::Page);
            self.page_finger(Finger::MOUSE, Phase::Down, self.cursor_px);
        }
        taken
    }

    pub(super) fn page_dragged(&mut self, to: [f64; 2]) {
        self.page_finger(Finger::MOUSE, Phase::Move, to);
    }

    pub(super) fn page_released(&mut self) {
        self.page_finger(Finger::MOUSE, Phase::Up, self.cursor_px);
    }

    /// Takes a finger, wherever it is, while the page is in sight.
    pub(super) fn page_touched(&mut self, id: u64, touch: TouchPhase, at_px: [f64; 2]) -> bool {
        if !self.cockpit_page_in_sight() {
            return false;
        }
        let phase = match touch {
            TouchPhase::Started => Phase::Down,
            TouchPhase::Moved => Phase::Move,
            TouchPhase::Ended => Phase::Up,
            TouchPhase::Cancelled => Phase::Cancel,
        };
        // A finger that was on the avionics' panel when the page came is still theirs.
        let is_theirs = phase != Phase::Down && self.panel_touched(id, touch, at_px);
        if !is_theirs {
            self.page_finger(id, phase, at_px);
        }
        true
    }

    /// Scrolls what is under the cursor by the mouse wheel, downwards positive. Returns
    /// whether the page is in sight.
    pub(super) fn page_wheel(&mut self, rows: f64) -> bool {
        let taken = self.cockpit_page_in_sight();
        if taken {
            let at = self.cursor_px.map(|px| px as f32);
            let flown = self.flight.cockpit_flown();
            self.cockpit_page.wheel(flown.as_ref(), at, rows as f32);
        }
        taken
    }

    fn page_finger(&mut self, id: u64, phase: Phase, at_px: [f64; 2]) {
        if !self.cockpit_page.is_open() {
            return;
        }
        let finger = PageFinger {
            id,
            phase,
            at: at_px.map(|px| px as f32),
        };
        let flown = self.flight.cockpit_flown();
        let actions = self.cockpit_page.finger(flown.as_ref(), finger);
        self.work_cockpit(actions);
        if !self.cockpit_page.is_open() {
            self.flight.take_hands_off();
            info!(open = false, "closed the flat page of the cockpit");
        }
    }
}
