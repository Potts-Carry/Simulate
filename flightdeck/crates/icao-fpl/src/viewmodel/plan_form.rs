//! Headless ViewModel & reducer for ICAO Flight Plan filing/amending form (Groups A–H).

pub mod actions;
mod field18_actions;
mod standby;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::error::{ValidationField, ValidationIssue};
use crate::icao::{AerodromeLocation, DurationHm, FlightRules, Item7AircraftId};
use crate::identity::AuthSessionGate;
use crate::lifecycle::FilingState;
use crate::plan::FlightPlanRecord;
use crate::policy::{DcFrzRoute, FaaFssPolicy, FilingPolicy};
use crate::vehicle::AircraftTypeDesignator;
use crate::viewmodel::dc_frz::{DcFrzFilingView, dc_frz_view};
use crate::viewmodel::plan_form_caps::compute_capabilities;
use crate::viewmodel::plan_form_caps::refuse_online;

pub use actions::FlightPlanFormAction;

/// Capability of one lifecycle action button rendered by thin UIs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionCapability {
    /// Action identifier (`"file"`, `"amend"`, `"activate"`, `"cancel"`, `"close"`, `"brief"`).
    pub action: String,
    /// Human-readable button label.
    pub label: String,
    /// True when the action is allowed in the current state & auth context.
    pub enabled: bool,
    /// True when Flight Service must not get this plan, so that neither signing in nor another entry
    /// in the form helps.
    pub refused: bool,
    /// Explanation shown when disabled (C-03, H-03).
    pub disabled_reason: Option<String>,
}

/// Complete headless ViewModel for an ICAO Flight Plan form.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlightPlanFormState {
    /// Underlying flight-plan record.
    pub record: FlightPlanRecord,
    /// Active authentication state (H-03).
    pub auth_gate: AuthSessionGate,
    /// Non-empty message when signed out/expired, blocking briefing and filing (H-03).
    pub auth_blocked_reason: Option<String>,
    /// True ONLY while the plan is a `Draft` (C-18: locked after filing).
    pub can_edit_flight_rules: bool,
    /// True ONLY when `flight_rules == Ifr` (B-05: allows `VFR/nnn` DC SFRA level).
    pub allow_vfr_nnn_level: bool,
    /// Level that changes an IFR plan between `Annn` and `VFR/nnn` at the same altitude.
    #[serde(default)]
    pub other_vfr_level: Option<String>,
    /// Dynamic Field 18 prompts driven by `ZZZZ`/`AFIL`/callsign entries (B-02, B-03, B-04).
    pub requires_dep_field18: bool,
    /// Dynamic `DEST/` prompt (B-02).
    pub requires_dest_field18: bool,
    /// Dynamic `ALTN/` prompt (B-02).
    pub requires_altn_field18: bool,
    /// Dynamic `TYP/` prompt (B-03).
    pub requires_typ_field18: bool,
    /// Dynamic `REG/` prompt when Item 7 is a callsign (B-04).
    pub requires_reg_field18: bool,
    /// Live encoded Field 10a preview.
    pub encoded_10a: String,
    /// Live encoded Field 10b preview.
    pub encoded_10b: String,
    /// Live canonical Field 18 preview (`"0"` if empty, G-02).
    pub encoded_field18: String,
    /// Zulu `HHMM` & ISO-8601 departure preview (B-06).
    pub zulu_departure_preview: Option<String>,
    /// Local `MM/DD/YYYY HHMM` departure preview.
    pub local_departure_preview: Option<String>,
    /// Clear separation hint for G-01.
    pub field18_rmk_hint: String,
    /// Clear separation hint for G-01.
    pub supplemental_rmk_hint: String,
    /// Action capabilities derived strictly from Rust lifecycle & auth rules.
    pub capabilities: Vec<ActionCapability>,
    /// All active validation issues.
    pub issues: Vec<ValidationIssue>,
    /// True when a standby / preview plan slot is currently staged on the record.
    #[serde(default)]
    pub has_standby: bool,
    /// Active validation issues for the staged standby plan.
    #[serde(default)]
    pub standby_issues: Vec<ValidationIssue>,
    /// Concise diff summary between the active and standby plans.
    #[serde(default)]
    pub standby_diff_summary: Vec<String>,
    /// True when the record is filed and has unfiled operational edits relative to the filed snapshot.
    #[serde(default)]
    pub has_unfiled_local_changes: bool,
    /// Concise diff summary between the last synced filed snapshot and the active plan.
    #[serde(default)]
    pub filed_diff_summary: Vec<String>,
    /// Filing by phone, when the plan enters the DC FRZ.
    #[serde(default)]
    pub dc_frz: Option<DcFrzFilingView>,
}

impl FlightPlanFormState {
    /// Initializes a form view state from `record`, `auth_gate`, and `now_unix`, for a caller that
    /// does not know where the points of the route are.
    #[must_use]
    pub fn new(record: FlightPlanRecord, auth_gate: AuthSessionGate, now_unix: i64) -> Self {
        Self::for_route(record, auth_gate, DcFrzRoute::default(), now_unix)
    }

