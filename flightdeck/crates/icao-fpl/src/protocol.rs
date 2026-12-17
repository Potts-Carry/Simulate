//! Pure Sans-I/O wire protocol for flight-plan filing, lifecycle transitions, and external sync.
//!
//! Zero network or runtime dependencies: both native HTTP clients (`URLSession` / `reqwest`) and
//! browser `fetch` (via `wasm-bindgen`) share identical pre-flight gating and wire encoding.
//!
//! The relay (`leidos-relay` `v1/fpl/*`) forwards to Leidos FFSP: request bodies carry the plan as
//! Leidos `ICAOFlightPlan` field names ([`leidos_fields`]); replies carry Leidos' state and
//! `versionStamp` and, on fetch, Leidos' copy of the plan in the same names.

mod apply;
pub mod leidos_fields;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::alerts::FlightPlanAlert;
use crate::error::FplError;
use crate::identity::AuthSessionGate;
use crate::lifecycle::{FilingAction, FilingState, FilingStatus, apply_lifecycle_action};
use crate::plan::{FlightPlanRecord, IcaoFlightPlan};
use crate::policy::FilingPolicy;

pub use apply::apply_wire_response;

/// Transport-agnostic HTTP method produced by [`prepare_wire_request`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum HttpMethod {
    /// HTTP `GET` request.
    Get,
    /// HTTP `POST` request with JSON body.
    Post,
}

/// High-level filing or sync operation dispatched through [`prepare_wire_request`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum FilingCommand {
    /// File an unfiled `Draft` flight plan.
    File {
        /// Local draft record.
        record: Box<FlightPlanRecord>,
    },
    /// Amend an existing `PROPOSED` (or active VFR) flight plan.
    Amend {
        /// Current local record.
        record: Box<FlightPlanRecord>,
        /// Updated ICAO payload.
        proposed_plan: Box<IcaoFlightPlan>,
    },
    /// Activate a `PROPOSED` VFR flight plan with actual or assumed departure timestamp.
    Activate {
        /// Current local record.
        record: Box<FlightPlanRecord>,
        /// Actual or assumed future departure timestamp (UTC UNIX seconds).
        departure_utc_unix: i64,
    },
    /// Cancel a `PROPOSED` flight plan.
    Cancel {
        /// Current local record.
        record: Box<FlightPlanRecord>,
    },
    /// Close an `ACTIVE` or `OVERDUE` VFR flight plan (`arrival_location` required if `OVERDUE`).
    Close {
        /// Current local record.
        record: Box<FlightPlanRecord>,
        /// Plain-language landing location description when closing `OVERDUE`.
        arrival_location: Option<String>,
    },
    /// Fetch remote snapshot & status for `D-01`/`D-02`/`D-03` reconciliation.
    Fetch {
        /// Current local filed record.
        record: Box<FlightPlanRecord>,
    },
}

/// Transport-agnostic wire request ready to dispatch over `URLSession`, `reqwest`, or Web `fetch`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WireRequest {
    /// HTTP method (`GET` or `POST`).
    pub method: HttpMethod,
    /// Relative relay endpoint path (e.g. `"v1/fpl/file"` or `"v1/fpl/plans/FS-101"`).
    pub path: String,
    /// Optional JSON body (`None` for `GET`).
    pub body: Option<Value>,
}

/// Coded status or warning message returned by the Flight Service relay (`C-03`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodedRelayMessage {
    /// Optional machine-readable status or warning code from Flight Service.
    #[serde(default)]
    pub code: Option<String>,
    /// Human-readable message text.
    pub message: String,
}

