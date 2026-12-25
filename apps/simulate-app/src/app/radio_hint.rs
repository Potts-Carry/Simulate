//! What the crew is told when a radio falls silent.

use super::FlightApp;
use crate::flight::PositionBasis;

const LINK_LOST: &str = "NO RADIO LINK - THE DRONE DOES NOT HEAR YOU";
const DRONE_LOST: &str = "NO GPS - THE DRONE CANNOT HOLD ITS PLACE";
const RECKONED: &str = "NO GPS - POSITION BY DEAD RECKONING";
const INERTIAL: &str = "NO GPS - INERTIAL POSITION DRIFTS";
const LAST_FIX: &str = "NO GPS - LAST KNOWN POSITION SHOWN";
const GPS_INTERFERENCE: &str = "GPS INTERFERENCE DETECTED";
const RF_INTERFERENCE: &str = "RF INTERFERENCE DETECTED";
/// Noise-floor rise above quiet thermal noise that warns of GPS interference, dB.
const GPS_INTERFERENCE_DB: f64 = 3.0;

impl FlightApp {
    /// What to tell the crew while the drone's link or the satellites are gone.
    pub(super) fn radio_hint(&self) -> Option<&'static str> {
        let hears = self.flight.drone_hears_operator();
        if hears == Some(false) {
            return Some(LINK_LOST);
        }
        match self.flight.position_basis()? {
            PositionBasis::Satellites => {
                if self
                    .flight
                    .gnss_noise_rise_db()
                    .is_some_and(|db| db >= GPS_INTERFERENCE_DB)
                {
                    Some(GPS_INTERFERENCE)
                } else if !self.flight.passive_intercepts().is_empty() {
                    Some(RF_INTERFERENCE)
                } else {
                    None
                }
            }
            PositionBasis::LastFix if hears.is_some() => Some(DRONE_LOST),
            PositionBasis::DeadReckoning => Some(RECKONED),
            PositionBasis::Inertial => Some(INERTIAL),
            PositionBasis::LastFix => Some(LAST_FIX),
        }
    }
}
