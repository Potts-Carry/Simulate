//! Applying a relay reply to the local record.
//!
//! Flight Service is authoritative once it has answered: a reply is installed as it is, without
//! re-running the local lifecycle rules. (Those rules gate the request in `prepare_wire_request`;
//! re-checking a few seconds later could refuse a plan Leidos has already filed — crossing a
//! cutoff or the departure time while the request was in flight — and lose its identifier.)

use super::{CodedRelayMessage, FilingCommand, WireResponse, leidos_fields};
use crate::error::FplError;
use crate::lifecycle::{FiledPlanMeta, FilingState, FilingStatus, install_filed};
use crate::plan::FlightPlanRecord;
use crate::policy::FilingPolicy;

/// Applies a relay [`WireResponse`] onto `record`: the filed identifier, Flight Service's state and
/// `versionStamp`, and on fetch a 3-way merge of Leidos' copy with local edits.
///
/// # Errors
///
/// Returns [`FplError`] when the reply does not match `cmd` or the record is in the wrong state
/// for it (a transition reply for a draft).
pub fn apply_wire_response(
    record: &FlightPlanRecord,
    cmd: &FilingCommand,
    response: WireResponse,
    policy: &dyn FilingPolicy,
    now_unix: i64,
) -> Result<FlightPlanRecord, FplError> {
    match (cmd, response) {
        (
            FilingCommand::File { .. },
            WireResponse::Filed {
                provider_plan_id,
                beacon_code,
                server_version,
                sent_to_atc_at_unix,
                status,
                version_stamp,
                coded_messages,
            },
        ) => {
            if !matches!(record.filing, FilingState::Draft) {
                return Err(mismatch());
            }
            let mut next = install_filed(record, provider_plan_id, beacon_code, policy, now_unix);
            if let FilingState::Filed(meta) = &mut next.filing {
                meta.status = status.unwrap_or(FilingStatus::Proposed);
                meta.version_stamp = version_stamp;
                if let Some(ver) = server_version {
                    meta.server_version = ver;
                }
                meta.sent_to_atc_at_unix = sent_to_atc_at_unix;
                meta.last_coded_messages = format_coded_messages(coded_messages);
            }
            Ok(next)
        }
        (cmd, reply @ WireResponse::Transitioned { .. }) => {
            apply_transition(record, cmd, reply, now_unix)
        }
        (FilingCommand::Fetch { .. }, reply @ WireResponse::Fetched { .. }) => {
            apply_fetched(record, reply, now_unix)
        }
        _ => Err(mismatch()),
    }
}

fn mismatch() -> FplError {
    FplError::TransitionRefused(
        "Relay response type did not match the submitted flight-plan command.".to_owned(),
    )
}

fn apply_transition(
    record: &FlightPlanRecord,
    cmd: &FilingCommand,
    reply: WireResponse,
    now_unix: i64,
) -> Result<FlightPlanRecord, FplError> {
    let WireResponse::Transitioned {
        status,
        server_version,
        atc_controlled,
        remote_plan,
        version_stamp,
        beacon_code,
        coded_messages,
    } = reply
    else {
        return Err(mismatch());
    };
    let FilingState::Filed(meta) = &record.filing else {
        return Err(mismatch());
    };
    let mut next = record.clone();
    let mut m = meta.clone();
    match cmd {
        FilingCommand::Amend { proposed_plan, .. } => {
            next.plan = (**proposed_plan).clone();
            m.last_synced_snapshot = proposed_plan.clone();
        }
        FilingCommand::Activate {
            departure_utc_unix, ..
        } => {
            m.actual_departure_utc = Some(*departure_utc_unix);
            next.plan.departure_schedule.departure_utc_unix = Some(*departure_utc_unix);
        }
        FilingCommand::Close {
            arrival_location, ..
        } => {
            m.close_arrival_location = arrival_location
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
        }
        FilingCommand::Cancel { .. } => {}
        FilingCommand::File { .. } | FilingCommand::Fetch { .. } => return Err(mismatch()),
    }
    m.status = status;
    m.sar_active = status == FilingStatus::Overdue;
    m.server_version = server_version.unwrap_or_else(|| m.server_version.wrapping_add(1));
    if let Some(ctrl) = atc_controlled {
        m.atc_controlled = ctrl;
    }
    if version_stamp.is_some() {
        m.version_stamp = version_stamp;
    }
    if beacon_code.is_some() {
        m.beacon_code = beacon_code;
    }
    if let Some(remote) = remote_plan {
        m.last_synced_snapshot = remote;
    }
    m.last_coded_messages = format_coded_messages(coded_messages);
    next.filing = FilingState::Filed(m);
    next.updated_at_unix = now_unix;
    Ok(next)
}

fn apply_fetched(
    record: &FlightPlanRecord,
    reply: WireResponse,
    now_unix: i64,
) -> Result<FlightPlanRecord, FplError> {
    let WireResponse::Fetched {
        remote_plan,
        icao_flight_plan,
        status,
        atc_controlled,
        beacon_code,
        server_version,
        version_stamp,
        actual_departure_utc_unix,
        sent_to_atc_at_unix,
        alerts,
    } = reply
    else {
        return Err(mismatch());
    };
    // Leidos' copy is read onto the last copy we synced, so fields Leidos does not send (or this
    // crate cannot parse) keep what Flight Service last had rather than a local edit.
    let base = match &record.filing {
        FilingState::Filed(meta) => (*meta.last_synced_snapshot).clone(),
        FilingState::Draft => record.plan.clone(),
    };
    let remote = match (remote_plan, icao_flight_plan) {
        (Some(p), _) => *p,
        (None, Some(fields)) if !fields.is_null() => {
            leidos_fields::from_leidos_fields(&fields, &base)
        }
        (None, _) => base,
    };
    let meta = match &record.filing {
        FilingState::Filed(meta) => {
            let mut m: FiledPlanMeta = meta.clone();
            m.status = status;
            m.sar_active = status == FilingStatus::Overdue;
            m.atc_controlled = atc_controlled;
            if beacon_code.is_some() {
                m.beacon_code = beacon_code;
            }
            m.server_version = if server_version == 0 {
                m.server_version
            } else {
                server_version
            };
            if version_stamp.is_some() {
                m.version_stamp = version_stamp;
            }
            if actual_departure_utc_unix.is_some() {
                m.actual_departure_utc = actual_departure_utc_unix;
            }
            if sent_to_atc_at_unix.is_some() {
                m.sent_to_atc_at_unix = sent_to_atc_at_unix;
            }
            m.active_alerts = alerts;
            Some(m)
        }
        FilingState::Draft => None,
    };
    Ok(record.reconcile_external_amendment(remote, meta, now_unix))
}

fn format_coded_messages(msgs: Vec<CodedRelayMessage>) -> Vec<String> {
    msgs.into_iter()
        .filter_map(|m| {
            let text = m.message.trim().to_owned();
            if text.is_empty() {
                return None;
            }
            let formatted = match m.code.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
                Some(code) => format!("[{code}] {text}"),
                None => text,
            };
            Some(formatted)
        })
        .collect()
}
