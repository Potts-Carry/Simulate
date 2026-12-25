//! The cruise that a flight is planned with, in knots and feet, and the way it is written in Item 15.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::icao::{CruisingLevel, CruisingSpeed, RouteToken};

/// Knots in Mach 1, in the standard air above 36,000 ft that Mach numbers are flown in.
const KNOTS_PER_MACH: f64 = 576.0;
const KM_PER_NM: f64 = 1.852;
const FEET_PER_METRE: f64 = 3.280_84;

/// Speed and level as they are written in Item 15.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WrittenCruise {
    /// Cruising speed.
    pub cruising_speed: CruisingSpeed,
    /// Cruising level.
    pub cruising_level: CruisingLevel,
}

/// Speed and altitude that times, fuel and winds are worked out for.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedCruise {
    /// True airspeed in knots.
    pub knots: f64,
    /// Altitude in feet. `None` for a level of `VFR`, which names no altitude.
    pub altitude_ft: Option<i32>,
}

impl WrittenCruise {
    /// Reads the first group of Item 15, `N0120A060`.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        // The group is written the same way behind a point.
        match RouteToken::parse(&format!("AAA/{word}")) {
            Ok(RouteToken::SpeedLevelChange { speed, level, .. }) => Some(Self {
                cruising_speed: speed,
                cruising_level: level,
            }),
            _ => None,
        }
    }

    /// What the written cruise means for planning.
    #[must_use]
    pub fn planned(self) -> PlannedCruise {
        PlannedCruise {
            knots: knots(self.cruising_speed),
            altitude_ft: altitude_ft(self.cruising_level),
        }
    }

    /// Writes the planned cruise.
    ///
    /// A speed or level that says the same already keeps the form it was written in: `M082`,
    /// `K0830`, `F085` and `S1130` are not turned into knots and feet. A level of `VFR` differs from
    /// every altitude, so only one that the pilot has chosen takes its place.
    #[must_use]
    pub fn replanned(mut self, planned: PlannedCruise, is_altitude_chosen: bool) -> Self {
        let written = self.planned();
        // The planned speed is shown in whole knots, so a smaller difference is not a change.
        if (written.knots - planned.knots).abs() >= 0.5 {
            let knots = planned.knots.round().clamp(1.0, 3700.0) as u16;
            self.cruising_speed = CruisingSpeed::Knots(knots);
        }
        let is_replaceable = written.altitude_ft.is_some() || is_altitude_chosen;
        if let Some(feet) = planned
            .altitude_ft
            .filter(|feet| *feet > 0 && is_replaceable)
            && written.altitude_ft != Some(feet)
        {
            self.cruising_level = CruisingLevel::from_feet(feet);
        }
        self
    }
}

fn knots(speed: CruisingSpeed) -> f64 {
    match speed {
        CruisingSpeed::Knots(kt) => f64::from(kt),
        CruisingSpeed::KilometersPerHour(kph) => (f64::from(kph) / KM_PER_NM).round(),
        CruisingSpeed::Mach(hundredths) => f64::from(hundredths) / 100.0 * KNOTS_PER_MACH,
    }
}

fn altitude_ft(level: CruisingLevel) -> Option<i32> {
    match level {
        CruisingLevel::AltitudeHundredsFt(val)
        | CruisingLevel::FlightLevel(val)
        | CruisingLevel::VfrAltitudeHundredsFt(val) => Some(i32::from(val).saturating_mul(100)),
        CruisingLevel::MetricTens(tens) | CruisingLevel::StandardMetricTens(tens) => {
            Some((f64::from(tens) * 10.0 * FEET_PER_METRE).round() as i32)
        }
        CruisingLevel::Vfr => None,
    }
}
