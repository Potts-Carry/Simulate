//! Filing policy trait and FAA/FS21 policy implementation (A–H compliance).

pub mod dc_frz;
pub mod faa;

use crate::error::{FplError, ValidationIssue, ValidationSeverity};
use crate::lifecycle::ArtccCutoffGroup;
use crate::plan::IcaoFlightPlan;

pub use dc_frz::{DcFrzRoute, DcFrzUse};
pub use faa::FaaFssPolicy;

/// Jurisdiction-specific flight-plan validation and operational policy.
pub trait FilingPolicy: Send + Sync {
    /// Validates `plan` at `now_unix`, returning blocking errors and advisory warnings.
    fn validate(&self, plan: &IcaoFlightPlan, now_unix: i64) -> Vec<ValidationIssue>;

    /// Returns `Ok(())` if `validate` produces no blocking errors, else `Err(FplError::Validation)`.
    ///
    /// # Errors
    ///
    /// Returns [`FplError::Validation`] listing every blocking issue in plain language.
    fn ensure_valid(&self, plan: &IcaoFlightPlan, now_unix: i64) -> Result<(), FplError> {
        let issues = self.validate(plan, now_unix);
        if issues
            .iter()
            .any(|issue| issue.severity == ValidationSeverity::Error)
        {
            Err(FplError::from_issues(issues))
        } else {
            Ok(())
        }
    }

    /// Why `plan` may not go through Flight Service online at all, however complete it is. `None`
    /// when it may.
    fn online_refusal(&self, _plan: &IcaoFlightPlan) -> Option<String> {
        None
    }

    /// Returns `Ok(())` when `plan` may be filed, amended or activated online.
    ///
    /// # Errors
    ///
    /// Returns [`FplError::TransitionRefused`] with the reason of [`Self::online_refusal`].
    fn ensure_online(&self, plan: &IcaoFlightPlan) -> Result<(), FplError> {
        self.online_refusal(plan)
            .map_or(Ok(()), |reason| Err(FplError::TransitionRefused(reason)))
    }

    /// Whether Item 19 Aircraft Color & Markings is mandatory to file (H-04).
    fn requires_aircraft_color(&self) -> bool;

    /// Whether `pilotData` (name, phone, home base) is mandatory to file (H-01).
    fn requires_pilot_contact(&self) -> bool;

    /// Determines the ARTCC cutoff group for `plan`.
    fn artcc_group(&self, plan: &IcaoFlightPlan) -> ArtccCutoffGroup {
        plan.artcc_cutoff_override
            .unwrap_or_else(|| ArtccCutoffGroup::infer_from_departure(plan.departure.as_ref()))
    }
}
