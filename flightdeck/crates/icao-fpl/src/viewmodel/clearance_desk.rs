//! Headless ViewModel for requesting, reviewing, and loading a departure clearance.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::clearance::{
    ClearanceDesk, ClearanceError, ClearanceEvent, ClearanceFlight, ClearancePhase,
    DepartureClearance, ExpiryReason, FiledPlanComparison, FrequencyKhz, HeldClearance,
    IneligibleReason, PlanChange, RequestWindow, RequestWindowPolicy, RevisionDiff, VoiceContact,
    zulu_text,
};
use crate::plan::{AirwayPoints, FlightPlanRecord, no_airways};
use crate::viewmodel::ActionCapability;

/// Shown when no contact is known. Naming a number or frequency here would be a guess.
const VOICE_FALLBACK: &str =
    "Contact clearance delivery, or the facility the Chart Supplement lists for this airport.";

/// Complete headless ViewModel of the clearance screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearanceDeskState {
    /// Facts the reducer works from. A UI hands them back unchanged and reads the fields below.
    pub desk: ClearanceDesk,
    /// Where the flight stands.
    pub phase: ClearancePhase,
    /// Title line for the phase.
    pub headline: String,
    /// Explanation or next step.
    pub detail: Option<String>,
    /// The newest accepted clearance, kept for display in every phase once there is one.
    pub clearance: Option<DepartureClearance>,
    /// True when [`Self::clearance`] was not issued by ATC. The UI must say so next to it.
    pub is_simulated: bool,
    /// Parts of the plan that no longer agree with the clearance.
    pub plan_changes: Vec<PlanChange>,
    /// Warning text for [`Self::plan_changes`].
    pub plan_change_warning: Option<String>,
    /// The clearance against the filed plan.
    pub filed_comparison: Option<FiledPlanComparison>,
    /// The clearance against the revision it replaced.
    pub revision_diff: Option<RevisionDiff>,
    /// Request window for the present departure time.
    pub window: Option<RequestWindow>,
    /// How to get the clearance by voice. Present in every phase.
    pub voice: VoiceAlternative,
    /// "Request clearance" button.
    pub request: ActionCapability,
    /// "Accept" button.
    pub acknowledge: ActionCapability,
    /// "Load to standby" button.
    pub load_standby: ActionCapability,
    /// Why the last event was refused. Survives background events, so the pilot has time to read
    /// it.
    pub rejection: Option<ClearanceRejection>,
}

/// Voice contact with a sentence that is never empty.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceAlternative {
    /// What to do, in words.
    pub instruction: String,
    /// Radio frequency in kHz, if known.
    pub frequency_khz: Option<FrequencyKhz>,
    /// Telephone number, if known.
    pub phone: Option<String>,
}

/// A refused event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearanceRejection {
    /// Stable identifier (`callsignMismatch`, `staleRevision`, …).
    pub code: String,
    /// Plain-language reason.
    pub message: String,
}

impl From<&ClearanceError> for ClearanceRejection {
    fn from(error: &ClearanceError) -> Self {
        Self {
            code: error.code().to_owned(),
            message: error.to_string(),
        }
    }
}

impl ClearanceDeskState {
    /// Opens the clearance screen for `record`.
    #[must_use]
    pub fn new(record: &FlightPlanRecord, policy: RequestWindowPolicy, now_unix: i64) -> Self {
        let desk = ClearanceDesk::new(ClearanceFlight::from_record(record), policy);
        Self::render(desk, None, now_unix, &no_airways)
    }

    /// Applies one event and recomputes everything shown. A refused event leaves the desk as it
    /// was and is reported in [`Self::rejection`].
    #[must_use]
    pub fn reduce(self, event: ClearanceEvent, now_unix: i64, airways: &AirwayPoints<'_>) -> Self {
        let kept = match event {
            ClearanceEvent::Tick | ClearanceEvent::AvailabilityChanged { .. } => self.rejection,
            _ => None,
        };
        match self.desk.apply(event, now_unix, airways) {
            Ok(desk) => Self::render(desk, kept, now_unix, airways),
            Err(refusal) => Self::render(self.desk, Some((&refusal).into()), now_unix, airways),
        }
    }

