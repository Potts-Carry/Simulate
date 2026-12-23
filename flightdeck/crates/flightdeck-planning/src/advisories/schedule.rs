//! When G-AIRMETs are issued and which moments their snapshots stand for.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

const HOUR_S: i64 = 3_600;
/// Time between two packages. Their first snapshots are for 03, 09, 15 and 21Z.
const PACKAGE_S: i64 = 6 * HOUR_S;
/// Time between two snapshots of a package.
const SNAPSHOT_S: i64 = 3 * HOUR_S;
/// Each snapshot stands for the time nearest to it.
pub(crate) const SNAPSHOT_HALF_S: i64 = SNAPSHOT_S / 2;
/// Valid times of a package's snapshots in hours after its first.
const SNAPSHOT_HOURS: [i64; 5] = [0, 3, 6, 9, 12];
/// Packages come out about 15 minutes before their first valid time. From this long before it
/// until this long after it, either package may be the one the service answers with.
const EARLIEST_S: i64 = HOUR_S / 2;
/// See [`EARLIEST_S`].
const LATEST_S: i64 = HOUR_S;

/// First valid time of the package that is current at `at_unix` when none is early or late.
const fn package_at(at_unix: i64) -> i64 {
    (at_unix - SNAPSHOT_S).div_euclid(PACKAGE_S) * PACKAGE_S + SNAPSHOT_S
}

/// Forecast hours to ask for so that the answers cover a flight, whichever package the service
/// has. Empty when the flight is after everything issued.
#[must_use]
pub fn snapshot_hours(departure_unix: i64, arrival_unix: i64, now_unix: i64) -> Vec<i64> {
    let hours: BTreeSet<i64> = [now_unix - LATEST_S, now_unix + EARLIEST_S]
        .into_iter()
        .flat_map(|at_unix| SNAPSHOT_HOURS.map(|hour| (hour, package_at(at_unix) + hour * HOUR_S)))
        .filter(|(_, valid)| {
            valid + SNAPSHOT_HALF_S > departure_unix && valid - SNAPSHOT_HALF_S <= arrival_unix
        })
        .map(|(hour, _)| hour)
        .collect();
    hours.into_iter().collect()
}

/// Whether the advisories received say anything about the whole time of a flight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AdvisoryCoverage {
    /// SIGMETs and G-AIRMETs cover all of it.
    Complete,
    /// No SIGMETs were received.
    NoSigmets,
    /// No G-AIRMET snapshot was received for some of it.
    MissingGairmets,
    /// Some of it is later than the G-AIRMETs issued so far.
    NotIssuedYet,
}

impl AdvisoryCoverage {
    /// `snapshots` are the valid times of the G-AIRMETs held, in order.
    #[must_use]
    pub fn new(
        has_sigmets: bool,
        snapshots: impl IntoIterator<Item = i64>,
        (departure_unix, arrival_unix): (i64, i64),
        now_unix: i64,
    ) -> Self {
        if !has_sigmets {
            return Self::NoSigmets;
        }
        let covered_until = snapshots
            .into_iter()
            .filter(|valid| valid + SNAPSHOT_HALF_S > departure_unix)
            .fold(departure_unix, |until, valid| {
                if valid - SNAPSHOT_HALF_S <= until {
                    until.max(valid + SNAPSHOT_HALF_S)
                } else {
                    until
                }
            });
        let issued_until = package_at(now_unix) + 2 * PACKAGE_S + SNAPSHOT_HALF_S;
        if covered_until > arrival_unix {
            Self::Complete
        } else if covered_until >= issued_until {
            Self::NotIssuedYet
        } else {
            Self::MissingGairmets
        }
    }
}

#[cfg(test)]
mod tests;
