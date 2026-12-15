//! Automatic VFR flight-plan lifecycle timers (C-12A +2h cancel, C-13A +30m overdue).

use crate::icao::FlightRules;
use crate::lifecycle::{FilingState, FilingStatus};
use crate::plan::FlightPlanRecord;

const TWO_HOURS_SECS: i64 = 2 * 3600;
const THIRTY_MINUTES_SECS: i64 = 30 * 60;

/// Advances VFR automatic state transitions: `PROPOSED` -> `CANCELLED` at ETD+2h (`C-12A`),
/// and `ACTIVE` -> `OVERDUE` at ETA+30m (`C-13A`).
#[must_use]
pub fn apply_clock_tick(record: &FlightPlanRecord, now_unix: i64) -> FlightPlanRecord {
    let FilingState::Filed(meta) = &record.filing else {
        return record.clone();
    };
    if meta.filed_rules != FlightRules::Vfr {
        return record.clone();
    }
    let dep_utc = meta
        .actual_departure_utc
        .or(record.plan.departure_schedule.departure_utc_unix);
    let Some(dep) = dep_utc else {
        return record.clone();
    };
    let mut next = record.clone();
    let mut next_meta = meta.clone();
    match meta.status {
        FilingStatus::Proposed if now_unix >= dep.saturating_add(TWO_HOURS_SECS) => {
            next_meta.status = FilingStatus::Cancelled;
            next_meta.sar_active = false;
            next_meta.server_version = next_meta.server_version.wrapping_add(1);
            next.filing = FilingState::Filed(next_meta);
            next.updated_at_unix = now_unix;
        }
        FilingStatus::Active => {
            let eet_secs = record
                .plan
                .total_eet
                .map_or(0, |d| i64::from(d.total_minutes) * 60);
            let arrival = record
                .plan
                .eta_utc_unix
                .unwrap_or_else(|| dep.saturating_add(eet_secs));
            if now_unix >= arrival.saturating_add(THIRTY_MINUTES_SECS) {
                next_meta.status = FilingStatus::Overdue;
                next_meta.sar_active = true;
                next_meta.server_version = next_meta.server_version.wrapping_add(1);
                next.filing = FilingState::Filed(next_meta);
                next.updated_at_unix = now_unix;
            }
        }
        _ => {}
    }
    next
}
