//! Window occlusion tracking and background cadence scheduling for [`FlightApp`].

use tracing::info;
use winit::event_loop::{ActiveEventLoop, ControlFlow};

use super::FlightApp;
#[cfg(not(target_arch = "wasm32"))]
use crate::cockpit_rig::CockpitRig;

/// Whether a window of this size is minimised. Only Windows tells it by an empty size; other
/// systems send `Occluded`.
const fn is_minimised(width: u32, height: u32, windows: bool) -> bool {
    windows && (width == 0 || height == 0)
}

impl FlightApp {
    /// Fits the surface to the window, or goes on in the background while it is minimised.
    pub(super) fn window_resized(&mut self, width: u32, height: u32) {
        let minimised = is_minimised(width, height, cfg!(windows));
        if !minimised {
            self.apply_window_resize(width, height);
        }
        if cfg!(windows) {
            self.set_occluded(minimised);
        }
    }

    /// Draws the frame and, on Windows, asks for the next one at once. While the title bar or
    /// an edge is held, Windows runs a message loop of its own that still paints but never gets
    /// to [`Self::pace_after_events`].
    pub(super) fn redraw_requested(&mut self, event_loop: &ActiveEventLoop) {
        self.redraw_when_due(event_loop);
        if cfg!(windows)
            && !self.occluded
            && let Some(window) = &self.window
        {
            window.request_redraw();
        }
    }

    pub(super) fn set_occluded(&mut self, occluded: bool) {
        if self.occluded == occluded {
            return;
        }
        self.occluded = occluded;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.next_occluded_tick = None;
        }
        info!(occluded, "window occlusion changed");
        if !occluded {
            self.flight.note_wall_break();
            self.has_drawn_world = false;
            if let Some(rig) = self.cockpit_rig.as_mut() {
                rig.resume_window();
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn panel_bridge_has_clients(&self) -> bool {
        self.panel_bridge
            .as_ref()
            .is_some_and(super::panel_bridge::AppPanelBridge::has_clients)
    }

    /// Drives the window's frame loop: full display-link VSync while visible, or a gentle
    /// offscreen-only pulse while occluded so unpaused flight and in-flight map tiles stay
    /// resident in VRAM without touching `surface.get_current_texture()`.
    pub(super) fn pace_after_events(&mut self, event_loop: &ActiveEventLoop) {
        // A page's map is on screen of its own and keeps the frame loop going.
        if !self.occluded || self.page_map.is_some() {
            event_loop.set_control_flow(ControlFlow::Wait);
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let sim_running = self.view_and_time_scale().1 != sim_scenario::SimTimeScale::Paused;
            let maps = self.cockpit_rig.as_ref().and_then(CockpitRig::maps);
            let maps_streaming = maps.is_some_and(crate::map_rig::MapLibreRig::needs_redraw);
            let panel_clients = self.panel_bridge_has_clients() || self.panel_shown_elsewhere();
            let active = sim_running || maps_streaming || panel_clients;
            let ms = if panel_clients {
                16
            } else if active {
                50
            } else {
                250
            };
            let interval = std::time::Duration::from_millis(ms);
            let now = std::time::Instant::now();
            let due = self.next_occluded_tick.unwrap_or(now);
            let next = if active && now >= due {
                self.redraw(event_loop);
                std::time::Instant::now() + interval
            } else if active {
                due.min(now + interval)
            } else {
                now + interval
            };
            self.next_occluded_tick = Some(next);
            event_loop.set_control_flow(ControlFlow::WaitUntil(next));
        }
        #[cfg(target_arch = "wasm32")]
        {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_minimised;

    #[test]
    fn an_empty_window_is_minimised_on_windows_only() {
        assert!(is_minimised(0, 0, true));
        assert!(!is_minimised(1280, 720, true));
        assert!(!is_minimised(0, 0, false));
    }
}
