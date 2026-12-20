//! Deterministic flight profile inside the FAA New York Class B Airspace
//! Hudson River Exclusion (14 CFR §93.350–§93.353).

use sim_geo::Geodetic;

use super::autopilot::{Guidance, Steering};
use super::dynamics::CorridorStart;

/// Statue of Liberty / Lower Hudson SFRA entry latitude, degrees north.
pub(super) const ANCHOR_LAT_DEG: f64 = 40.6845;
/// Statue of Liberty / Lower Hudson SFRA entry longitude, degrees east.
pub(super) const ANCHOR_LON_DEG: f64 = -74.0365;
/// Cruise altitude inside the Hudson River Exclusion (`~1,100 ft MSL`, below the `1,300 ft` Class B shelf).
pub(super) const CRUISE_HEIGHT_M: f64 = 335.0;
/// Cruise airspeed (`100 kt`).
pub(super) const CRUISE_SPEED_M_S: f64 = 51.4;
/// Total scripted corridor duration, seconds.
pub(super) const DURATION_S: f64 = 180.0;
/// Initial northbound East Shore track along Lower Manhattan, degrees true.
pub(super) const INITIAL_HEADING_DEG: f64 = 20.0;

/// Geographic anchor for the Hudson River Exclusion ENU frame.
pub(super) fn anchor() -> Geodetic {
    Geodetic::from_degrees(ANCHOR_LAT_DEG, ANCHOR_LON_DEG, 0.0)
}

/// Starting pose at Statue of Liberty heading northbound at `1,100 ft MSL`.
pub(super) fn start() -> CorridorStart {
    CorridorStart {
        position: Geodetic::from_degrees(ANCHOR_LAT_DEG, ANCHOR_LON_DEG, CRUISE_HEIGHT_M),
        heading_rad: INITIAL_HEADING_DEG.to_radians(),
        speed_m_s: CRUISE_SPEED_M_S,
    }
}

/// Time-scheduled steering inside the Hudson River SFRA: northbound East Shore,
/// gentle bend toward GW Bridge, left turnaround, and southbound West Shore.
pub(super) fn guidance(elapsed_s: f64) -> Guidance {
    let track_deg: f64 = match elapsed_s {
        t if t < 55.0 => 20.0,
        t if t < 95.0 => 26.0,
        t if t < 115.0 => 295.0,
        t if t < 140.0 => 205.0,
        _ => 202.0,
    };
    Guidance {
        steering: Steering::Track(track_deg.to_radians()),
        height_m: CRUISE_HEIGHT_M,
        speed_m_s: CRUISE_SPEED_M_S,
    }
}
