//! How old the notices of one planned flight are.

use serde::{Deserialize, Serialize};

use super::NotamCoordinator;
use crate::key::facilities_match;
use crate::planner::{can_be_asked_for, corridor_scope_key, facility_of_scope};
use crate::source::HARD_EVICT_STALE_S;

/// A planned flight, as its notices are asked for.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoticeFlight {
    /// Its route `[(lat_deg, lon_deg), ...]`, as in [`crate::SyncContext::route_waypoints`].
    pub route_waypoints: Vec<[f64; 2]>,
    /// Its airports and alternates, as in [`crate::SyncContext::key_airports`].
    pub key_airports: Vec<String>,
}

impl NotamCoordinator {
    /// When the NOTAMs of `flight` were last confirmed. It is the time of the part that was
    /// confirmed longest ago, so a flight is never called newer than any of its airports.
    ///
    /// `None` while a part was never received, or so long ago that its NOTAMs are deleted.
    #[must_use]
    pub fn flight_notices_as_of(&self, flight: &NoticeFlight, now_utc_s: i64) -> Option<i64> {
        if flight.route_waypoints.len() < 2 {
            return None;
        }
        let confirmed = |is_part: &dyn Fn(&str) -> bool| {
            self.planner
                .scopes()
                .iter()
                .filter(|(key, _)| is_part(key))
                .filter_map(|(_, scope)| scope.last_sync_utc_s)
                .filter(|time| now_utc_s.saturating_sub(*time) <= HARD_EVICT_STALE_S)
                .max()
        };
        let corridor = corridor_scope_key(&flight.route_waypoints);
        let mut oldest = confirmed(&|key| key == corridor)?;
        for airport in flight
            .key_airports
            .iter()
            .filter(|code| can_be_asked_for(code))
        {
            let time = confirmed(&|key| {
                facility_of_scope(key).is_some_and(|code| facilities_match(code, airport))
            })?;
            oldest = oldest.min(time);
        }
        Some(oldest)
    }
}
