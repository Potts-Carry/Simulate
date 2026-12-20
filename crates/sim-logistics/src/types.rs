//! Data types for resource ledgers, consumption profiles, thermal budgets, and violations.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sim_oms::ElementId;
use sim_spacetime::{SimInstant, exp, sim_instant_serde};

/// Typed constraint violation emitted when a resource, power, or thermal limit is breached.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SupplyConstraintViolation {
    /// Fuel dropped at or below configured bingo reserve.
    FuelBelowBingo {
        /// Remaining fuel in kilograms.
        remaining_kg: f64,
        /// Bingo reserve threshold in kilograms.
        bingo_kg: f64,
    },
    /// Fuel completely exhausted.
    FuelExhausted,
    /// Battery energy dropped at or below configured bingo reserve.
    BatteryBelowBingo {
        /// Remaining battery energy in watt-hours.
        remaining_wh: f64,
        /// Bingo reserve threshold in watt-hours.
        bingo_wh: f64,
    },
    /// Battery completely exhausted.
    BatteryExhausted,
    /// Requested ordnance store quantity unavailable.
    OrdnanceDepleted {
        /// Ordnance type identifier.
        ordnance_kind: String,
        /// Quantity requested.
        requested: u32,
        /// Quantity available prior to consumption attempt.
        available: u32,
    },
    /// Electrical power draw exceeded configured bus maximum.
    PowerDrawExceeded {
        /// Requested instantaneous power draw in watts.
        requested_w: f64,
        /// Maximum continuous power rating in watts.
        max_w: f64,
    },
    /// Lumped thermal temperature exceeded maximum operating limit.
    ThermalBudgetExceeded {
        /// Current/projected temperature in degrees Celsius.
        temperature_c: f64,
        /// Maximum safe operating temperature in degrees Celsius.
        max_operating_c: f64,
    },
}

/// Lumped-capacitance thermal model tracking avionic/propulsion heat rejection.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ThermalBudget {
    /// Ambient sink temperature in degrees Celsius.
    pub ambient_c: f64,
    /// Current component/bus temperature in degrees Celsius.
    pub temperature_c: f64,
    /// Temperature threshold triggering thermal derating in degrees Celsius.
    pub derate_threshold_c: f64,
    /// Maximum allowable operating temperature in degrees Celsius.
    pub max_operating_c: f64,
    /// Thermal mass in joules per degree Celsius.
    pub thermal_capacity_j_per_c: f64,
    /// Convective/radiative dissipation coefficient in watts per degree Celsius.
    pub dissipation_w_per_c: f64,
}

impl ThermalBudget {
    /// Advances thermal state over `dt_s` seconds under `heat_input_w` watts using the
    /// unconditionally stable exact first-order RC relaxation solution (`sim_spacetime::exp`).
    pub fn step(&mut self, heat_input_w: f64, dt_s: f64) {
        let cap = self.thermal_capacity_j_per_c.max(1.0);
        let dt = dt_s.max(0.0);
        let h = self.dissipation_w_per_c.max(0.0);
        if h <= 1.0e-12 {
            self.temperature_c += (heat_input_w * dt) / cap;
        } else {
            let t_eq = self.ambient_c + heat_input_w / h;
            let decay = exp(-(h / cap) * dt);
            self.temperature_c = t_eq + (self.temperature_c - t_eq) * decay;
        }
        if self.temperature_c < self.ambient_c {
            self.temperature_c = self.ambient_c;
        }
    }

    /// Returns `true` when temperature is at or above derating threshold.
    #[must_use]
    pub fn is_derated(&self) -> bool {
        self.temperature_c >= self.derate_threshold_c
    }

    /// Returns `true` when temperature exceeds maximum operating limit.
    #[must_use]
    pub fn is_over_budget(&self) -> bool {
        self.temperature_c > self.max_operating_c
    }
}