/// Canonical JSON response returned by the Flight Service relay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WireResponse {
    /// Response from `POST v1/fpl/file`.
    Filed {
        /// Remote provider flight-plan identifier.
        #[serde(
            alias = "providerPlanId",
            alias = "flightPlanIdentifier",
            alias = "flightIdentifier"
        )]
        provider_plan_id: String,
        /// Optional discrete VFR beacon/transponder code (E-01).
        #[serde(default, alias = "beaconCode")]
        beacon_code: Option<String>,
        /// Optional server revision number.
        #[serde(default, alias = "serverVersion")]
        server_version: Option<u64>,
        /// Optional timestamp when IFR plan was transmitted to ATC (C-08B).
        #[serde(default, alias = "sentToAtcAtUnix")]
        sent_to_atc_at_unix: Option<i64>,
        /// Flight Service state right after filing (`PROPOSED` when absent).
        #[serde(default)]
        status: Option<FilingStatus>,
        /// Flight Service `versionStamp` for the next amend/activate.
        #[serde(default, alias = "versionStamp")]
        version_stamp: Option<String>,
        /// Coded status or warning messages returned by the Flight Service relay (C-03).
        #[serde(default, alias = "codedMessages")]
        coded_messages: Vec<CodedRelayMessage>,
    },
    /// Response from `POST v1/fpl/amend|activate|cancel|close`.
    Transitioned {
        /// Resulting remote filing status.
        status: FilingStatus,
        /// Optional updated server revision number.
        #[serde(default, alias = "serverVersion")]
        server_version: Option<u64>,
        /// Optional ATC takeover flag for IFR plans.
        #[serde(default, alias = "atcControlled")]
        atc_controlled: Option<bool>,
        /// Optional authoritative echoed plan from server.
        #[serde(default, alias = "remotePlan")]
        remote_plan: Option<Box<IcaoFlightPlan>>,
        /// Flight Service `versionStamp` after the change.
        #[serde(default, alias = "versionStamp")]
        version_stamp: Option<String>,
        /// Beacon code, when one was assigned or changed (E-01).
        #[serde(default, alias = "beaconCode")]
        beacon_code: Option<String>,
        /// Coded status or warning messages returned by the Flight Service relay (C-03).
        #[serde(default, alias = "codedMessages")]
        coded_messages: Vec<CodedRelayMessage>,
    },
    /// Response from `GET v1/fpl/plans/{providerPlanId}`.
    Fetched {
        /// Latest remote ICAO flight plan across Items 7–19, in this crate's model.
        #[serde(default, alias = "remotePlan")]
        remote_plan: Option<Box<IcaoFlightPlan>>,
        /// Leidos' copy of the plan as `ICAOFlightPlan` field names (relay `v1/fpl/plans/{id}`).
        #[serde(default, alias = "icaoFlightPlan")]
        icao_flight_plan: Option<Value>,
        /// Current remote filing status.
        status: FilingStatus,
        /// True when ATC controls this IFR plan (C-11B).
        #[serde(default, alias = "atcControlled")]
        atc_controlled: bool,
        /// Assigned discrete beacon code if present (E-01).
        #[serde(default, alias = "beaconCode")]
        beacon_code: Option<String>,
        /// Remote revision counter.
        #[serde(default, alias = "serverVersion")]
        server_version: u64,
        /// Flight Service `versionStamp`.
        #[serde(default, alias = "versionStamp")]
        version_stamp: Option<String>,
        /// Actual or assumed departure of an activated plan (UTC UNIX seconds).
        #[serde(default, alias = "actualDepartureUtcUnix")]
        actual_departure_utc_unix: Option<i64>,
        /// When the plan was transmitted to the ARTCC (UTC UNIX seconds, C-08B).
        #[serde(default, alias = "sentToAtcAtUnix")]
        sent_to_atc_at_unix: Option<i64>,
        /// Active weather/TFR/runway webhook alerts (I-01).
        #[serde(default)]
        alerts: Vec<FlightPlanAlert>,
    },
}

/// Validates auth (`H-03`), ICAO fields, and lifecycle rules, then builds a transport-ready [`WireRequest`].
///
/// # Errors
///
/// Returns [`FplError`] without emitting any request if signed out, expired, invalid, or illegal.
pub fn prepare_wire_request(
    cmd: &FilingCommand,
    auth_gate: &AuthSessionGate,
    policy: &dyn FilingPolicy,
    now_unix: i64,
) -> Result<WireRequest, FplError> {
    auth_gate.require_authenticated(now_unix)?;
    match cmd {
        FilingCommand::File { record } => prepare_file_or_amend(record, None, policy, now_unix),
        FilingCommand::Amend {
            record,
            proposed_plan,
        } => prepare_file_or_amend(record, Some(proposed_plan), policy, now_unix),
        FilingCommand::Activate { .. }
        | FilingCommand::Cancel { .. }
        | FilingCommand::Close { .. } => prepare_transition_request(cmd, policy, now_unix),
        FilingCommand::Fetch { record } => {
            let pid = require_filed_id(record)?;
            Ok(WireRequest {
                method: HttpMethod::Get,
                path: format!("v1/fpl/plans/{pid}"),
                body: None,
            })
        }
    }
}

