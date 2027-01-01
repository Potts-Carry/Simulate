//! Filter the magnetic heading at receipt. Never difference rendered headings.
use super::{FlightDeckSession, TelemetrySourceMode};
use flightdeck_link::connext::nmea::ConnextAttitude;
use flightdeck_ownship::telemetry::{OwnshipState, PanelDynamics, TelemetryGroup};
use serde_json::{Value, json};

// Allow jitter and one missed report on a qualified link.
const GAP_MS: u64 = 500;
mod cadence;
mod heading;

#[derive(Default)]
pub(super) struct Motion {
    cadence: cadence::Cadence,
    latest_ms: Option<u64>,
    previous: Option<(u64, f64)>,
    window: heading::HeadingWindow,
    sample: Option<PanelDynamics>,
    gaps: u64,
    timing: u64,
    jumps: u64,
}

impl Motion {
    pub(super) fn interrupt(&mut self) {
        self.previous = None;
        self.window = Default::default();
        self.sample = None;
    }

    fn receive(&mut self, att: &ConnextAttitude, now: u64, selected: bool) {
        if self.latest_ms.is_some_and(|t| now < t) {
            self.timing = self.timing.wrapping_add(1);
            self.interrupt();
            return;
        }
        self.latest_ms = Some(now);
        let qualified = self.cadence.observe(now);
        let Some(heading) = att.magnetic_heading_deg.filter(|_| selected) else {
            self.interrupt();
            return;
        };
        let Some((then, old)) = self.previous.replace((now, heading)) else {
            return;
        };
        let delta = (heading - old + 180.).rem_euclid(360.) - 180.;
        if now - then > GAP_MS {
            self.gaps = self.gaps.wrapping_add(1);
        } else if delta.abs() >= 45. {
            self.jumps = self.jumps.wrapping_add(1);
        } else {
            self.sample = self
                .window
                .push(then, now, delta)
                .filter(|_| qualified)
                .map(|heading_rate_rps| PanelDynamics {
                    received_ms: now,
                    heading_rate_rps,
                    #[cfg(feature = "staging-env")]
                    lateral_mps2: att.raw_axes_456.first().map(|w| f32::from(*w) * 0.00980665),
                    #[cfg(not(feature = "staging-env"))]
                    lateral_mps2: None,
                });
            return;
        }
        // The current heading seeds the next continuous window.
        self.window = Default::default();
        self.sample = None;
    }

    pub(super) fn diagnostics(&self) -> Value {
        json!({
            "Heading rate not 5 Hz": self.cadence.rejected,
            "Heading gap": self.gaps,
            "Invalid heading time": self.timing,
            "Heading jump": self.jumps
        })
    }
}

impl FlightDeckSession {
    pub(super) fn panel_attitude(&mut self, att: &ConnextAttitude, now: u64) {
        let selected = self.source_mode == TelemetrySourceMode::ConnextLive
            && !self.fusion.imu_overrides_panel(now);
        self.motion.receive(att, now, selected);
    }

    pub(super) fn select_motion(&self, own: &mut OwnshipState, now: u64) {
        if self.fusion.panel_attitude_selected() {
            own.panel_dynamics = self.motion.sample.filter(|s| {
                own.clock.timestamp_ms(TelemetryGroup::Attitude) == Some(s.received_ms)
                    && fresh_age(*s, now).is_some()
            });
        }
    }

    pub(super) fn reset_panel_samples(&mut self) {
        self.motion = Motion::default();
        if self.source_mode == TelemetrySourceMode::ConnextLive {
            self.ownship = OwnshipState::default();
            self.last_fused_ownship = None;
            self.fusion.reset_kinematics();
        }
    }
}

/// Stamp the original ingress time even when device GPS supplies position.
pub(crate) fn fresh_age(sample: PanelDynamics, now: u64) -> Option<f32> {
    now.checked_sub(sample.received_ms)
        .filter(|age| *age <= GAP_MS)
        .map(|age| age as f32)
}
