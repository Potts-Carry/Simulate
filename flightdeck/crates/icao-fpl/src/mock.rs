//! Deterministic in-memory mock Flight Service backend for CI audit verification (C, D, E, I).

use core::future::{Future, ready};
use std::collections::BTreeMap;

use crate::alerts::FlightPlanAlert;
use crate::error::FplError;
use crate::icao::FlightRules;
use crate::identity::UserId;
use crate::lifecycle::{
    FiledPlanMeta, FilingAction, FilingState, apply_clock_tick, apply_lifecycle_action,
};
use crate::plan::{FlightPlanRecord, IcaoFlightPlan, PlanId};
use crate::policy::{FaaFssPolicy, FilingPolicy};
use crate::traits::{FilingProvider, SyncFilingProvider};
use crate::vehicle::VehicleId;

/// Deterministic in-memory Flight Service simulator supporting virtual time, external amendments,
/// VFR beacon codes, and webhook push alerts.
#[derive(Debug)]
pub struct MockFilingService {
    policy: FaaFssPolicy,
    next_seq: u64,
    plans: BTreeMap<(String, String), FlightPlanRecord>,
}

impl Default for MockFilingService {
    fn default() -> Self {
        Self::new(FaaFssPolicy::default())
    }
}

impl MockFilingService {
    /// Creates a new [`MockFilingService`] enforcing `policy`.
    #[must_use]
    pub fn new(policy: FaaFssPolicy) -> Self {
        Self {
            policy,
            next_seq: 1,
            plans: BTreeMap::new(),
        }
    }

    /// Simulates an external Flight Service amendment to any field (D-01, D-02, D-03).
    ///
    /// # Errors
    ///
    /// Returns [`FplError::NotFound`] if the plan does not exist.
    pub fn apply_external_amendment<F>(
        &mut self,
        user_id: &UserId,
        provider_plan_id: &str,
        now_unix: i64,
        mutate: F,
    ) -> Result<(IcaoFlightPlan, FiledPlanMeta), FplError>
    where
        F: FnOnce(&mut IcaoFlightPlan),
    {
        let key = (user_id.as_str().to_owned(), provider_plan_id.to_owned());
        let record = self
            .plans
            .get_mut(&key)
            .ok_or_else(|| FplError::NotFound(provider_plan_id.to_owned()))?;
        mutate(&mut record.plan);
        record.updated_at_unix = now_unix;
        let FilingState::Filed(meta) = &mut record.filing else {
            return Err(FplError::TransitionRefused(
                "External amendment cannot target an unfiled draft.".to_owned(),
            ));
        };
        meta.server_version = meta.server_version.wrapping_add(1);
        *meta.last_synced_snapshot = record.plan.clone();
        Ok((record.plan.clone(), meta.clone()))
    }

    /// Simulates ATC taking over a filed IFR plan (C-11B).
    ///
    /// # Errors
    ///
    /// Returns [`FplError`] if not found or transition is invalid.
    pub fn simulate_atc_takeover(
        &mut self,
        user_id: &UserId,
        provider_plan_id: &str,
        activated_by_atc: bool,
        now_unix: i64,
    ) -> Result<FiledPlanMeta, FplError> {
        self.apply_remote_action(
            user_id,
            provider_plan_id,
            FilingAction::MarkAtcControlled { activated_by_atc },
            now_unix,
        )
    }

    /// Advances the server clock for a plan to trigger automatic VFR transitions (C-12A, C-13A).
    ///
    /// # Errors
    ///
    /// Returns [`FplError::NotFound`] if the plan does not exist.
    pub fn advance_clock(
        &mut self,
        user_id: &UserId,
        provider_plan_id: &str,
        now_unix: i64,
    ) -> Result<FiledPlanMeta, FplError> {
        let key = (user_id.as_str().to_owned(), provider_plan_id.to_owned());
        let record = self
            .plans
            .get(&key)
            .ok_or_else(|| FplError::NotFound(provider_plan_id.to_owned()))?
            .clone();
        let ticked = apply_clock_tick(&record, now_unix);
        self.plans.insert(key, ticked.clone());
        extract_meta(&ticked)
    }

