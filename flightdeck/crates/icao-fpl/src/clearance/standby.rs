//! Loading an accepted clearance into the standby slot.

#[cfg(test)]
mod tests;

use crate::clearance::{
    ClearanceDesk, ClearanceError, ClearanceFlight, ClearanceLimit, ClearancePhase, HeldClearance,
};
use crate::icao::{AerodromeLocation, CruisingLevel};
use crate::plan::standby::atc_amendment::unread_text;
use crate::plan::{FlightPlanRecord, StandbySlotSource};

/// Stages the accepted clearance as an ATC amendment in the standby slot of `record`. The active
/// plan is not touched: the pilot reviews the standby plan and swaps it in.
///
/// The cruising level follows the altitude to expect. An initial altitude is a step on the climb,
/// so it is left in the note instead of becoming the planned level.
///
/// # Errors
///
/// Returns [`ClearanceError`] when the clearance is not accepted, has expired, is addressed to
/// another flight, or names a limit that cannot be a destination.
pub fn load_into_standby(
    desk: &ClearanceDesk,
    record: &FlightPlanRecord,
    now_unix: i64,
) -> Result<FlightPlanRecord, ClearanceError> {
    let held = desk.held().ok_or(ClearanceError::NotAcknowledged)?;
    match desk.phase(now_unix) {
        ClearancePhase::Acknowledged { .. } => {}
        ClearancePhase::Expired { .. } => return Err(ClearanceError::Expired),
        _ => return Err(ClearanceError::NotAcknowledged),
    }
    let clearance = &held.clearance;
    ClearanceFlight::from_record(record).check_addressed(clearance)?;

    let mut plan = record.plan.clone();
    plan.route_raw = if held.route.text.is_empty() {
        "DCT".to_owned()
    } else {
        held.route.text.clone()
    };
    if let ClearanceLimit::Airport { ident } = &clearance.clearance_limit {
        plan.destination = Some(
            AerodromeLocation::parse(ident)
                .map_err(|_| ClearanceError::UnusableLimit(ident.clone()))?,
        );
    }
    if let Some(feet) = clearance
        .expect_altitude
        .and_then(|expect| i32::try_from(expect.altitude_ft).ok())
    {
        plan.cruising_level = CruisingLevel::from_feet(feet);
    }
    let label = if clearance.is_simulated {
        "SIMULATED Clearance"
    } else {
        "ATC Clearance"
    };
    Ok(record.stage_standby_plan(
        plan,
        StandbySlotSource::AtcAmendment,
        label,
        Some(note(held)),
        now_unix,
    ))
}

/// One line with the elements a flight plan has no field for.
fn note(held: &HeldClearance) -> String {
    let clearance = &held.clearance;
    let mut parts = vec![format!("Revision {}", clearance.revision)];
    if clearance.is_simulated {
        parts.insert(0, "SIMULATED, not issued by ATC".to_owned());
    }
    if let ClearanceLimit::Fix { ident } = &clearance.clearance_limit {
        parts.push(format!("Cleared only to {ident}"));
    }
    parts.push(clearance.initial_climb.text());
    if let Some(frequency) = clearance.departure_frequency_khz {
        parts.push(format!("Departure {frequency}"));
    }
    parts.push(format!("Squawk {}", clearance.squawk.as_str()));
    parts.extend(unread_text(&held.route.unread));
    parts.join(" · ")
}
