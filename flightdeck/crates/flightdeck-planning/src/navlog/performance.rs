//! Aircraft performance used for planning.

use serde::{Deserialize, Serialize};

use crate::error::NavLogError;

/// Speeds, rates and fuel flows for climb, cruise and descent.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanningPerformance {
    /// Cruise true airspeed in knots.
    pub cruise_tas_kt: f64,
    /// Cruise fuel flow in gallons per hour.
    pub cruise_burn_gph: f64,
    /// Mean climb true airspeed in knots.
    pub climb_tas_kt: f64,
    /// Mean climb rate in feet per minute.
    pub climb_rate_fpm: f64,
    /// Climb fuel flow in gallons per hour.
    pub climb_burn_gph: f64,
    /// Mean descent true airspeed in knots.
    pub descent_tas_kt: f64,
    /// Descent rate in feet per minute.
    pub descent_rate_fpm: f64,
    /// Descent fuel flow in gallons per hour.
    pub descent_burn_gph: f64,
    /// Start, taxi and run-up fuel in gallons.
    pub taxi_fuel_gal: f64,
    /// True when climb and descent come from [`Self::from_cruise`].
    pub climb_descent_assumed: bool,
}

impl PlanningPerformance {
    /// Derives climb and descent from cruise figures alone.
    ///
    /// The ratios are planning assumptions for piston singles: climb at three quarters of cruise
    /// speed and 500 ft/min on a quarter more fuel, descend at cruise speed and 500 ft/min on a
    /// quarter less, and burn seven minutes of cruise fuel before take-off. The result is marked
    /// as assumed so the pilot is told.
    #[must_use]
    pub fn from_cruise(cruise_tas_kt: f64, cruise_burn_gph: f64) -> Self {
        Self {
            cruise_tas_kt,
            cruise_burn_gph,
            climb_tas_kt: cruise_tas_kt * 0.75,
            climb_rate_fpm: 500.0,
            climb_burn_gph: cruise_burn_gph * 1.25,
            descent_tas_kt: cruise_tas_kt,
            descent_rate_fpm: 500.0,
            descent_burn_gph: cruise_burn_gph * 0.75,
            taxi_fuel_gal: cruise_burn_gph * 7.0 / 60.0,
            climb_descent_assumed: true,
        }
    }

    pub(super) fn check(&self) -> Result<(), NavLogError> {
        let positive = |value: f64, name: &'static str| {
            if value.is_finite() && value > 0.0 {
                Ok(())
            } else {
                Err(NavLogError::Performance(name))
            }
        };
        positive(self.cruise_tas_kt, "cruise true airspeed")?;
        positive(self.cruise_burn_gph, "cruise fuel flow")?;
        positive(self.climb_tas_kt, "climb true airspeed")?;
        positive(self.climb_rate_fpm, "climb rate")?;
        positive(self.climb_burn_gph, "climb fuel flow")?;
        positive(self.descent_tas_kt, "descent true airspeed")?;
        positive(self.descent_rate_fpm, "descent rate")?;
        positive(self.descent_burn_gph, "descent fuel flow")?;
        if self.taxi_fuel_gal.is_finite() && self.taxi_fuel_gal >= 0.0 {
            Ok(())
        } else {
            Err(NavLogError::Performance("taxi fuel"))
        }
    }
}