/// Nominal consumption and electrical rating profile for an entity.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ConsumptionProfile {
    /// Fuel burn rate in kilograms per second.
    pub fuel_kg_per_s: f64,
    /// Baseline battery drain rate in watt-hours per second (excluding extra power load).
    pub battery_wh_per_s: f64,
    /// Baseline electrical power draw in watts.
    pub base_power_w: f64,
    /// Maximum rated continuous electrical bus capacity in watts.
    pub max_power_w: f64,
    /// Fraction of electrical power dissipated as waste heat (`[0.0, 1.0]`).
    pub thermal_load_fraction: f64,
}

/// Per-entity tracked inventory of fuel, battery, ordnance, power, and thermal state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResourceLedger {
    /// Platform or unit OMS identifier.
    pub entity_id: ElementId,
    /// Remaining fuel in kilograms.
    pub fuel_kg: f64,
    /// Full tank fuel capacity in kilograms.
    pub fuel_capacity_kg: f64,
    /// Bingo fuel reserve threshold in kilograms.
    pub fuel_bingo_kg: f64,
    /// Remaining battery energy in watt-hours.
    pub battery_wh: f64,
    /// Full battery capacity in watt-hours.
    pub battery_capacity_wh: f64,
    /// Bingo battery reserve threshold in watt-hours.
    pub battery_bingo_wh: f64,
    /// Munition and expendable inventory keyed by ordnance type name.
    pub ordnance: BTreeMap<String, u32>,
    /// Highest instantaneous electrical power draw observed in watts.
    pub peak_power_draw_w: f64,
    /// Lumped thermal budget state.
    pub thermal: ThermalBudget,
    /// Nominal resource burn and electrical profile.
    pub consumption: ConsumptionProfile,
    /// Cumulative violations observed on this ledger.
    pub violations: Vec<SupplyConstraintViolation>,
}

/// Computed endurance, bingo-time, and fractional margin snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EnduranceEstimate {
    /// Seconds until fuel exhaustion (`f64::INFINITY` if burn rate is zero).
    pub fuel_endurance_s: f64,
    /// Seconds until battery exhaustion (`f64::INFINITY` if drain rate is zero).
    pub battery_endurance_s: f64,
    /// Seconds remaining until bingo fuel (`0.0` if already at or below bingo).
    pub bingo_fuel_remaining_s: f64,
    /// Seconds remaining until bingo battery (`0.0` if already at or below bingo).
    pub bingo_battery_remaining_s: f64,
    /// Minimum of fuel and battery endurance in seconds.
    pub limiting_endurance_s: f64,
    /// Remaining fuel as a fraction of tank capacity in `[0.0, 1.0]`.
    pub fuel_margin_fraction: f64,
    /// Remaining battery as a fraction of capacity in `[0.0, 1.0]`.
    pub battery_margin_fraction: f64,
}

/// Mission/sortie demand specification evaluated by feasibility checks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SortieRequirement {
    /// Planned sortie duration in seconds.
    pub duration_s: f64,
    /// Expected continuous electrical load in watts.
    pub required_power_w: f64,
    /// Additional non-electrical heat load in watts.
    pub extra_heat_w: f64,
    /// Required ordnance expenditure keyed by ordnance type name.
    pub required_ordnance: BTreeMap<String, u32>,
    /// Minimum fractional reserve required above bingo (`[0.0, 1.0]`).
    pub reserve_fraction: f64,
}

/// Outcome of checking whether an entity can execute a [`SortieRequirement`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SortieFeasibility {
    /// `true` iff no supply, power, ordnance, or thermal constraint is violated.
    pub feasible: bool,
    /// Current endurance estimate prior to sortie execution.
    pub endurance: EnduranceEstimate,
    /// All violations detected against the proposed sortie.
    pub violations: Vec<SupplyConstraintViolation>,
}

/// Step-level output emitted when advancing an entity's [`ResourceLedger`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogisticsStepReport {
    /// Simulation timestamp of this update.
    #[serde(with = "sim_instant_serde")]
    pub at: SimInstant,
    /// Updated entity identifier.
    pub entity_id: ElementId,
    /// Updated endurance and bingo estimate.
    pub endurance: EnduranceEstimate,
    /// Updated lumped temperature in degrees Celsius.
    pub temperature_c: f64,
    /// New constraint violations triggered during this step.
    pub violations: Vec<SupplyConstraintViolation>,
}