fn prepare_file_or_amend(
    record: &FlightPlanRecord,
    proposed_plan: Option<&IcaoFlightPlan>,
    policy: &dyn FilingPolicy,
    now_unix: i64,
) -> Result<WireRequest, FplError> {
    match proposed_plan {
        None => {
            let preview = apply_lifecycle_action(
                record,
                FilingAction::File {
                    provider_plan_id: "PENDING".to_owned(),
                    beacon_code: None,
                },
                policy,
                now_unix,
            )?;
            Ok(WireRequest {
                method: HttpMethod::Post,
                path: "v1/fpl/file".to_owned(),
                body: Some(json!({
                    "icaoFlightPlan": leidos_fields::to_leidos_fields(&preview.plan, now_unix),
                })),
            })
        }
        Some(plan) => {
            let pid = require_filed_id(record)?;
            let preview = apply_lifecycle_action(
                record,
                FilingAction::Amend {
                    proposed_plan: Box::new(plan.clone()),
                },
                policy,
                now_unix,
            )?;
            Ok(WireRequest {
                method: HttpMethod::Post,
                path: "v1/fpl/amend".to_owned(),
                body: Some(json!({
                    "providerPlanId": pid,
                    "versionStamp": version_stamp_of(record),
                    "icaoFlightPlan": leidos_fields::to_leidos_fields(&preview.plan, now_unix),
                })),
            })
        }
    }
}

fn prepare_transition_request(
    cmd: &FilingCommand,
    policy: &dyn FilingPolicy,
    now_unix: i64,
) -> Result<WireRequest, FplError> {
    match cmd {
        FilingCommand::Activate {
            record,
            departure_utc_unix,
        } => {
            let pid = require_filed_id(record)?;
            let action = FilingAction::Activate {
                departure_utc_unix: *departure_utc_unix,
            };
            let _ = apply_lifecycle_action(record, action, policy, now_unix)?;
            Ok(post_json(
                "v1/fpl/activate",
                json!({
                    "providerPlanId": pid,
                    "versionStamp": version_stamp_of(record),
                    "departureUtcUnix": departure_utc_unix,
                }),
            ))
        }
        FilingCommand::Cancel { record } => {
            let pid = require_filed_id(record)?;
            let _ = apply_lifecycle_action(record, FilingAction::Cancel, policy, now_unix)?;
            Ok(post_json("v1/fpl/cancel", json!({ "providerPlanId": pid })))
        }
        FilingCommand::Close {
            record,
            arrival_location,
        } => {
            let pid = require_filed_id(record)?;
            let action = FilingAction::Close {
                arrival_location: arrival_location.clone(),
            };
            let _ = apply_lifecycle_action(record, action, policy, now_unix)?;
            Ok(post_json(
                "v1/fpl/close",
                json!({ "providerPlanId": pid, "arrivalLocation": arrival_location }),
            ))
        }
        _ => Err(FplError::TransitionRefused(
            "Invalid filing transition command.".to_owned(),
        )),
    }
}

fn post_json(path: &str, body: Value) -> WireRequest {
    WireRequest {
        method: HttpMethod::Post,
        path: path.to_owned(),
        body: Some(body),
    }
}

fn require_filed_id(record: &FlightPlanRecord) -> Result<String, FplError> {
    match &record.filing {
        FilingState::Filed(meta) if !meta.provider_plan_id.trim().is_empty() => {
            Ok(meta.provider_plan_id.clone())
        }
        FilingState::Filed(_) => Err(FplError::TransitionRefused(
            "Filed plan is missing a providerPlanId.".to_owned(),
        )),
        FilingState::Draft => Err(FplError::TransitionRefused(
            "Flight plan must be filed before transitioning or syncing.".to_owned(),
        )),
    }
}

/// The last Flight Service `versionStamp` recorded for a filed plan.
fn version_stamp_of(record: &FlightPlanRecord) -> Option<String> {
    match &record.filing {
        FilingState::Filed(meta) => meta.version_stamp.clone(),
        FilingState::Draft => None,
    }
}