    /// Attaches a webhook alert to a filed plan (`I-01`).
    ///
    /// # Errors
    ///
    /// Returns [`FplError::NotFound`] if the plan does not exist.
    pub fn push_alert(
        &mut self,
        user_id: &UserId,
        provider_plan_id: &str,
        alert: FlightPlanAlert,
    ) -> Result<(), FplError> {
        let key = (user_id.as_str().to_owned(), provider_plan_id.to_owned());
        let record = self
            .plans
            .get_mut(&key)
            .ok_or_else(|| FplError::NotFound(provider_plan_id.to_owned()))?;
        if let FilingState::Filed(meta) = &mut record.filing {
            meta.active_alerts.push(alert);
        }
        Ok(())
    }

    fn apply_remote_action(
        &mut self,
        user_id: &UserId,
        provider_plan_id: &str,
        action: FilingAction,
        now_unix: i64,
    ) -> Result<FiledPlanMeta, FplError> {
        let key = (user_id.as_str().to_owned(), provider_plan_id.to_owned());
        let current = self
            .plans
            .get(&key)
            .ok_or_else(|| FplError::NotFound(provider_plan_id.to_owned()))?
            .clone();
        let ticked = apply_clock_tick(&current, now_unix);
        let updated = apply_lifecycle_action(&ticked, action, &self.policy, now_unix)?;
        self.plans.insert(key, updated.clone());
        extract_meta(&updated)
    }
}

impl SyncFilingProvider for MockFilingService {
    fn file_plan(
        &mut self,
        user_id: &UserId,
        plan: &IcaoFlightPlan,
        now_unix: i64,
    ) -> Result<FiledPlanMeta, FplError> {
        self.policy.ensure_valid(plan, now_unix)?;
        let seq = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1);
        let provider_id = format!("MOCK-{seq:05}");
        let beacon_code = (plan.flight_rules == FlightRules::Vfr)
            .then(|| format!("{:04}", 1201_u64.saturating_add(seq % 700)));
        let draft = FlightPlanRecord {
            id: PlanId::new(provider_id.clone()).unwrap_or_else(|_| PlanId::unchecked("P1")),
            owner_user_id: user_id.clone(),
            aircraft_id: VehicleId::unchecked("mock-ac"),
            linked_nav_route_id: None,
            plan: plan.clone(),
            standby: None,
            alternate_1_route: None,
            alternate_2_route: None,
            nav_extensions: crate::plan::PlanNavExtensions::default(),
            dc_frz_call: None,
            filing: FilingState::Draft,
            created_at_unix: now_unix,
            updated_at_unix: now_unix,
        };
        let filed = apply_lifecycle_action(
            &draft,
            FilingAction::File {
                provider_plan_id: provider_id.clone(),
                beacon_code,
            },
            &self.policy,
            now_unix,
        )?;
        self.plans
            .insert((user_id.as_str().to_owned(), provider_id), filed.clone());
        extract_meta(&filed)
    }

    fn amend_plan(
        &mut self,
        user_id: &UserId,
        provider_plan_id: &str,
        plan: &IcaoFlightPlan,
        now_unix: i64,
    ) -> Result<FiledPlanMeta, FplError> {
        self.apply_remote_action(
            user_id,
            provider_plan_id,
            FilingAction::Amend {
                proposed_plan: Box::new(plan.clone()),
            },
            now_unix,
        )
    }

    fn activate_plan(
        &mut self,
        user_id: &UserId,
        provider_plan_id: &str,
        departure_utc_unix: i64,
        now_unix: i64,
    ) -> Result<FiledPlanMeta, FplError> {
        self.apply_remote_action(
            user_id,
            provider_plan_id,
            FilingAction::Activate { departure_utc_unix },
            now_unix,
        )
    }

    fn cancel_plan(
        &mut self,
        user_id: &UserId,
        provider_plan_id: &str,
        now_unix: i64,
    ) -> Result<FiledPlanMeta, FplError> {
        self.apply_remote_action(user_id, provider_plan_id, FilingAction::Cancel, now_unix)
    }

    fn close_plan(
        &mut self,
        user_id: &UserId,
        provider_plan_id: &str,
        arrival_location: Option<String>,
        now_unix: i64,
    ) -> Result<FiledPlanMeta, FplError> {
        self.apply_remote_action(
            user_id,
            provider_plan_id,
            FilingAction::Close { arrival_location },
            now_unix,
        )
    }

    fn fetch_plan(
        &self,
        user_id: &UserId,
        provider_plan_id: &str,
        now_unix: i64,
    ) -> Result<(IcaoFlightPlan, FiledPlanMeta), FplError> {
        let key = (user_id.as_str().to_owned(), provider_plan_id.to_owned());
        let record = self
            .plans
            .get(&key)
            .ok_or_else(|| FplError::NotFound(provider_plan_id.to_owned()))?;
        let ticked = apply_clock_tick(record, now_unix);
        Ok((ticked.plan.clone(), extract_meta(&ticked)?))
    }
}

