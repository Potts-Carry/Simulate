//! VFR & IFR flight-plan filing lifecycle state machine (Testing Criteria Group C, E-01, F-01..F-04).

pub mod cutoffs;
pub mod timers;

use serde::{Deserialize, Serialize};

use crate::alerts::FlightPlanAlert;
use crate::error::FplError;
use crate::icao::FlightRules;
use crate::plan::{FlightPlanRecord, IcaoFlightPlan};
use crate::policy::FilingPolicy;

pub use cutoffs::ArtccCutoffGroup;
pub use timers::apply_clock_tick;

const THREE_HOURS_SECS: i64 = 3 * 3600;

/// One of the 5 remote flight-plan statuses used after filing (audit C-01..C-17, Flows).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FilingStatus {
    /// Filed and awaiting activation (VFR) or ATC handoff/takeover (IFR).
    Proposed,
    /// Flight is active (VFR activated by pilot or assumed departure; IFR active via ATC).
    Active,
    /// VFR flight plan not closed within 30 minutes past ETA; Search & Rescue active (C-13A).
    Overdue,
    /// Flight plan closed cleanly; terminal immutable state (C-16A).
    Closed,
    /// Flight plan cancelled before activation; terminal immutable state (C-17A, C-12B).
    Cancelled,
}

impl FilingStatus {
    /// Returns `true` for terminal states (`CLOSED`, `CANCELLED`).
    #[must_use]
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Closed | Self::Cancelled)
    }

    /// Returns `true` for outstanding plans that MUST NOT be removable from the list (F-03).
    #[must_use]
    pub const fn is_protected_from_removal(self) -> bool {
        matches!(self, Self::Proposed | Self::Active | Self::Overdue)
    }
}

/// Lifecycle state of a [`FlightPlanRecord`]: either a local `Draft` (no status yet, C-01A/B)
/// or a `Filed` plan carrying remote metadata.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "meta", rename_all = "snake_case")]
pub enum FilingState {
    /// Unfiled local draft (has no remote status; VFR<->IFR switching permitted per C-18).
    #[default]
    Draft,
    /// Filed plan governed by VFR/IFR state transitions.
    Filed(FiledPlanMeta),
}

impl FilingState {
    /// Returns `true` ONLY for `Draft`, `CLOSED`, and `CANCELLED` (audit F-03 / F-04).
    #[must_use]
    pub const fn can_remove_from_list(&self) -> bool {
        match self {
            Self::Draft => true,
            Self::Filed(meta) => !meta.status.is_protected_from_removal(),
        }
    }

    /// Returns the remote status if filed, or `None` if still a `Draft` (C-01A).
    #[must_use]
    pub const fn remote_status(&self) -> Option<FilingStatus> {
        match self {
            Self::Draft => None,
            Self::Filed(meta) => Some(meta.status),
        }
    }
}

/// Remote filing metadata tracked alongside a filed flight plan.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FiledPlanMeta {
    /// Provider / FSS flight-plan identifier.
    pub provider_plan_id: String,
    /// Current remote status (`PROPOSED`, `ACTIVE`, `OVERDUE`, `CLOSED`, `CANCELLED`).
    pub status: FilingStatus,
    /// Flight rules at filing time; locked forever once filed (C-18).
    pub filed_rules: FlightRules,
    /// ARTCC cutoff group governing IFR amend/cancel deadlines.
    pub artcc_group: ArtccCutoffGroup,
    /// True once ATC has taken over an IFR flight plan, locking all vendor edits (C-11B).
    pub atc_controlled: bool,
    /// Assigned discrete beacon/transponder code persisted for pilot retrieval (E-01).
    pub beacon_code: Option<String>,
    /// Recorded or assumed activation departure timestamp (UTC UNIX seconds, C-05A/C-06A).
    pub actual_departure_utc: Option<i64>,
    /// Arrival/landing description required when closing an `OVERDUE` VFR plan (C-14A/C-15A/F-02).
    pub close_arrival_location: Option<String>,
    /// True while Search & Rescue response is active (started on `OVERDUE`, stopped on `CLOSED`).
    pub sar_active: bool,
    /// Timestamp when the plan was filed (UTC UNIX seconds).
    pub filed_at_unix: i64,
    /// Timestamp when an IFR plan was transmitted to ATC (`Some(filed_at_unix)` immediately if <3h, C-08B).
    pub sent_to_atc_at_unix: Option<i64>,
    /// Monotonic remote revision number.
    pub server_version: u64,
    /// Flight Service `versionStamp` (17 digits) from the latest reply; required by Leidos to amend
    /// or activate. Kept as text: it does not fit a JavaScript number.
    #[serde(default)]
    pub version_stamp: Option<String>,
    /// Last snapshot received from the server, used as the base for 3-way merge (D-01).
    pub last_synced_snapshot: Box<IcaoFlightPlan>,
    /// Active weather/TFR/runway webhook alerts received for this plan (I-01).
    pub active_alerts: Vec<FlightPlanAlert>,
}

