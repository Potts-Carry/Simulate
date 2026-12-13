//! The display clock drives flight and instruments. Only a rendered outside
//! view may be retained. The optical sensor keeps its own exposure clock.

use crate::map_rig::MapFrameInput;
use sim_core::SensorExposureEvent;
use sim_render::Camera;
use sim_scenario::OperatorViewportMode;

// The high tier retains its 960 px wide cloud pass at 1440 px.
const SPLIT_PIXELS: u64 = 1440 * 810;
const SCENERY_PERIOD_S: f64 = 1.0 / 30.0;
const DISPLAY_PERIOD_S: f64 = 1.0 / 60.0;

#[derive(Clone, Copy)]
struct Eye {
    mode: OperatorViewportMode,
    size: [u32; 2],
    camera: Camera,
    interior: bool,
    epoch: u32,
}

impl Eye {
    fn compatible(self, next: Self) -> bool {
        self.mode == next.mode
            && self.size == next.size
            && self.interior == next.interior
            && self.epoch == next.epoch
            && self.camera.fov_y_rad == next.camera.fov_y_rad
            && self.camera.near_m == next.camera.near_m
            && self
                .camera
                .pose
                .orientation
                .dot(next.camera.pose.orientation)
                .abs()
                > 0.9998
            && self
                .camera
                .pose
                .position_ecef
                .distance_squared(next.camera.pose.position_ecef)
                < 100.0
    }
}

#[derive(Default)]
pub(super) struct Presentation {
    pub(super) sensor_policy: super::SensorRenderPolicy,
    offered: Option<f64>,
    force_refresh: bool,
    pub(super) limit: bool,
    split_pixels: u64,
    eye: Option<Eye>,
    clock: SceneryClock,
    pending: Option<SensorExposureEvent>,
}

impl super::CockpitRig {
    /// Offers one real display refresh. Batch renderers keep one world image
    /// per requested frame unless they explicitly exercise the live clock.
    pub(crate) fn offer_display_refresh(&mut self, wall_s: f64) {
        self.presentation.offered = Some(wall_s);
    }
}

impl Presentation {
    pub(super) fn has_pending_exposure(&self) -> bool {
        self.pending.is_some()
    }

    pub(super) fn invalidate_window(&mut self) {
        self.clock = SceneryClock::default();
        self.offered = None;
        self.force_refresh = true;
    }