    fn render(
        desk: ClearanceDesk,
        rejection: Option<ClearanceRejection>,
        now_unix: i64,
        airways: &AirwayPoints<'_>,
    ) -> Self {
        let phase = desk.phase(now_unix);
        let plan_changes = desk.plan_changes();
        let held = desk.held();
        let clearance = held.map(|h| h.clearance.clone());
        let is_simulated = clearance.as_ref().is_some_and(|c| c.is_simulated);
        let (headline, detail) = phase_text(&phase, held);
        let refusal = desk.check_requestable(now_unix).err();
        Self {
            headline,
            detail,
            is_simulated,
            plan_change_warning: change_warning(&plan_changes),
            plan_changes,
            filed_comparison: held.map(|held| held.against_filed_plan(airways)),
            revision_diff: held.and_then(|held| held.against_previous(airways)),
            window: desk.window(),
            voice: VoiceAlternative::from_contact(desk.availability().voice()),
            request: capability(
                "request",
                "Request clearance",
                refusal.map(|r| r.to_string()),
            ),
            acknowledge: capability("acknowledge", "Accept", why_not_acknowledge(&phase, &desk)),
            load_standby: capability(
                "loadStandby",
                "Load to standby",
                why_not_load(&phase, &desk),
            ),
            rejection,
            clearance,
            phase,
            desk,
        }
    }
}

impl VoiceAlternative {
    fn from_contact(contact: Option<&VoiceContact>) -> Self {
        let frequency_khz = contact.and_then(|c| c.frequency_khz);
        let phone = contact.and_then(|c| c.phone.clone());
        let facility = contact
            .and_then(|c| c.facility.as_deref())
            .unwrap_or("clearance delivery");
        let instruction = match (frequency_khz, &phone) {
            (Some(khz), Some(phone)) => format!("Contact {facility} on {khz}, or call {phone}."),
            (Some(khz), None) => format!("Contact {facility} on {khz}."),
            (None, Some(phone)) => format!("Call {facility} at {phone}."),
            (None, None) => contact.and_then(|c| c.facility.as_ref()).map_or_else(
                || VOICE_FALLBACK.to_owned(),
                |facility| format!("Contact {facility}."),
            ),
        };
        Self {
            instruction,
            frequency_khz,
            phone,
        }
    }
}

fn capability(action: &str, label: &str, disabled_reason: Option<String>) -> ActionCapability {
    ActionCapability {
        action: action.to_owned(),
        label: label.to_owned(),
        enabled: disabled_reason.is_none(),
        refused: false,
        disabled_reason,
    }
}

fn why_not_acknowledge(phase: &ClearancePhase, desk: &ClearanceDesk) -> Option<String> {
    match phase {
        ClearancePhase::Received | ClearancePhase::Superseded { .. } => addressee_refusal(desk),
        ClearancePhase::Acknowledged { .. } => Some("Already accepted.".to_owned()),
        ClearancePhase::Expired { .. } if desk.held().is_some() => {
            Some(ClearanceError::Expired.to_string())
        }
        _ => Some(ClearanceError::NothingToAcknowledge.to_string()),
    }
}

fn why_not_load(phase: &ClearancePhase, desk: &ClearanceDesk) -> Option<String> {
    match phase {
        ClearancePhase::Acknowledged { .. } => addressee_refusal(desk),
        ClearancePhase::Expired { .. } if desk.held().is_some() => {
            Some(ClearanceError::Expired.to_string())
        }
        _ => Some(ClearanceError::NotAcknowledged.to_string()),
    }
}

fn addressee_refusal(desk: &ClearanceDesk) -> Option<String> {
    desk.held()
        .and_then(|held| desk.flight().check_addressed(&held.clearance).err())
        .map(|refusal| refusal.to_string())
}