/// Action executed against a [`FlightPlanRecord`] through the lifecycle state machine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum FilingAction {
    /// File a `Draft` plan, transitioning it to `PROPOSED`.
    File {
        /// Provider plan identifier returned on acceptance.
        provider_plan_id: String,
        /// Optional discrete beacon code assigned at filing (E-01).
        beacon_code: Option<String>,
    },
    /// Amend a filed plan with `proposed_plan` (subject to rules lock C-18, ATC lock C-11B, ARTCC cutoff C-04B).
    Amend {
        /// Updated flight-plan payload.
        proposed_plan: Box<IcaoFlightPlan>,
    },
    /// Activate a `PROPOSED` VFR plan with an explicit or assumed departure time (C-05A, C-06A, C-09B).
    Activate {
        /// Actual or assumed future departure timestamp (UTC UNIX seconds).
        departure_utc_unix: i64,
    },
    /// Cancel a `PROPOSED` plan (subject to IFR cutoff C-06B and ATC lock C-11B).
    Cancel,
    /// Close an `ACTIVE` or `OVERDUE` VFR plan (`arrival_location` required if `OVERDUE`, C-14A/C-15A/F-02).
    Close {
        /// Plain-language landing location description (mandatory when closing `OVERDUE`).
        arrival_location: Option<String>,
    },
    /// Marks an IFR `PROPOSED` plan as taken over by ATC, locking vendor edits/cancel (C-11B).
    MarkAtcControlled {
        /// Whether ATC has activated the plan (`true` -> `ACTIVE`).
        activated_by_atc: bool,
    },
    /// Advances the clock to evaluate VFR auto-cancel (+2h ETD, C-12A) and auto-overdue (+30m ETA, C-13A).
    ApplyClockTick,
}

/// Applies `action` to `record` under `policy` at `now_unix`, returning the updated record or an actionable refusal.
///
/// # Errors
///
/// Returns [`FplError::Validation`] if validation fails or [`FplError::TransitionRefused`] if the transition is illegal.
pub fn apply_lifecycle_action(
    record: &FlightPlanRecord,
    action: FilingAction,
    policy: &dyn FilingPolicy,
    now_unix: i64,
) -> Result<FlightPlanRecord, FplError> {
    match action {
        FilingAction::File {
            provider_plan_id,
            beacon_code,
        } => handle_file(record, provider_plan_id, beacon_code, policy, now_unix),
        FilingAction::Amend { proposed_plan } => {
            handle_amend(record, *proposed_plan, policy, now_unix)
        }
        FilingAction::Activate { departure_utc_unix } => {
            handle_activate(record, departure_utc_unix, now_unix)
        }
        FilingAction::Cancel => handle_cancel(record, now_unix),
        FilingAction::Close { arrival_location } => {
            handle_close(record, arrival_location, now_unix)
        }
        FilingAction::MarkAtcControlled { activated_by_atc } => {
            handle_atc_takeover(record, activated_by_atc, now_unix)
        }
        FilingAction::ApplyClockTick => Ok(apply_clock_tick(record, now_unix)),
    }
}

fn handle_file(
    record: &FlightPlanRecord,
    provider_plan_id: String,
    beacon_code: Option<String>,
    policy: &dyn FilingPolicy,
    now_unix: i64,
) -> Result<FlightPlanRecord, FplError> {
    if !matches!(record.filing, FilingState::Draft) {
        return Err(FplError::TransitionRefused(
            "Only a draft flight plan can be filed; use Amend to update an existing filed plan."
                .to_owned(),
        ));
    }
    policy.ensure_valid(&record.plan, now_unix)?;
    Ok(install_filed(
        record,
        provider_plan_id,
        beacon_code,
        policy,
        now_unix,
    ))
}

/// Records `record` as filed under `provider_plan_id`, without re-checking it: used once Flight
/// Service has accepted the plan (its answer is authoritative; a local re-check a few seconds later
/// could refuse a plan that is in fact filed and lose its identifier).
#[must_use]
pub fn install_filed(
    record: &FlightPlanRecord,
    provider_plan_id: String,
    beacon_code: Option<String>,
    policy: &dyn FilingPolicy,
    now_unix: i64,
) -> FlightPlanRecord {
    let dep_utc = record
        .plan
        .departure_schedule
        .departure_utc_unix
        .unwrap_or(now_unix);
    let sent_to_atc_at_unix = if record.plan.flight_rules == FlightRules::Ifr
        && dep_utc.saturating_sub(now_unix) < THREE_HOURS_SECS
    {
        Some(now_unix)
    } else {
        None
    };
    let artcc_group = policy.artcc_group(&record.plan);
    let mut next = record.clone();
    next.filing = FilingState::Filed(FiledPlanMeta {
        provider_plan_id,
        status: FilingStatus::Proposed,
        filed_rules: record.plan.flight_rules,
        artcc_group,
        atc_controlled: false,
        beacon_code,
        actual_departure_utc: None,
        close_arrival_location: None,
        sar_active: false,
        filed_at_unix: now_unix,
        sent_to_atc_at_unix,
        server_version: 1,
        version_stamp: None,
        last_synced_snapshot: Box::new(record.plan.clone()),
        active_alerts: Vec::new(),
    });
    next.updated_at_unix = now_unix;
    next
}

