//! Pure Sans-I/O wire protocol for flight-plan filing, lifecycle transitions, and external sync.
//!
//! Zero network or runtime dependencies: both native HTTP clients (`URLSession` / `reqwest`) and
//! browser `fetch` (via `wasm-bindgen`) share identical pre-flight gating and wire encoding.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::alerts::FlightPlanAlert;
use crate::error::FplError;
use crate::identity::AuthSessionGate;
use crate::lifecycle::{FilingAction, FilingState, FilingStatus, apply_lifecycle_action};
use crate::plan::{FlightPlanRecord, IcaoFlightPlan};
use crate::policy::FilingPolicy;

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

/// Canonical JSON response returned by the Flight Service relay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WireResponse {
    /// Response from `POST v1/fpl/file`.
    Filed {
        /// Remote provider flight-plan identifier.
        #[serde(alias = "providerPlanId", alias = "flightPlanIdentifier")]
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
    },
    /// Response from `GET v1/fpl/plans/{providerPlanId}`.
    Fetched {
        /// Latest remote ICAO flight plan across Items 7–19.
        #[serde(alias = "remotePlan")]
        remote_plan: Box<IcaoFlightPlan>,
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
                body: Some(encode_plan_envelope(&preview.plan, None, now_unix)),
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
                body: Some(encode_plan_envelope(&preview.plan, Some(&pid), now_unix)),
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
                json!({ "providerPlanId": pid, "departureUtcUnix": departure_utc_unix }),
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

/// Applies a relay [`WireResponse`] onto `record`, driving state transitions and 3-way merge reconciliation.
///
/// # Errors
///
/// Returns [`FplError`] when the response variant does not match `cmd` or violates lifecycle rules.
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
            },
        ) => apply_filed_response(
            record,
            provider_plan_id,
            beacon_code,
            server_version,
            sent_to_atc_at_unix,
            policy,
            now_unix,
        ),
        (
            cmd,
            WireResponse::Transitioned {
                status,
                server_version,
                atc_controlled,
                remote_plan,
            },
        ) => apply_transition_response(
            record,
            cmd,
            status,
            server_version,
            atc_controlled,
            remote_plan,
            policy,
            now_unix,
        ),
        (
            FilingCommand::Fetch { .. },
            WireResponse::Fetched {
                remote_plan,
                status,
                atc_controlled,
                beacon_code,
                server_version,
                alerts,
            },
        ) => {
            let next_meta = build_fetched_meta(
                record,
                status,
                atc_controlled,
                beacon_code,
                server_version,
                alerts,
            );
            Ok(record.reconcile_external_amendment(*remote_plan, next_meta, now_unix))
        }
        _ => Err(FplError::TransitionRefused(
            "Relay response type did not match the submitted flight-plan command.".to_owned(),
        )),
    }
}

fn apply_filed_response(
    record: &FlightPlanRecord,
    provider_plan_id: String,
    beacon_code: Option<String>,
    server_version: Option<u64>,
    sent_to_atc_at_unix: Option<i64>,
    policy: &dyn FilingPolicy,
    now_unix: i64,
) -> Result<FlightPlanRecord, FplError> {
    let mut next = apply_lifecycle_action(
        record,
        FilingAction::File {
            provider_plan_id,
            beacon_code,
        },
        policy,
        now_unix,
    )?;
    if let FilingState::Filed(meta) = &mut next.filing {
        if let Some(ver) = server_version {
            meta.server_version = ver;
        }
        if let Some(sent) = sent_to_atc_at_unix {
            meta.sent_to_atc_at_unix = Some(sent);
        }
    }
    Ok(next)
}

#[allow(clippy::too_many_arguments)]
fn apply_transition_response(
    record: &FlightPlanRecord,
    cmd: &FilingCommand,
    status: FilingStatus,
    server_version: Option<u64>,
    atc_controlled: Option<bool>,
    remote_plan: Option<Box<IcaoFlightPlan>>,
    policy: &dyn FilingPolicy,
    now_unix: i64,
) -> Result<FlightPlanRecord, FplError> {
    let action = match cmd {
        FilingCommand::Amend { proposed_plan, .. } => FilingAction::Amend {
            proposed_plan: proposed_plan.clone(),
        },
        FilingCommand::Activate {
            departure_utc_unix, ..
        } => FilingAction::Activate {
            departure_utc_unix: *departure_utc_unix,
        },
        FilingCommand::Cancel { .. } => FilingAction::Cancel,
        FilingCommand::Close {
            arrival_location, ..
        } => FilingAction::Close {
            arrival_location: arrival_location.clone(),
        },
        _ => {
            return Err(FplError::TransitionRefused(
                "Relay response type did not match the submitted flight-plan command.".to_owned(),
            ));
        }
    };
    let mut next = apply_lifecycle_action(record, action, policy, now_unix)?;
    apply_transition_meta(
        &mut next,
        status,
        server_version,
        atc_controlled,
        remote_plan,
    );
    Ok(next)
}

fn build_fetched_meta(
    record: &FlightPlanRecord,
    status: FilingStatus,
    atc_controlled: bool,
    beacon_code: Option<String>,
    server_version: u64,
    alerts: Vec<FlightPlanAlert>,
) -> Option<crate::lifecycle::FiledPlanMeta> {
    let FilingState::Filed(meta) = &record.filing else {
        return None;
    };
    let mut m = meta.clone();
    m.status = status;
    m.atc_controlled = atc_controlled;
    if beacon_code.is_some() {
        m.beacon_code = beacon_code;
    }
    m.server_version = server_version;
    m.active_alerts = alerts;
    Some(m)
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

fn encode_plan_envelope(
    plan: &IcaoFlightPlan,
    provider_plan_id: Option<&str>,
    now_unix: i64,
) -> Value {
    let mut obj = serde_json::Map::new();
    if let Some(pid) = provider_plan_id {
        obj.insert("providerPlanId".to_owned(), Value::String(pid.to_owned()));
    }
    obj.insert(
        "encodedField10a".to_owned(),
        Value::String(plan.encoded_field_10a(now_unix)),
    );
    obj.insert(
        "encodedField10b".to_owned(),
        Value::String(plan.encoded_field_10b()),
    );
    obj.insert(
        "encodedField18".to_owned(),
        Value::String(plan.effective_field18(now_unix).format_canonical()),
    );
    obj.insert(
        "pilotData".to_owned(),
        Value::String(plan.pilot_data.format_pilot_data()),
    );
    obj.insert("plan".to_owned(), json!(plan));
    Value::Object(obj)
}

fn apply_transition_meta(
    next: &mut FlightPlanRecord,
    status: FilingStatus,
    server_version: Option<u64>,
    atc_controlled: Option<bool>,
    remote_plan: Option<Box<IcaoFlightPlan>>,
) {
    if let FilingState::Filed(meta) = &mut next.filing {
        meta.status = status;
        if let Some(ver) = server_version {
            meta.server_version = ver;
        }
        if let Some(ctrl) = atc_controlled {
            meta.atc_controlled = ctrl;
        }
        if let Some(remote) = remote_plan {
            meta.last_synced_snapshot = remote;
        }
    }
}
