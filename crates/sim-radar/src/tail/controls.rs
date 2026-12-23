//! The tail radar's panel.

use super::TailSpec;

/// Least distance the console may show to either side, km.
const LEAST_RANGE_KM: f64 = 10.0;
/// Heights the wind may be shown at, km.
const WIND_HEIGHTS_KM: (f64, f64) = (0.5, 14.5);

/// What the operator sets on a tail radar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TailControls {
    /// Whether the set transmits.
    pub transmitting: bool,
    /// Distance the console shows to either side of the aircraft, km.
    pub range_km: f64,
    /// Height above the sea of the wind the console maps, km.
    pub wind_height_km: f64,
}

impl Default for TailControls {
    fn default() -> Self {
        Self {
            transmitting: true,
            range_km: 40.0,
            wind_height_km: 3.5,
        }
    }
}

impl TailControls {
    /// These settings within what `spec` can show. A figure that is no number
    /// falls back on its default.
    pub(super) fn held_to(self, spec: &TailSpec) -> Self {
        let set = |value: f64, fallback: f64, (low, high): (f64, f64)| {
            if value.is_finite() { value } else { fallback }.clamp(low, high.max(low))
        };
        let usual = Self::default();
        let reach_km = spec.reach_m() * 1.0e-3;
        Self {
            transmitting: self.transmitting,
            range_km: set(self.range_km, usual.range_km, (LEAST_RANGE_KM, reach_km)),
            wind_height_km: set(self.wind_height_km, usual.wind_height_km, WIND_HEIGHTS_KM),
        }
    }
}