    /// Initializes a form view state for a `record` whose route was measured against the DC FRZ.
    #[must_use]
    pub fn for_route(
        record: FlightPlanRecord,
        auth_gate: AuthSessionGate,
        dc_frz: DcFrzRoute,
        now_unix: i64,
    ) -> Self {
        let record = crate::lifecycle::apply_clock_tick(&record, now_unix);
        let mut state = Self {
            record,
            auth_gate,
            auth_blocked_reason: None,
            can_edit_flight_rules: true,
            allow_vfr_nnn_level: false,
            other_vfr_level: None,
            requires_dep_field18: false,
            requires_dest_field18: false,
            requires_altn_field18: false,
            requires_typ_field18: false,
            requires_reg_field18: false,
            encoded_10a: String::new(),
            encoded_10b: String::new(),
            encoded_field18: String::new(),
            zulu_departure_preview: None,
            local_departure_preview: None,
            field18_rmk_hint: "Sent to ATC with the flight plan.".to_owned(),
            supplemental_rmk_hint: "Kept by Flight Service for a search. Not sent to ATC."
                .to_owned(),
            capabilities: Vec::new(),
            issues: Vec::new(),
            has_standby: false,
            standby_issues: Vec::new(),
            standby_diff_summary: Vec::new(),
            has_unfiled_local_changes: false,
            filed_diff_summary: Vec::new(),
            dc_frz: None,
        };
        state.recompute(dc_frz, now_unix);
        state
    }

    /// Applies `action` deterministically and recomputes all derived capabilities and validation.
    ///
    /// The result may have another route, which nobody has measured yet. [`Self::for_route`] does
    /// that with the new record.
    #[must_use]
    pub fn reduce(mut self, action: FlightPlanFormAction, now_unix: i64) -> Self {
        actions::apply_form_action(&mut self.record, &mut self.auth_gate, action, now_unix);
        self.recompute(DcFrzRoute::default(), now_unix);
        self
    }

    fn recompute(&mut self, dc_frz: DcFrzRoute, now_unix: i64) {
        let plan = &self.record.plan;
        let f18 = plan.effective_field18(now_unix);
        self.auth_blocked_reason = self
            .auth_gate
            .require_authenticated(now_unix)
            .err()
            .map(|e| e.to_string());
        self.can_edit_flight_rules = matches!(self.record.filing, FilingState::Draft);
        self.allow_vfr_nnn_level = plan.flight_rules == FlightRules::Ifr;
        self.other_vfr_level = plan
            .cruising_level
            .other_vfr_form()
            .filter(|_| self.allow_vfr_nnn_level)
            .map(|level| level.to_icao());
        self.requires_dep_field18 = plan
            .departure
            .as_ref()
            .is_some_and(AerodromeLocation::requires_field18_detail);
        self.requires_dest_field18 = plan
            .destination
            .as_ref()
            .is_some_and(AerodromeLocation::requires_field18_detail);
        self.requires_altn_field18 = plan
            .alternate_1
            .as_ref()
            .is_some_and(AerodromeLocation::requires_field18_detail)
            || plan
                .alternate_2
                .as_ref()
                .is_some_and(AerodromeLocation::requires_field18_detail);
        self.requires_typ_field18 =
            matches!(plan.aircraft_type, AircraftTypeDesignator::Zzzz { .. });
        self.requires_reg_field18 = matches!(plan.aircraft_id, Item7AircraftId::Callsign { .. });
        self.encoded_10a = plan.encoded_field_10a(now_unix);
        self.encoded_10b = plan.encoded_field_10b();
        self.encoded_field18 = f18.format_canonical();
        self.zulu_departure_preview = plan
            .departure_schedule
            .zulu_hhmm_and_iso()
            .map(|(h, iso)| format!("{h}Z ({iso})"));
        self.local_departure_preview = plan
            .departure_schedule
            .local_mmddyyyy_hhmm()
            .map(|(d, t)| format!("{d} {t} {}", plan.departure_schedule.tz_label));
        let policy = FaaFssPolicy { dc_frz };
        self.issues = policy.validate(plan, now_unix);
        if let Some(warning) = fuel_reserve_warning(plan) {
            self.issues.push(warning);
        }
        self.has_standby = self.record.standby.is_some();
        self.standby_issues = self
            .record
            .standby
            .as_ref()
            .map(|slot| FaaFssPolicy::default().validate(&slot.plan, now_unix))
            .unwrap_or_default();
        self.standby_diff_summary = self.record.standby_diff_summary();
        self.has_unfiled_local_changes = self.record.has_unfiled_local_changes();
        self.filed_diff_summary = self.record.filed_diff_summary();
        self.dc_frz = dc_frz_view(&self.record, dc_frz, &self.issues);
        self.capabilities = compute_capabilities(
            &self.record,
            &self.auth_blocked_reason,
            &self.issues,
            now_unix,
        );
        if let Some(refusal) = policy.online_refusal(&self.record.plan) {
            refuse_online(&mut self.capabilities, &self.record, &refusal);
        }
    }
}

fn fuel_reserve_warning(plan: &crate::plan::IcaoFlightPlan) -> Option<ValidationIssue> {
    let (fuel, eet) = (plan.supplementary.fuel_endurance?, plan.total_eet?);
    let (reserve_mins, rule_label) = match plan.flight_rules {
        FlightRules::Ifr => (45_u16, "IFR"),
        FlightRules::Vfr => (30_u16, "VFR"),
    };
    let required_mins = eet.total_minutes.saturating_add(reserve_mins);
    if fuel.total_minutes >= required_mins {
        return None;
    }
    let shortfall = required_mins.saturating_sub(fuel.total_minutes);
    Some(ValidationIssue::warning(
        ValidationField::FuelEndurance,
        "insufficient_fuel_reserve",
        format!(
            "Fuel endurance ({}) is less than EET ({}) + {reserve_mins}-min {rule_label} reserve ({} short).",
            fuel.to_hhmm(),
            eet.to_hhmm(),
            DurationHm {
                total_minutes: shortfall,
            }
            .to_hhmm(),
        ),
    ))
}
