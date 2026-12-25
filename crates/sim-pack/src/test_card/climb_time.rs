use serde::{Deserialize, Serialize};

/// Time to climb between two pressure altitudes at a held airspeed and power, the
/// way WWII test reports state climb performance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClimbTimeBenchmark {
    /// Condition label (for example `"Rated power, 9,500 kg, SL to 3,000 m"`).
    pub label: String,
    /// Aircraft gross mass (`kg`), held for the whole climb.
    pub gross_mass_kg: f64,
    /// Pressure altitude the clock starts at (`ft`).
    pub start_alt_ft: f64,
    /// Pressure altitude the clock stops at (`ft`).
    pub end_alt_ft: f64,
    /// Calibrated airspeed of the climb schedule at sea level (`KCAS`).
    pub climb_kcas: f64,
    /// Change of the scheduled airspeed per 1,000 ft of pressure altitude
    /// (`KCAS`; negative for the falling schedule a bomber climbs on). Zero holds
    /// `climb_kcas` throughout.
    #[serde(default)]
    pub climb_kcas_per_1000ft: f64,
    /// Manifold pressure held while the throttle can reach it (`inHg`).
    #[serde(default)]
    pub target_map_inhg: Option<f64>,
    /// Crankshaft RPM held with the propeller governor.
    #[serde(default)]
    pub target_rpm: Option<f64>,
    /// Reported time (`min`).
    pub target_min: f64,
    /// When the clock starts at brake release rather than in the air: the take-off
    /// is flown to 50 ft at take-off power and its time added.
    #[serde(default)]
    pub from_brake_release: Option<BrakeReleaseStart>,
}

/// The take-off a [`ClimbTimeBenchmark`] timed from brake release begins with.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BrakeReleaseStart {
    /// Normalized take-off flap command `[0.0, 1.0]`.
    pub flap_norm: f64,
    /// Lift-off speed (`KCAS`).
    pub lift_off_kcas: f64,
    /// Speed held from lift-off to 50 ft (`KCAS`).
    pub obstacle_kcas: f64,
}

impl ClimbTimeBenchmark {
    /// Whether every field is finite, the band rises and the scheduled speed stays
    /// positive across it.
    pub(super) fn is_valid(&self) -> bool {
        let top_alt_ft = self.end_alt_ft.max(self.start_alt_ft);
        let top_kcas = self.climb_kcas + self.climb_kcas_per_1000ft * top_alt_ft / 1_000.0;
        self.gross_mass_kg.is_finite()
            && self.gross_mass_kg > 0.0
            && self.start_alt_ft.is_finite()
            && self.end_alt_ft.is_finite()
            && self.end_alt_ft > self.start_alt_ft
            && self.climb_kcas.is_finite()
            && self.climb_kcas > 0.0
            && self.climb_kcas_per_1000ft.is_finite()
            && top_kcas > 0.0
            && self.target_min.is_finite()
            && self.target_min > 0.0
    }
}