    pub(super) fn for_display(handheld: bool) -> Self {
        let cap = cfg!(not(target_arch = "wasm32"))
            && std::env::var("SIMULATE_SCENERY_HZ").as_deref() == Ok("30");
        let split_pixels = std::env::var("SIMULATE_SCENERY_MAX_PIXELS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(SPLIT_PIXELS);
        Self {
            split_pixels: if split_pixels == 0 {
                u64::MAX
            } else {
                split_pixels
            },
            limit: handheld || cap,
            ..Self::default()
        }
    }

    /// Preserve the stamped optical exposure while staggering its GPU work
    /// with the world. Only the interactive window can delay that work, and
    /// never by more than one refresh. Replays and sensor views are immediate.
    pub(super) fn schedule(
        &mut self,
        input: &mut MapFrameInput<'_>,
        epoch: u32,
        preview_idle: bool,
    ) -> Option<SensorExposureEvent> {
        let mode = input.supervisor.viewport_mode();
        let wall = self.offered.take();
        let latest = input
            .sensor_exposures
            .last()
            .copied()
            .filter(|_| !preview_idle);
        let pending = self
            .pending
            .take()
            .filter(|_| self.eye.is_some_and(|e| e.epoch == epoch));
        if !matches!(
            mode,
            OperatorViewportMode::Cockpit | OperatorViewportMode::HudForward
        ) || wall.is_none()
        {
            self.eye = None;
            self.clock = SceneryClock::default();
            return latest.or(pending);
        }
        let next = Eye {
            mode,
            size: input.surface_size,
            camera: input.otw_camera,
            interior: input.show_cockpit_interior,
            epoch,
        };
        let valid = !std::mem::take(&mut self.force_refresh)
            && self.eye.is_some_and(|eye| eye.compatible(next));
        let dt = wall.unwrap_or_default();
        let reuse = self.clock.retain(dt, self.limit, valid);
        let limited = self.limit || self.clock.limited_s > 0.0;
        if limited {
            input.scenery_pixels = self.split_pixels;
        }
        let split = limited && valid && dt < SCENERY_PERIOD_S;
        // Pick the phase once from the 30 Hz exposure clock, even if the GPU
        // preview is idle. Attaching a reader must not move a scenery deadline.
        // At 250 Hz two exposures can arrive on adjacent 60 Hz refreshes.
        let align = split && !input.sensor_exposures.is_empty() && !self.clock.aligned;
        if align {
            self.clock.aligned = true;
            self.clock.elapsed = dt;
            self.clock.retained = true;
        }
        input.retain_scenery = reuse || align;
        if !input.retain_scenery {
            self.eye = Some(next);
        }
        if split && (pending.is_some() || !input.retain_scenery) {
            self.pending = latest;
            pending
        } else {
            latest.or(pending)
        }
    }
}

#[derive(Default)]
struct SceneryClock {
    elapsed: f64,
    missed: f64,
    limited_s: f64,
    retained: bool,
    aligned: bool,
    slow_display: bool,
}

impl SceneryClock {
    fn retain(&mut self, dt: f64, limit: bool, valid: bool) -> bool {
        if !dt.is_finite() || dt <= 0.0 || dt > 0.15 {
            *self = Self::default();
            return false;
        }
        // Occasional missed refreshes during tile loads must not cut the
        // scenery cadence indefinitely. Probe full rate after sustained recovery.
        if self.limited_s > 0.0 {
            self.limited_s = (self.limited_s - dt).max(0.0);
        } else {
            let excess = (dt - DISPLAY_PERIOD_S - 0.00025).clamp(-0.004, 0.008);
            self.missed = (self.missed * 0.98 + excess).max(0.0);
            if self.missed > 0.020 {
                self.limited_s = 8.0;
                self.missed = 0.0;
            }
        }
        if !valid || (!limit && self.limited_s == 0.0) {
            self.elapsed = 0.0;
            self.retained = false;
            self.aligned = false;
            return false;
        }
        // Carry fractional overshoot to avoid drifting to 20 Hz when a
        // 60 Hz display alternates just above and below 16.67 ms.
        self.elapsed += dt;
        // If every full frame already takes 33 ms, a deadline alone would
        // always request another full frame. Give the panel a chance to
        // catch up first. Don't accumulate a debt of missed scenery frames.
        // A real 30 Hz display also runs slowly on the lightweight frame.
        // Keep the world at display rate until faster refreshes resume.
        if dt + 0.002 < SCENERY_PERIOD_S {
            self.slow_display = false;
        } else if self.retained {
            self.slow_display = true;
        }
        if (!self.retained && !self.slow_display) || self.elapsed + 0.002 < SCENERY_PERIOD_S {
            self.retained = true;
            self.elapsed = self.elapsed.min(SCENERY_PERIOD_S);
            return true;
        }
        self.retained = false;
        self.elapsed = (self.elapsed - SCENERY_PERIOD_S).min(DISPLAY_PERIOD_S);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refreshing_panels_does_not_multiply_scenery_work() {
        for hz in [60_u32, 90, 120, 144] {
            let mut clock = SceneryClock::default();
            let fresh = (0..hz * 10)
                .filter(|&n| {
                    let jitter = if n % 2 == 0 { -0.0008 } else { 0.0008 };
                    !clock.retain(1.0 / f64::from(hz) + jitter, true, n != 0)
                })
                .count();
            assert_eq!(fresh, 300);
        }
    }

    #[test]
    fn a_slow_world_cannot_starve_the_first_panel_refresh() {
        let mut clock = SceneryClock::default();
        assert!((0..5).any(|_| clock.retain(0.034, false, true)));
        for _ in 0..90 {
            assert!(!clock.retain(0.003, false, true));
            assert!(clock.retain(0.034, false, true));
        }
        assert!(!clock.retain(0.003, false, false));
        assert!(clock.retain(DISPLAY_PERIOD_S, false, true));
    }

    #[test]
    fn a_thirty_hz_display_does_not_get_halved_again() {
        let mut clock = SceneryClock::default();
        let updates = (0..60)
            .filter(|_| !clock.retain(SCENERY_PERIOD_S, true, true))
            .count();
        assert_eq!(updates, 59);
        assert!(clock.retain(DISPLAY_PERIOD_S, true, true));
    }

    #[test]
    fn sustained_fifty_five_hz_is_already_too_slow_for_the_panel() {
        let mut clock = SceneryClock::default();
        assert!((0..40).any(|_| clock.retain(1.0 / 55.0, false, true)));
    }

    #[test]
    fn overload_yields_to_instruments_and_recovers() {
        let mut clock = SceneryClock::default();
        assert!((0..60).all(|_| !clock.retain(DISPLAY_PERIOD_S, false, true)));
        assert!((0..8).any(|_| clock.retain(0.023, false, true)));
        assert!(!clock.retain(0.008, false, false));
        assert!(clock.retain(0.008, false, true));
        for _ in 0..600 {
            clock.retain(DISPLAY_PERIOD_S, false, true);
        }
        assert!(!clock.retain(DISPLAY_PERIOD_S, false, true));
        assert!(!clock.retain(f64::NAN, true, true));
    }
}
