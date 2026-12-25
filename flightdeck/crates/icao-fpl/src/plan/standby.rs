//! Per-plan standby / preview slot for staging ATC amendments or pilot drafts without mutating the active plan.

#[cfg(test)]
mod tests;

pub mod atc_amendment;

use serde::{Deserialize, Serialize};

use crate::lifecycle::{FiledPlanMeta, FilingState};
use crate::plan::changes::{route_changes, unsent_changes};
use crate::plan::{FlightPlanRecord, IcaoFlightPlan};

pub use atc_amendment::{FiledFlight, ParsedAtcAmendment, read_atc_amendment};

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
        if !route_changes(&self.plan, &remote_plan).is_empty() {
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
        route_changes(&self.plan, &slot.plan)
    }

    /// Returns `true` when Flight Service holds this plan with other values than `self.plan`.
    #[must_use]
    pub fn has_unfiled_local_changes(&self) -> bool {
        !self.filed_diff_summary().is_empty()
    }

    /// Names every edit an amendment would send, as `"Level: A070 → F180"`. Empty for drafts and
    /// for plans that agree with Flight Service.
    #[must_use]
    pub fn filed_diff_summary(&self) -> Vec<String> {
        match &self.filing {
            FilingState::Draft => Vec::new(),
            FilingState::Filed(meta) => unsent_changes(meta, &self.plan),
        }
    }
}