fn phase_text(phase: &ClearancePhase, held: Option<&HeldClearance>) -> (String, Option<String>) {
    let revision = held.map_or(0, |h| h.clearance.revision);
    let (headline, detail) = match phase {
        ClearancePhase::NotEligible { reason } => not_eligible_text(*reason),
        ClearancePhase::AvailabilityUnknown => (
            "Data clearance not confirmed",
            Some("It is not known whether this airport delivers clearances by data.".to_owned()),
        ),
        ClearancePhase::NotOffered => (
            "Clearance by voice only",
            Some("This app cannot get a clearance by data at this airport.".to_owned()),
        ),
        ClearancePhase::TooEarly { opens_at_unix } => (
            "Too early to request",
            Some(format!("Requests open at {}.", zulu_text(*opens_at_unix))),
        ),
        ClearancePhase::ReadyToRequest { closes_at_unix } => (
            "Ready to request",
            Some(format!("Requests close at {}.", zulu_text(*closes_at_unix))),
        ),
        ClearancePhase::Requested { requested_at_unix } => (
            "Clearance requested",
            Some(format!("Sent at {}.", zulu_text(*requested_at_unix))),
        ),
        ClearancePhase::Received => (
            "Clearance received",
            Some("Review it, then accept.".to_owned()),
        ),
        ClearancePhase::Superseded { previous_revision } => (
            "Clearance changed",
            Some(format!(
                "Revision {revision} replaces revision {previous_revision}. Review the changes, then accept."
            )),
        ),
        ClearancePhase::Acknowledged {
            acknowledged_at_unix,
        } => (
            "Clearance accepted",
            Some(format!(
                "Revision {revision} accepted at {}.",
                zulu_text(*acknowledged_at_unix)
            )),
        ),
        ClearancePhase::Expired {
            reason,
            expired_at_unix,
        } => expired_text(*reason, *expired_at_unix, held.is_some()),
        ClearancePhase::Failed { reason, .. } => ("Request failed", Some(reason.clone())),
    };
    (headline.to_owned(), detail)
}

fn not_eligible_text(reason: IneligibleReason) -> (&'static str, Option<String>) {
    let (headline, detail) = match reason {
        IneligibleReason::NotIfr => (
            "Not an IFR flight plan",
            "Only IFR flights receive a departure clearance.",
        ),
        IneligibleReason::NotFiled => (
            "Flight plan not filed",
            "ATC issues a clearance only for a filed flight plan.",
        ),
        IneligibleReason::MissingDeparture => {
            ("Flight plan incomplete", "Enter a departure airport.")
        }
        IneligibleReason::MissingDepartureTime => {
            ("Flight plan incomplete", "Enter a departure time.")
        }
    };
    (headline, Some(detail.to_owned()))
}

/// The desk cannot tell whether the aircraft has left, so the text states the limit and does not
/// claim that an accepted clearance was never used.
fn expired_text(
    reason: ExpiryReason,
    expired_at_unix: i64,
    has_clearance: bool,
) -> (&'static str, Option<String>) {
    let at = zulu_text(expired_at_unix);
    match (reason, has_clearance) {
        (ExpiryReason::VoidTimePassed, _) => (
            "Clearance void time passed",
            Some(format!("Void if not off by {at}.")),
        ),
        (ExpiryReason::WindowClosed, true) => (
            "Clearance no longer current",
            Some(format!("It lapsed at {at} if not used.")),
        ),
        (ExpiryReason::WindowClosed, false) => (
            "Request window closed",
            Some(format!("Requests closed at {at}.")),
        ),
    }
}

fn change_warning(changes: &[PlanChange]) -> Option<String> {
    if changes.is_empty() {
        return None;
    }
    let names: Vec<&str> = changes
        .iter()
        .map(|change| match change {
            PlanChange::Callsign => "callsign",
            PlanChange::Departure => "departure airport",
            PlanChange::FlightRules => "flight rules",
            PlanChange::Destination => "destination",
            PlanChange::Route => "route",
            PlanChange::CruiseAltitude => "altitude",
            PlanChange::DepartureTime => "departure time",
        })
        .collect();
    Some(format!(
        "The flight plan has changed since this clearance: {}. Confirm the clearance with ATC.",
        names.join(", ")
    ))
}