impl FilingProvider for MockFilingService {
    fn file_plan<'a>(
        &'a mut self,
        user_id: &'a UserId,
        plan: &'a IcaoFlightPlan,
        now_unix: i64,
    ) -> impl Future<Output = Result<FiledPlanMeta, FplError>> + 'a {
        ready(SyncFilingProvider::file_plan(self, user_id, plan, now_unix))
    }

    fn amend_plan<'a>(
        &'a mut self,
        user_id: &'a UserId,
        provider_plan_id: &'a str,
        plan: &'a IcaoFlightPlan,
        now_unix: i64,
    ) -> impl Future<Output = Result<FiledPlanMeta, FplError>> + 'a {
        ready(SyncFilingProvider::amend_plan(
            self,
            user_id,
            provider_plan_id,
            plan,
            now_unix,
        ))
    }

    fn activate_plan<'a>(
        &'a mut self,
        user_id: &'a UserId,
        provider_plan_id: &'a str,
        departure_utc_unix: i64,
        now_unix: i64,
    ) -> impl Future<Output = Result<FiledPlanMeta, FplError>> + 'a {
        ready(SyncFilingProvider::activate_plan(
            self,
            user_id,
            provider_plan_id,
            departure_utc_unix,
            now_unix,
        ))
    }

    fn cancel_plan<'a>(
        &'a mut self,
        user_id: &'a UserId,
        provider_plan_id: &'a str,
        now_unix: i64,
    ) -> impl Future<Output = Result<FiledPlanMeta, FplError>> + 'a {
        ready(SyncFilingProvider::cancel_plan(
            self,
            user_id,
            provider_plan_id,
            now_unix,
        ))
    }

    fn close_plan<'a>(
        &'a mut self,
        user_id: &'a UserId,
        provider_plan_id: &'a str,
        arrival_location: Option<String>,
        now_unix: i64,
    ) -> impl Future<Output = Result<FiledPlanMeta, FplError>> + 'a {
        ready(SyncFilingProvider::close_plan(
            self,
            user_id,
            provider_plan_id,
            arrival_location,
            now_unix,
        ))
    }

    fn fetch_plan<'a>(
        &'a self,
        user_id: &'a UserId,
        provider_plan_id: &'a str,
        now_unix: i64,
    ) -> impl Future<Output = Result<(IcaoFlightPlan, FiledPlanMeta), FplError>> + 'a {
        ready(SyncFilingProvider::fetch_plan(
            self,
            user_id,
            provider_plan_id,
            now_unix,
        ))
    }
}

fn extract_meta(record: &FlightPlanRecord) -> Result<FiledPlanMeta, FplError> {
    match &record.filing {
        FilingState::Filed(meta) => Ok(meta.clone()),
        FilingState::Draft => Err(FplError::TransitionRefused(
            "Plan is still a draft.".to_owned(),
        )),
    }
}
