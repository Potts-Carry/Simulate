//! Cruising altitudes of 14 CFR 91.159 (VFR) and 91.179 (IFR).

use serde::{Deserialize, Serialize};

/// Rules a flight is planned under.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FlightRules {
    /// Visual flight rules.
    Vfr,
    /// Instrument flight rules.
    Ifr,
}

const FLIGHT_LEVEL_BASE_FT: f64 = 18_000.0;

impl FlightRules {
    /// True when the regulation prescribes `altitude_ft` for this magnetic course, or prescribes
    /// nothing at that height.
    ///
    /// VFR altitudes are prescribed only above 3,000 ft over the surface. IFR altitudes apply in
    /// uncontrolled airspace and are what ATC normally assigns elsewhere.
    #[must_use]
    pub fn permits(self, altitude_ft: f64, course_magnetic_deg: f64, surface_ft: f64) -> bool {
        let eastbound = course_magnetic_deg.rem_euclid(360.0) < 180.0;
        match self {
            Self::Vfr if altitude_ft - surface_ft <= 3_000.0 => true,
            Self::Vfr if altitude_ft >= FLIGHT_LEVEL_BASE_FT => false,
            Self::Vfr => thousands_parity(altitude_ft - 500.0) == Some(eastbound),
            Self::Ifr => thousands_parity(altitude_ft) == Some(eastbound),
        }
    }

    /// Prescribed cruising altitudes for the course, from 1,000 ft over `highest_surface_ft` to
    /// `ceiling_ft`.
    #[must_use]
    pub fn altitudes(
        self,
        course_magnetic_deg: f64,
        highest_surface_ft: f64,
        ceiling_ft: f64,
    ) -> Vec<f64> {
        let offset = match self {
            Self::Vfr => 500.0,
            Self::Ifr => 0.0,
        };
        (1..=41)
            .map(|thousands| f64::from(thousands) * 1_000.0 + offset)
            .filter(|&altitude| {
                altitude >= highest_surface_ft + 1_000.0
                    && altitude <= ceiling_ft
                    && self.permits(altitude, course_magnetic_deg, highest_surface_ft)
            })
            .collect()
    }
}

/// `Some(true)` for odd thousands, `Some(false)` for even, `None` between thousands.
fn thousands_parity(altitude_ft: f64) -> Option<bool> {
    let thousands = altitude_ft / 1_000.0;
    let whole = thousands.round();
    ((thousands - whole).abs() < 0.01).then(|| whole.rem_euclid(2.0) == 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vfr_eastbound_is_odd_plus_500_and_westbound_even_plus_500() {
        let vfr = FlightRules::Vfr;
        assert!(vfr.permits(5_500.0, 90.0, 0.0));
        assert!(!vfr.permits(5_500.0, 270.0, 0.0));
        assert!(vfr.permits(6_500.0, 180.0, 0.0));
        assert!(vfr.permits(5_500.0, 179.0, 0.0));
        assert!(!vfr.permits(6_000.0, 270.0, 0.0));
    }

    #[test]
    fn vfr_within_3000_ft_of_the_surface_is_free() {
        assert!(FlightRules::Vfr.permits(3_000.0, 90.0, 0.0));
        assert!(!FlightRules::Vfr.permits(3_100.0, 90.0, 0.0));
        assert!(FlightRules::Vfr.permits(7_800.0, 90.0, 5_000.0));
    }

    #[test]
    fn ifr_uses_whole_thousands() {
        assert!(FlightRules::Ifr.permits(7_000.0, 45.0, 0.0));
        assert!(FlightRules::Ifr.permits(8_000.0, 225.0, 0.0));
        assert!(!FlightRules::Ifr.permits(8_000.0, 45.0, 0.0));
    }

    #[test]
    fn suggestions_clear_the_terrain_and_stay_below_the_ceiling() {
        assert_eq!(
            FlightRules::Vfr.altitudes(270.0, 1_200.0, 9_000.0),
            [2_500.0, 3_500.0, 4_500.0, 6_500.0, 8_500.0]
        );
        assert_eq!(
            FlightRules::Ifr.altitudes(90.0, 0.0, 8_000.0),
            [1_000.0, 3_000.0, 5_000.0, 7_000.0]
        );
    }
}
