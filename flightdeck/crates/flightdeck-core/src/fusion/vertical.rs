//! Sample-clock GPS climb estimates. Each receiver owns an independent history.
use flightdeck_ownship::telemetry::{FPM_TO_MPS, OwnshipState, TelemetryGroup};

#[derive(Clone, Debug, Default)]
pub(super) struct GpsClimb {
    previous: Option<(f64, u64)>,
    rate: Option<f64>,
}

impl GpsClimb {
    pub(super) fn observe(&mut self, own: &OwnshipState) {
        let (Some(height), Some(time)) = (
            own.navigation_height_m(),
            own.clock.timestamp_ms(TelemetryGroup::GeometricAltitude),
        ) else {
            *self = Self::default();
            return;
        };
        if let Some((prev, then)) = self.previous {
            if time == then {
                return;
            }
            let dt = time.saturating_sub(then) as f64 * 0.001;
            if dt < 0.04 && time > then {
                return;
            }
            self.rate = (0.04..=4.).contains(&dt).then(|| {
                let sample = ((height - prev) / dt / FPM_TO_MPS).clamp(-6000., 6000.);
                sample + (self.rate.unwrap_or(sample) - sample) * libm::exp(-dt / 0.08)
            });
        }
        self.previous = Some((height, time));
    }

    pub(super) fn rate(&self, now_ms: u64) -> Option<f64> {
        let (_, then) = self.previous?;
        self.rate.filter(|_| now_ms.saturating_sub(then) <= 4000)
    }
}

impl super::OwnshipSensorFusion {
    pub(super) fn select_tape(&mut self, own: &mut OwnshipState) {
        let threshold = if self.standard_pressure {
            17_800.
        } else {
            18_000.
        };
        self.standard_pressure = own.pressure_altitude_ft.is_some_and(|ft| ft >= threshold);
        own.standard_pressure = self.standard_pressure;
    }
}