fn handle_amend(
    record: &FlightPlanRecord,
    proposed: IcaoFlightPlan,
    policy: &dyn FilingPolicy,
    now_unix: i64,
) -> Result<FlightPlanRecord, FplError> {
    let FilingState::Filed(meta) = &record.filing else {
        let mut next = record.clone();
        next.plan = proposed;
        next.updated_at_unix = now_unix;
        return Ok(next);
    };
    if meta.status.is_terminal() {
        return Err(FplError::TransitionRefused(format!(
            "A {} flight plan cannot be amended.",
            status_label(meta.status)
        )));
    }
    // C-18: Flight rules cannot switch between VFR and IFR after filing.
    if proposed.flight_rules != meta.filed_rules {
        return Err(FplError::TransitionRefused(format!(
            "Flight rules cannot be changed from {} to {} once a flight plan has been filed.",
            meta.filed_rules.as_str(),
            proposed.flight_rules.as_str()
        )));
    }
    if meta.filed_rules == FlightRules::Ifr {
        if meta.atc_controlled || meta.status != FilingStatus::Proposed {
            return Err(FplError::TransitionRefused(
                "This IFR flight plan has already been taken over by ATC and can no longer be amended."
                    .to_owned(),
            ));
        }
        let dep_utc = record
            .plan
            .departure_schedule
            .departure_utc_unix
            .unwrap_or(now_unix);
        let lead = dep_utc.saturating_sub(now_unix);
        let cutoff = meta.artcc_group.amend_cutoff_secs();
        if lead < cutoff {
            return Err(FplError::TransitionRefused(format!(
                "IFR flight plans cannot be amended inside the {} cutoff window ({} min remaining, {} min required).",
                meta.artcc_group.display_name(),
                lead / 60,
                cutoff / 60
            )));
        }
    } else if !matches!(meta.status, FilingStatus::Proposed | FilingStatus::Active) {
        return Err(FplError::TransitionRefused(format!(
            "A {} VFR flight plan cannot be amended.",
            status_label(meta.status)
        )));
    }

    policy.ensure_valid(&proposed, now_unix)?;
    let mut next = record.clone();
    let mut next_meta = meta.clone();
    next_meta.server_version = next_meta.server_version.wrapping_add(1);
    next_meta.last_synced_snapshot = Box::new(proposed.clone());
    next.plan = proposed;
    next.filing = FilingState::Filed(next_meta);
    next.updated_at_unix = now_unix;
    Ok(next)
}

fn handle_activate(
    record: &FlightPlanRecord,
    departure_utc_unix: i64,
    now_unix: i64,
) -> Result<FlightPlanRecord, FplError> {
    let FilingState::Filed(meta) = &record.filing else {
        return Err(FplError::TransitionRefused(
            "File the flight plan before activating it.".to_owned(),
        ));
    };
    if meta.filed_rules == FlightRules::Ifr {
        return Err(FplError::TransitionRefused(
            "Only Air Traffic Control can activate an IFR flight plan (C-09B).".to_owned(),
        ));
    }
    if meta.status != FilingStatus::Proposed {
        return Err(FplError::TransitionRefused(format!(
            "Only a PROPOSED VFR flight plan can be activated; current status is {}.",
            status_label(meta.status)
        )));
    }
    if departure_utc_unix < now_unix.saturating_sub(30 * 60) {
        return Err(FplError::TransitionRefused(
            "VFR activation departure time cannot be more than 30 minutes in the past (C-05A)."
                .to_owned(),
        ));
    }
    let mut next = record.clone();
    let mut next_meta = meta.clone();
    next_meta.status = FilingStatus::Active;
    next_meta.actual_departure_utc = Some(departure_utc_unix);
    next_meta.server_version = next_meta.server_version.wrapping_add(1);
    next.plan.departure_schedule.departure_utc_unix = Some(departure_utc_unix);
    next.filing = FilingState::Filed(next_meta);
    next.updated_at_unix = now_unix;
    Ok(next)
}

