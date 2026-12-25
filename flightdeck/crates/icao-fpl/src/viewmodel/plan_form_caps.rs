//! Action capability matrix computation for [`super::plan_form::FlightPlanFormState`].

use crate::error::ValidationIssue;
use crate::icao::FlightRules;
use crate::lifecycle::cutoffs::cutoff_refusal;
use crate::lifecycle::{ArtccCutoffGroup, FilingState, FilingStatus};
use crate::plan::FlightPlanRecord;
use crate::viewmodel::plan_form::ActionCapability;

/// Computes enabled/disabled action buttons and human-readable reasons for `record`.
#[must_use]
pub fn compute_capabilities(
    record: &FlightPlanRecord,
    auth_blocked: &Option<String>,
    issues: &[ValidationIssue],
    now_unix: i64,
) -> Vec<ActionCapability> {
    let has_err = issues
        .iter()
        .any(|i| i.severity == crate::error::ValidationSeverity::Error);
    let first_err = issues.first().map(|i| i.message.clone());
    let is_draft = matches!(record.filing, FilingState::Draft);
    let status = record.filing.remote_status();
    let is_vfr = record.plan.flight_rules == FlightRules::Vfr;
    let atc_locked = matches!(&record.filing, FilingState::Filed(m) if m.atc_controlled);
    let dep_utc = record
        .plan
        .departure_schedule
        .departure_utc_unix
        .unwrap_or(now_unix);
    let lead = dep_utc.saturating_sub(now_unix);
    let artcc = match &record.filing {
        FilingState::Filed(m) => m.artcc_group,
        FilingState::Draft => record.plan.artcc_cutoff_override.unwrap_or_else(|| {
            ArtccCutoffGroup::infer_from_departure(record.plan.departure.as_ref())
        }),
    };

    let mut caps = vec![
        ActionCapability {
            action: "brief".to_owned(),
            label: "Get Briefing".to_owned(),
            enabled: auth_blocked.is_none()
                && record.plan.departure.is_some()
                && record.plan.destination.is_some(),
            refused: false,
            disabled_reason: auth_blocked.clone().or_else(|| {
                (record.plan.departure.is_none() || record.plan.destination.is_none())
                    .then(|| "Enter departure and destination first.".to_owned())
            }),
        },
        ActionCapability {
            action: "file".to_owned(),
            label: "File Flight Plan".to_owned(),
            enabled: auth_blocked.is_none() && is_draft && !has_err,
            refused: false,
            disabled_reason: auth_blocked
                .clone()
                .or_else(|| (!is_draft).then(|| "Already filed.".to_owned()))
                .or_else(|| first_err.clone()),
        },
        amend_capability(
            auth_blocked,
            has_err,
            atc_locked,
            is_vfr,
            status,
            lead,
            artcc,
            first_err,
        ),
    ];
    caps.extend(vfr_ifr_transition_caps(
        auth_blocked,
        is_vfr,
        status,
        atc_locked,
        lead,
        artcc,
    ));
    caps
}

