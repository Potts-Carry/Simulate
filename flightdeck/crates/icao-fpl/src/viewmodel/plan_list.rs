//! Headless ViewModel for the Flight Plan List enforcing F-01..F-04, E-01, and I-01.

use serde::{Deserialize, Serialize};

use crate::alerts::FlightPlanAlert;
use crate::icao::FlightRules;
use crate::lifecycle::{FilingState, FilingStatus, apply_clock_tick};
use crate::plan::{FlightPlanRecord, IcaoFlightPlan, StandbySlotSource};

/// Visual badge classification rendered by thin UIs (`F-01`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PlanListStatusBadge {
    /// Local unfiled draft.
    Draft,
    /// Filed and proposed.
    Proposed,
    /// Active flight plan.
    Active,
    /// Overdue VFR flight plan (SAR active).
    Overdue,
    /// Closed flight plan.
    Closed,
    /// Cancelled flight plan.
    Cancelled,
}

/// One row in [`FlightPlanListView`] with Rust-computed guards for `F-02`, `F-03`, `F-04`, `E-01`, `I-01`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlightPlanListItemView {
    /// Local plan identifier.
    pub plan_id: String,
    /// Remote provider plan identifier if filed.
    pub provider_plan_id: Option<String>,
    /// Aircraft ID (`Item 7`).
    pub aircraft_id: String,
    /// Flight rules (`VFR` or `IFR`).
    pub flight_rules: FlightRules,
    /// Route summary (`KEWR → N51`).
    pub route_title: String,
    /// Visual status badge (`F-01`).
    pub status_badge: PlanListStatusBadge,
    /// Persistent VFR beacon code (`E-01`).
    pub beacon_code: Option<String>,
    /// Strictly `false` for `PROPOSED`, `ACTIVE`, and `OVERDUE` (`F-03`); `true` for `Draft`/`CLOSED`/`CANCELLED` (`F-04`).
    pub can_remove: bool,
    /// True when closing requires a landing location description (`OVERDUE`, `F-02` / `C-14A`).
    pub requires_arrival_location_on_close: bool,
    /// Active webhook push alerts (`I-01`).
    pub alerts: Vec<FlightPlanAlert>,
    /// True when this record has a staged standby / preview plan slot.
    #[serde(default)]
    pub has_standby: bool,
    /// Display label of the staged standby plan, if present.
    #[serde(default)]
    pub standby_label: Option<String>,
    /// True when the staged standby plan originated from an ATC amendment.
    #[serde(default)]
    pub standby_is_atc_amendment: bool,
    /// True when the record is filed and has unfiled operational edits relative to the filed snapshot.
    #[serde(default)]
    pub has_unfiled_local_changes: bool,
    /// Last updated UNIX timestamp.
    pub updated_at_unix: i64,
}

/// Complete sorted list view derived from user-owned [`FlightPlanRecord`]s.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlightPlanListView {
    /// Ordered rows (overdue/active/proposed first, then draft/closed/cancelled).
    pub items: Vec<FlightPlanListItemView>,
}

impl FlightPlanListView {
    /// Projects `records` at `now_unix` (applying VFR clock ticks for overdue/auto-cancel visibility).
    #[must_use]
    pub fn from_records(records: &[FlightPlanRecord], now_unix: i64) -> Self {
        let mut items: Vec<FlightPlanListItemView> = records
            .iter()
            .map(|raw| {
                let rec = apply_clock_tick(raw, now_unix);
                let (badge, provider_id, beacon_code, alerts, requires_loc) = match &rec.filing {
                    FilingState::Draft => {
                        (PlanListStatusBadge::Draft, None, None, Vec::new(), false)
                    }
                    FilingState::Filed(meta) => {
                        let b = match meta.status {
                            FilingStatus::Proposed => PlanListStatusBadge::Proposed,
                            FilingStatus::Active => PlanListStatusBadge::Active,
                            FilingStatus::Overdue => PlanListStatusBadge::Overdue,
                            FilingStatus::Closed => PlanListStatusBadge::Closed,
                            FilingStatus::Cancelled => PlanListStatusBadge::Cancelled,
                        };
                        (
                            b,
                            Some(meta.provider_plan_id.clone()),
                            meta.beacon_code.clone(),
                            meta.active_alerts.clone(),
                            meta.status == FilingStatus::Overdue,
                        )
                    }
                };
                let has_standby = rec.standby.is_some();
                let standby_label = rec.standby.as_ref().map(|s| s.label.clone());
                let standby_is_atc_amendment = rec
                    .standby
                    .as_ref()
                    .is_some_and(|s| s.source == StandbySlotSource::AtcAmendment);
                let has_unfiled_local_changes = rec.has_unfiled_local_changes();
                FlightPlanListItemView {
                    plan_id: rec.id.as_str().to_owned(),
                    provider_plan_id: provider_id,
                    aircraft_id: rec.plan.aircraft_id.item7_code(),
                    flight_rules: rec.plan.flight_rules,
                    route_title: route_title(&rec.plan),
                    status_badge: badge,
                    beacon_code,
                    can_remove: rec.can_remove_from_list(),
                    requires_arrival_location_on_close: requires_loc,
                    alerts,
                    has_standby,
                    standby_label,
                    standby_is_atc_amendment,
                    has_unfiled_local_changes,
                    updated_at_unix: rec.updated_at_unix,
                }
            })
            .collect();
        items.sort_by(|a, b| {
            priority_rank(a.status_badge)
                .cmp(&priority_rank(b.status_badge))
                .then_with(|| b.updated_at_unix.cmp(&a.updated_at_unix))
        });
        Self { items }
    }
}

/// Ends of the route, as far as the pilot has given them.
fn route_title(plan: &IcaoFlightPlan) -> String {
    match (&plan.departure, &plan.destination) {
        (Some(from), Some(to)) => format!("{} → {}", from.as_str(), to.as_str()),
        (Some(from), None) => format!("From {}", from.as_str()),
        (None, Some(to)) => format!("To {}", to.as_str()),
        (None, None) => "No route yet".to_owned(),
    }
}

const fn priority_rank(badge: PlanListStatusBadge) -> u8 {
    match badge {
        PlanListStatusBadge::Overdue => 0,
        PlanListStatusBadge::Active => 1,
        PlanListStatusBadge::Proposed => 2,
        PlanListStatusBadge::Draft => 3,
        PlanListStatusBadge::Closed => 4,
        PlanListStatusBadge::Cancelled => 5,
    }
}
