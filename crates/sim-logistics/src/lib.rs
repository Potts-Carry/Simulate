//! Sans-IO logistics, energy, ordnance, electrical power, and thermal budget simulation.
//!
//! Tracks per-entity fuel and battery reserves, ordnance inventories, peak electrical
//! power draw, and lumped-capacitance thermal budgets. Computes deterministic endurance,
//! bingo-fuel/bingo-battery predictions, and sortie feasibility checks returning typed
//! [`SupplyConstraintViolation`] diagnostics with snapshot/fork support.

mod error;
mod ledger;
#[cfg(test)]
mod tests;
mod types;

pub use error::LogisticsError;
pub use ledger::{LogisticsState, LogisticsStateSnapshot};
pub use types::{
    ConsumptionProfile, EnduranceEstimate, LogisticsStepReport, ResourceLedger, SortieFeasibility,
    SortieRequirement, SupplyConstraintViolation, ThermalBudget,
};
