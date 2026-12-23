//! Per-plan standby / preview slot for staging ATC amendments or pilot drafts without mutating the active plan.

#[cfg(test)]
mod tests;

pub mod atc_amendment;

use serde::{Deserialize, Serialize};

use crate::icao::{AerodromeLocation, DurationHm};
use crate::lifecycle::{FiledPlanMeta, FilingState};
use crate::plan::{FlightPlanRecord, IcaoFlightPlan};

pub use atc_amendment::{ParsedAtcAmendment, parse_atc_amendment_clipboard};

/// Provenance of a [`StandbyPlanSlot`] attached to a [`FlightPlanRecord`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StandbySlotSource {
    /// Staged automatically from an inbound ATC amendment / external sync update.
    AtcAmendment,
    /// Drafted locally by the pilot (default).
    #[default]
    PilotDraft,
    /// Imported from an external file or third-party route provider.
    ExternalImport,
}

/// Staged alternative ICAO flight-plan payload held alongside the active plan for review, diffing, or swap.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandbyPlanSlot {
    /// Staged ICAO flight-plan payload.
    pub plan: Box<IcaoFlightPlan>,
    /// Origin of this standby plan.
    #[serde(default)]
    pub source: StandbySlotSource,
    /// Concise display label for the staged slot.
    #[serde(default)]
    pub label: String,
    /// Optional pilot or ATC note explaining the staged change.
    #[serde(default)]
    pub note: Option<String>,
    /// Last modification timestamp (UTC UNIX seconds).
    pub updated_at_unix: i64,
}

impl FlightPlanRecord {
    /// Stages `standby_plan` in this record's standby slot without modifying `self.plan`.
    #[must_use]
    pub fn stage_standby_plan(
        &self,
        standby_plan: IcaoFlightPlan,
        source: StandbySlotSource,
        label: impl Into<String>,
        note: Option<String>,
        now_unix: i64,
    ) -> Self {
        let mut next = self.clone();
        next.standby = Some(StandbyPlanSlot {
            plan: Box::new(standby_plan),
            source,
            label: label.into(),
            note,
            updated_at_unix: now_unix,
        });
        next.updated_at_unix = now_unix;
        next
    }

    /// Copies the active plan into the standby slot for safe "what-if" editing.
    #[must_use]
    pub fn duplicate_active_to_standby(&self, label: impl Into<String>, now_unix: i64) -> Self {
        self.stage_standby_plan(
            self.plan.clone(),
            StandbySlotSource::PilotDraft,
            label,
            None,
            now_unix,
        )
    }

    /// Promotes the standby plan into `self.plan` and clears `self.standby`.
    ///
    /// Enforces the C-18 flight-rules lock when the record is already filed.
    #[must_use]
    pub fn promote_standby_to_active(&self, now_unix: i64) -> Self {
        let mut next = self.clone();
        let Some(slot) = next.standby.take() else {
            return next;
        };
        let locked_rules =
            matches!(self.filing, FilingState::Filed(_)).then_some(self.plan.flight_rules);
        let mut promoted = *slot.plan;
        if let Some(rules) = locked_rules {
            promoted.flight_rules = rules;
        }
        next.plan = promoted;
        next.updated_at_unix = now_unix;
        next
    }

    /// Swaps `self.plan` and `self.standby.plan`, labelling the displaced active plan `"Previous Active"`.
    ///
    /// Enforces the C-18 flight-rules lock on the active plan when the record is already filed.
    #[must_use]
    pub fn swap_active_and_standby(&self, now_unix: i64) -> Self {
        let mut next = self.clone();
        let Some(mut slot) = next.standby.take() else {
            return next;
        };
        let prev_active = next.plan;
        let locked_rules =
            matches!(self.filing, FilingState::Filed(_)).then_some(prev_active.flight_rules);
        let mut new_active = *slot.plan;
        if let Some(rules) = locked_rules {
            new_active.flight_rules = rules;
        }
        next.plan = new_active;
        slot.plan = Box::new(prev_active);
        slot.source = StandbySlotSource::PilotDraft;
        slot.label = "Previous Active".to_owned();
        slot.updated_at_unix = now_unix;
        next.standby = Some(slot);
        next.updated_at_unix = now_unix;
        next
    }

    /// Discards any staged standby plan without modifying `self.plan`.
    #[must_use]
    pub fn discard_standby(&self, now_unix: i64) -> Self {
        let mut next = self.clone();
        next.standby = None;
        next.updated_at_unix = now_unix;
        next
    }