/// Takes the steps away that would send a plan which Flight Service must not get, and says why.
/// Steps that are past or not yet due keep their own reason.
pub(super) fn refuse_online(
    capabilities: &mut [ActionCapability],
    record: &FlightPlanRecord,
    refusal: &str,
) {
    let is_with_atc = matches!(&record.filing, FilingState::Filed(meta) if meta.atc_controlled);
    let next: &[&str] = match record.filing.remote_status() {
        None => &["file"],
        Some(_) if is_with_atc => &[],
        Some(FilingStatus::Proposed) if record.plan.flight_rules == FlightRules::Vfr => {
            &["amend", "activate"]
        }
        Some(FilingStatus::Proposed | FilingStatus::Active) => &["amend"],
        Some(_) => &[],
    };
    for capability in capabilities {
        if next.contains(&capability.action.as_str()) {
            capability.enabled = false;
            capability.refused = true;
            capability.disabled_reason = Some(refusal.to_owned());
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn amend_capability(
    auth_blocked: &Option<String>,
    has_err: bool,
    atc_locked: bool,
    is_vfr: bool,
    status: Option<FilingStatus>,
    lead: i64,
    artcc: ArtccCutoffGroup,
    first_err: Option<String>,
) -> ActionCapability {
    let can_amend = auth_blocked.is_none()
        && !has_err
        && !atc_locked
        && ((is_vfr && matches!(status, Some(FilingStatus::Proposed | FilingStatus::Active)))
            || (!is_vfr
                && status == Some(FilingStatus::Proposed)
                && lead >= artcc.amend_cutoff_secs()));
    ActionCapability {
        action: "amend".to_owned(),
        label: "Amend".to_owned(),
        enabled: can_amend,
        refused: false,
        disabled_reason: auth_blocked.clone().or_else(|| {
            if atc_locked {
                Some("Locked by ATC.".to_owned())
            } else if status.is_none() {
                Some("File the draft before amending.".to_owned())
            } else if status.is_some_and(FilingStatus::is_terminal) {
                Some("Closed or cancelled plans cannot be amended.".to_owned())
            } else if is_vfr && status == Some(FilingStatus::Overdue) {
                Some(
                    "An OVERDUE VFR plan cannot be amended; close it with arrival location."
                        .to_owned(),
                )
            } else if !is_vfr
                && status == Some(FilingStatus::Proposed)
                && lead < artcc.amend_cutoff_secs()
            {
                Some(cutoff_refusal("amended", artcc.amend_cutoff_secs(), lead))
            } else {
                first_err
            }
        }),
    }
}

fn vfr_ifr_transition_caps(
    auth_blocked: &Option<String>,
    is_vfr: bool,
    status: Option<FilingStatus>,
    atc_locked: bool,
    lead: i64,
    artcc: ArtccCutoffGroup,
) -> Vec<ActionCapability> {
    let can_activate = auth_blocked.is_none() && is_vfr && status == Some(FilingStatus::Proposed);
    let can_cancel = auth_blocked.is_none()
        && status == Some(FilingStatus::Proposed)
        && !atc_locked
        && (is_vfr || lead > artcc.cancel_cutoff_secs());
    let can_close = auth_blocked.is_none()
        && is_vfr
        && matches!(status, Some(FilingStatus::Active | FilingStatus::Overdue));
    vec![
        ActionCapability {
            action: "activate".to_owned(),
            label: "Activate".to_owned(),
            enabled: can_activate,
            refused: false,
            disabled_reason: auth_blocked.clone().or_else(|| {
                if !is_vfr {
                    Some("Only ATC can activate an IFR flight plan.".to_owned())
                } else if status != Some(FilingStatus::Proposed) {
                    Some("Only PROPOSED VFR plans can be activated.".to_owned())
                } else {
                    None
                }
            }),
        },
        ActionCapability {
            action: "cancel".to_owned(),
            label: "Cancel".to_owned(),
            enabled: can_cancel,
            refused: false,
            disabled_reason: auth_blocked.clone().or_else(|| {
                if atc_locked {
                    Some("Locked by ATC.".to_owned())
                } else if status != Some(FilingStatus::Proposed) {
                    Some("Only PROPOSED plans can be cancelled.".to_owned())
                } else if !is_vfr && lead <= artcc.cancel_cutoff_secs() {
                    Some(cutoff_refusal(
                        "cancelled",
                        artcc.cancel_cutoff_secs(),
                        lead,
                    ))
                } else {
                    None
                }
            }),
        },
        ActionCapability {
            action: "close".to_owned(),
            label: "Close".to_owned(),
            enabled: can_close,
            refused: false,
            disabled_reason: auth_blocked.clone().or_else(|| {
                if !is_vfr {
                    Some("Only ATC can close an IFR flight plan.".to_owned())
                } else if !matches!(status, Some(FilingStatus::Active | FilingStatus::Overdue)) {
                    Some("Only ACTIVE or OVERDUE VFR plans can be closed.".to_owned())
                } else {
                    None
                }
            }),
        },
    ]
}
