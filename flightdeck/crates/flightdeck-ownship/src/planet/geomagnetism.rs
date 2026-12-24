//! The Earth's magnetic field where a position needs it as one angle.

use world_core::{DecimalYear, GeodeticPosition};
use world_geomag::wmm2025;

/// East-positive WGS-84 magnetic declination in degrees via WMM2025 (`0.0` outside valid bounds).
#[must_use]
pub fn earth_mag_var_east_deg(latitude_deg: f64, longitude_deg: f64, altitude_m: f64) -> f64 {
    if !latitude_deg.is_finite()
        || !longitude_deg.is_finite()
        || !(-90.0..=90.0).contains(&latitude_deg)
        || !(-180.0..=180.0).contains(&longitude_deg)
    {
        return 0.0;
    }
    let pos = GeodeticPosition::wgs84(latitude_deg, longitude_deg, altitude_m);
    wmm2025(pos, DecimalYear(2026.5)).map_or(0.0, |field| field.declination_rad().to_degrees())
}