    /// Updates filing metadata from an external sync snapshot WITHOUT overwriting `self.plan`.
    ///
    /// If `remote_plan` differs from `self.plan` across operational fields (route, departure,
    /// destination, speed, level, EET, alternates, or Field 18), stages `remote_plan` in
    /// `self.standby` with [`StandbySlotSource::AtcAmendment`].
    #[must_use]
    pub fn stage_external_amendment_in_standby(
        &self,
        remote_plan: IcaoFlightPlan,
        remote_meta: Option<FiledPlanMeta>,
        label: impl Into<String>,
        note: Option<String>,
        now_unix: i64,
    ) -> Self {
        let mut next = self.clone();
        match &self.filing {
            FilingState::Draft => {
                if let Some(mut meta) = remote_meta {
                    meta.last_synced_snapshot = Box::new(remote_plan.clone());
                    next.filing = FilingState::Filed(meta);
                }
            }
            FilingState::Filed(meta) => {
                let mut updated_meta = remote_meta.unwrap_or_else(|| meta.clone());
                updated_meta.last_synced_snapshot = Box::new(remote_plan.clone());
                next.filing = FilingState::Filed(updated_meta);
            }
        }
        if has_operational_diff(&self.plan, &remote_plan) {
            next.standby = Some(StandbyPlanSlot {
                plan: Box::new(remote_plan),
                source: StandbySlotSource::AtcAmendment,
                label: label.into(),
                note,
                updated_at_unix: now_unix,
            });
        }
        next.updated_at_unix = now_unix;
        next
    }

    /// Returns concise human-readable diffs between active and standby plans (empty if no standby or identical).
    #[must_use]
    pub fn standby_diff_summary(&self) -> Vec<String> {
        let Some(slot) = &self.standby else {
            return Vec::new();
        };
        diff_plans(&self.plan, &slot.plan)
    }

    /// Returns `true` when this record is filed and `self.plan` has unfiled operational edits
    /// relative to `meta.last_synced_snapshot`.
    #[must_use]
    pub fn has_unfiled_local_changes(&self) -> bool {
        match &self.filing {
            FilingState::Draft => false,
            FilingState::Filed(meta) => {
                has_operational_diff(&meta.last_synced_snapshot, &self.plan)
            }
        }
    }

    /// Returns concise human-readable diffs between `meta.last_synced_snapshot` and `self.plan`
    /// when the record is filed (empty for drafts or when synced).
    #[must_use]
    pub fn filed_diff_summary(&self) -> Vec<String> {
        match &self.filing {
            FilingState::Draft => Vec::new(),
            FilingState::Filed(meta) => diff_plans(&meta.last_synced_snapshot, &self.plan),
        }
    }
}

fn has_operational_diff(active: &IcaoFlightPlan, other: &IcaoFlightPlan) -> bool {
    active.route_raw != other.route_raw
        || active.departure != other.departure
        || active.destination != other.destination
        || active.cruising_speed != other.cruising_speed
        || active.cruising_level != other.cruising_level
        || active.total_eet != other.total_eet
        || active.alternate_1 != other.alternate_1
        || active.alternate_2 != other.alternate_2
        || active.field18 != other.field18
}

fn diff_plans(active: &IcaoFlightPlan, standby: &IcaoFlightPlan) -> Vec<String> {
    let mut diffs = Vec::new();
    if active.route_raw != standby.route_raw {
        diffs.push(format!(
            "Route: {} → {}",
            non_empty_or_dash(&active.route_raw),
            non_empty_or_dash(&standby.route_raw)
        ));
    }
    if active.departure != standby.departure {
        diffs.push(format!(
            "Dep: {} → {}",
            fmt_loc(&active.departure),
            fmt_loc(&standby.departure)
        ));
    }
    if active.destination != standby.destination {
        diffs.push(format!(
            "Dest: {} → {}",
            fmt_loc(&active.destination),
            fmt_loc(&standby.destination)
        ));
    }
    if active.cruising_level != standby.cruising_level {
        diffs.push(format!(
            "Level: {} → {}",
            active.cruising_level.to_icao(),
            standby.cruising_level.to_icao()
        ));
    }
    if active.cruising_speed != standby.cruising_speed {
        diffs.push(format!(
            "Speed: {} → {}",
            active.cruising_speed.to_icao(),
            standby.cruising_speed.to_icao()
        ));
    }
    if active.total_eet != standby.total_eet {
        diffs.push(format!(
            "EET: {} → {}",
            fmt_dur(active.total_eet),
            fmt_dur(standby.total_eet)
        ));
    }
    if active.alternate_1 != standby.alternate_1 {
        diffs.push(format!(
            "Alt1: {} → {}",
            fmt_loc(&active.alternate_1),
            fmt_loc(&standby.alternate_1)
        ));
    }
    if active.alternate_2 != standby.alternate_2 {
        diffs.push(format!(
            "Alt2: {} → {}",
            fmt_loc(&active.alternate_2),
            fmt_loc(&standby.alternate_2)
        ));
    }
    if active.field18 != standby.field18 {
        diffs.push(format!(
            "Field 18: {} → {}",
            active.field18.format_canonical(),
            standby.field18.format_canonical()
        ));
    }
    diffs
}

fn non_empty_or_dash(raw: &str) -> &str {
    let trimmed = raw.trim();
    if trimmed.is_empty() { "—" } else { trimmed }
}

fn fmt_loc(loc: &Option<AerodromeLocation>) -> &str {
    loc.as_ref().map_or("—", AerodromeLocation::as_str)
}

fn fmt_dur(dur: Option<DurationHm>) -> String {
    dur.map_or_else(|| "—".to_owned(), DurationHm::to_hhmm)
}
