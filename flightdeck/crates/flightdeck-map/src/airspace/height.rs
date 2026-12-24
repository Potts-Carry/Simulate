//! Height of a published limit over the local ground, for the 3D volumes and the vertical profile.

use flightbag_core::{AltitudeDatum, VerticalLimit};
use flightdeck_ownship::telemetry::FEET_TO_METRES;

use super::query::InspectedAirspaceHit;

/// Top of an airspace that is published as unlimited or without a ceiling, in feet.
const OPEN_CEILING_FT: i32 = 60_000;

pub(super) fn resolve_limit_msl_m(limit: VerticalLimit, ground_elev_msl_m: f64) -> f64 {
    match limit.datum {
        AltitudeDatum::Surface => ground_elev_msl_m,
        AltitudeDatum::Agl => ground_elev_msl_m + limit.metres(),
        AltitudeDatum::Msl | AltitudeDatum::FlightLevel | AltitudeDatum::Unlimited => {
            limit.metres()
        }
    }
}

/// A floor or ceiling that may be measured from the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChartedLimit {
    limit: VerticalLimit,
    /// Least height over the ground, where the chart adds one to an MSL altitude.
    min_agl_ft: Option<i32>,
}

impl ChartedLimit {
    /// Reads a datum tag such as `sfc`, `agl` or `msl` with its feet.
    #[must_use]
    pub fn new(datum: &str, feet: i32) -> Self {
        Self {
            limit: limit(datum, feet),
            min_agl_ft: None,
        }
    }

    /// The floor of an inspected airspace.
    #[must_use]
    pub fn floor(hit: &InspectedAirspaceHit) -> Self {
        Self {
            min_agl_ft: hit.lower_min_agl_ft,
            ..Self::new(&hit.lower_datum, hit.lower_ft)
        }
    }

    /// The ceiling of an inspected airspace.
    #[must_use]
    pub fn ceiling(hit: &InspectedAirspaceHit) -> Self {
        Self {
            min_agl_ft: hit.upper_min_agl_ft,
            ..Self::new(&hit.upper_datum, hit.upper_ft)
        }
    }

    /// Altitude in feet MSL over ground at `ground_ft`.
    #[must_use]
    pub fn msl_ft(&self, ground_ft: f64) -> f64 {
        let charted = resolve_limit_msl_m(self.limit, ground_ft * FEET_TO_METRES) / FEET_TO_METRES;
        self.min_agl_ft
            .map_or(charted, |agl| charted.max(ground_ft + f64::from(agl)))
    }
}

fn limit(datum: &str, feet: i32) -> VerticalLimit {
    match datum {
        "sfc" => VerticalLimit::SURFACE,
        "agl" => VerticalLimit::agl_ft(feet),
        "unl" | "aa" | "unspecified" => VerticalLimit::msl_ft(OPEN_CEILING_FT),
        // Flight levels are drawn at their number of feet, as in the 3D view.
        _ => VerticalLimit::msl_ft(feet),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(datum: &str, feet: i32, min_agl_ft: Option<i32>) -> f64 {
        let charted = ChartedLimit {
            min_agl_ft,
            ..ChartedLimit::new(datum, feet)
        };
        charted.msl_ft(300.0).round()
    }

    #[test]
    fn limits_above_ground_follow_it_and_others_do_not() {
        assert_eq!(at("sfc", 0, None), 300.0);
        assert_eq!(at("agl", 1_000, None), 1_300.0);
        assert_eq!(at("msl", 1_800, None), 1_800.0);
        assert_eq!(at("fl", 18_000, None), 18_000.0);
        assert_eq!(at("unl", 0, None), f64::from(OPEN_CEILING_FT));
    }

    #[test]
    fn a_least_height_over_the_ground_raises_a_low_altitude() {
        assert_eq!(at("msl", 1_000, Some(1_500)), 1_800.0);
        assert_eq!(at("msl", 5_000, Some(1_500)), 5_000.0);
    }
}