fn handle_cancel(record: &FlightPlanRecord, now_unix: i64) -> Result<FlightPlanRecord, FplError> {
    let FilingState::Filed(meta) = &record.filing else {
        return Err(FplError::TransitionRefused(
            "A draft flight plan has not been filed; delete it instead of cancelling.".to_owned(),
        ));
    };
    if meta.status != FilingStatus::Proposed {
        let hint = if meta.status == FilingStatus::Active && meta.filed_rules == FlightRules::Vfr {
            " Use Close instead to close an active VFR flight plan."
        } else {
            ""
        };
        return Err(FplError::TransitionRefused(format!(
            "Only a PROPOSED flight plan can be cancelled; current status is {}.{}",
            status_label(meta.status),
            hint
        )));
    }
    if meta.filed_rules == FlightRules::Ifr {
        if meta.atc_controlled {
            return Err(FplError::TransitionRefused(
                "This IFR flight plan has been taken over by ATC and can no longer be cancelled here."
                    .to_owned(),
            ));
        }
        let dep_utc = record
            .plan
            .departure_schedule
            .departure_utc_unix
            .unwrap_or(now_unix);
        let lead = dep_utc.saturating_sub(now_unix);
        let cutoff = meta.artcc_group.cancel_cutoff_secs();
        if lead <= cutoff {
            return Err(FplError::TransitionRefused(format!(
                "IFR flight plans cannot be cancelled within the {} deadline ({} min remaining).",
                meta.artcc_group.display_name(),
                lead / 60
            )));
        }
    }
    let mut next = record.clone();
    let mut next_meta = meta.clone();
    next_meta.status = FilingStatus::Cancelled;
    next_meta.sar_active = false;
    next_meta.server_version = next_meta.server_version.wrapping_add(1);
    next.filing = FilingState::Filed(next_meta);
    next.updated_at_unix = now_unix;
    Ok(next)
}

fn handle_close(
    record: &FlightPlanRecord,
    arrival_location: Option<String>,
    now_unix: i64,
) -> Result<FlightPlanRecord, FplError> {
    let FilingState::Filed(meta) = &record.filing else {
        return Err(FplError::TransitionRefused(
            "A draft flight plan cannot be closed.".to_owned(),
        ));
    };
    if meta.filed_rules == FlightRules::Ifr {
        return Err(FplError::TransitionRefused(
            "Only Air Traffic Control can close an IFR flight plan (C-10B).".to_owned(),
        ));
    }
    match meta.status {
        FilingStatus::Active => {}
        FilingStatus::Overdue => {
            let trimmed = arrival_location.as_deref().map(str::trim).unwrap_or("");
            if trimmed.is_empty() {
                return Err(FplError::TransitionRefused(
                    "Closing an OVERDUE flight plan requires describing where the aircraft actually landed."
                        .to_owned(),
                ));
            }
        }
        FilingStatus::Proposed => {
            return Err(FplError::TransitionRefused(
                "A PROPOSED flight plan has not been activated and cannot be closed; use Cancel instead."
                    .to_owned(),
            ));
        }
        other => {
            return Err(FplError::TransitionRefused(format!(
                "A {} flight plan cannot be closed.",
                status_label(other)
            )));
        }
    }
    let mut next = record.clone();
    let mut next_meta = meta.clone();
    next_meta.status = FilingStatus::Closed;
    next_meta.sar_active = false;
    next_meta.close_arrival_location = arrival_location
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    next_meta.server_version = next_meta.server_version.wrapping_add(1);
    next.filing = FilingState::Filed(next_meta);
    next.updated_at_unix = now_unix;
    Ok(next)
}

fn handle_atc_takeover(
    record: &FlightPlanRecord,
    activated_by_atc: bool,
    now_unix: i64,
) -> Result<FlightPlanRecord, FplError> {
    let FilingState::Filed(meta) = &record.filing else {
        return Err(FplError::TransitionRefused(
            "Cannot mark a draft plan as ATC-controlled.".to_owned(),
        ));
    };
    if meta.filed_rules != FlightRules::Ifr {
        return Err(FplError::TransitionRefused(
            "Only IFR flight plans transition to ATC control.".to_owned(),
        ));
    }
    let mut next = record.clone();
    let mut next_meta = meta.clone();
    next_meta.atc_controlled = true;
    if activated_by_atc && next_meta.status == FilingStatus::Proposed {
        next_meta.status = FilingStatus::Active;
    }
    next_meta.server_version = next_meta.server_version.wrapping_add(1);
    next.filing = FilingState::Filed(next_meta);
    next.updated_at_unix = now_unix;
    Ok(next)
}

const fn status_label(status: FilingStatus) -> &'static str {
    match status {
        FilingStatus::Proposed => "PROPOSED",
        FilingStatus::Active => "ACTIVE",
        FilingStatus::Overdue => "OVERDUE",
        FilingStatus::Closed => "CLOSED",
        FilingStatus::Cancelled => "CANCELLED",
    }
}
