//! Stateful deterministic logistics engine with snapshot/fork support.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sim_spacetime::{ContentHash, DomainHasher, SimInstant};

use crate::{
    EnduranceEstimate, LogisticsError, LogisticsStepReport, ResourceLedger, SortieFeasibility,
    SortieRequirement, SupplyConstraintViolation,
};

/// Serializable exact snapshot of [`LogisticsState`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogisticsStateSnapshot {
    ledgers: BTreeMap<String, ResourceLedger>,
    step_index: u64,
    total_ordnance_expended: u64,
    /// Canonical SHA-256 content digest captured with this snapshot.
    pub snapshot_digest: ContentHash,
}

/// Deterministic sans-IO logistics registry tracking all force entities.
#[derive(Debug, Clone, Default)]
pub struct LogisticsState {
    ledgers: BTreeMap<String, ResourceLedger>,
    step_index: u64,
    total_ordnance_expended: u64,
}

impl LogisticsState {
    /// Creates an empty logistics state.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a new entity ledger.
    pub fn register_entity(&mut self, ledger: ResourceLedger) -> Result<(), LogisticsError> {
        if self.ledgers.contains_key(&ledger.entity_id.0) {
            return Err(LogisticsError::EntityAlreadyRegistered(ledger.entity_id.0));
        }
        validate_ledger(&ledger)?;
        self.ledgers.insert(ledger.entity_id.0.clone(), ledger);
        Ok(())
    }

    /// Returns a read-only reference to an entity's ledger.
    #[must_use]
    pub fn ledger(&self, entity_id: &str) -> Option<&ResourceLedger> {
        self.ledgers.get(entity_id)
    }

    /// Returns cumulative ordnance units expended across all entities.
    #[must_use]
    pub const fn total_ordnance_expended(&self) -> u64 {
        self.total_ordnance_expended
    }

    /// Advances fuel, battery, electrical peak, and thermal state for `entity_id` over `dt_s` s.
    pub fn step_entity(
        &mut self,
        entity_id: &str,
        at: SimInstant,
        dt_s: f64,
        active_power_w: f64,
        extra_heat_w: f64,
    ) -> Result<LogisticsStepReport, LogisticsError> {
        if !dt_s.is_finite() || dt_s < 0.0 {
            return Err(LogisticsError::InvalidParameter {
                parameter: "dt_s",
                detail: String::from("time step must be finite and non-negative"),
            });
        }
        if !active_power_w.is_finite() || active_power_w < 0.0 {
            return Err(LogisticsError::InvalidParameter {
                parameter: "active_power_w",
                detail: String::from("active power must be finite and non-negative"),
            });
        }
        let Some(ledger) = self.ledgers.get_mut(entity_id) else {
            return Err(LogisticsError::UnknownEntity(entity_id.to_owned()));
        };

        let mut step_violations = Vec::new();
        let total_power_w = ledger.consumption.base_power_w + active_power_w;
        if total_power_w > ledger.peak_power_draw_w {
            ledger.peak_power_draw_w = total_power_w;
        }
        if total_power_w > ledger.consumption.max_power_w {
            step_violations.push(SupplyConstraintViolation::PowerDrawExceeded {
                requested_w: total_power_w,
                max_w: ledger.consumption.max_power_w,
            });
        }

        ledger.fuel_kg = (ledger.fuel_kg - ledger.consumption.fuel_kg_per_s * dt_s).max(0.0);
        let batt_draw_wh = (ledger.consumption.battery_wh_per_s + active_power_w / 3_600.0) * dt_s;
        ledger.battery_wh = (ledger.battery_wh - batt_draw_wh).max(0.0);

        let heat_w =
            total_power_w * ledger.consumption.thermal_load_fraction.clamp(0.0, 1.0) + extra_heat_w;
        ledger.thermal.step(heat_w, dt_s);

        collect_level_violations(ledger, &mut step_violations);
        if ledger.thermal.is_over_budget() {
            step_violations.push(SupplyConstraintViolation::ThermalBudgetExceeded {
                temperature_c: ledger.thermal.temperature_c,
                max_operating_c: ledger.thermal.max_operating_c,
            });
        }

        ledger.violations.extend(step_violations.iter().cloned());
        let endurance = compute_endurance(ledger, active_power_w);
        let report = LogisticsStepReport {
            at,
            entity_id: ledger.entity_id.clone(),
            endurance,
            temperature_c: ledger.thermal.temperature_c,
            violations: step_violations,
        };
        self.step_index = self.step_index.wrapping_add(1);
        Ok(report)
    }

    /// Attempts to expend `quantity` rounds of `ordnance_kind` from `entity_id`.
    /// Never panics; emits [`SupplyConstraintViolation::OrdnanceDepleted`] when short.
    pub fn consume_ordnance(
        &mut self,
        entity_id: &str,
        ordnance_kind: &str,
        quantity: u32,
    ) -> Result<Vec<SupplyConstraintViolation>, LogisticsError> {
        let Some(ledger) = self.ledgers.get_mut(entity_id) else {
            return Err(LogisticsError::UnknownEntity(entity_id.to_owned()));
        };
        let available = ledger.ordnance.get(ordnance_kind).copied().unwrap_or(0);
        if available < quantity {
            let v = SupplyConstraintViolation::OrdnanceDepleted {
                ordnance_kind: ordnance_kind.to_owned(),
                requested: quantity,
                available,
            };
            ledger.violations.push(v.clone());
            return Ok(vec![v]);
        }
        ledger
            .ordnance
            .insert(ordnance_kind.to_owned(), available.saturating_sub(quantity));
        self.total_ordnance_expended = self
            .total_ordnance_expended
            .wrapping_add(u64::from(quantity));
        Ok(Vec::new())
    }

    /// Predicts endurance and bingo margins for `entity_id` under `active_power_w`.
    pub fn estimate_endurance(
        &self,
        entity_id: &str,
        active_power_w: f64,
    ) -> Result<EnduranceEstimate, LogisticsError> {
        let Some(ledger) = self.ledgers.get(entity_id) else {
            return Err(LogisticsError::UnknownEntity(entity_id.to_owned()));
        };
        Ok(compute_endurance(ledger, active_power_w.max(0.0)))
    }

    /// Evaluates whether `entity_id` can execute `req` without violating resource,
    /// ordnance, power, or thermal constraints.
    pub fn check_sortie_feasibility(
        &self,
        entity_id: &str,
        req: &SortieRequirement,
    ) -> Result<SortieFeasibility, LogisticsError> {
        let Some(ledger) = self.ledgers.get(entity_id) else {
            return Err(LogisticsError::UnknownEntity(entity_id.to_owned()));
        };
        let endurance = compute_endurance(ledger, req.required_power_w.max(0.0));
        let mut violations = Vec::new();
        let total_power_w = ledger.consumption.base_power_w + req.required_power_w.max(0.0);
        if total_power_w > ledger.consumption.max_power_w {
            violations.push(SupplyConstraintViolation::PowerDrawExceeded {
                requested_w: total_power_w,
                max_w: ledger.consumption.max_power_w,
            });
        }
        let fuel_needed = ledger.consumption.fuel_kg_per_s
            * req.duration_s.max(0.0)
            * (1.0 + req.reserve_fraction.clamp(0.0, 1.0));
        let projected_fuel = ledger.fuel_kg - fuel_needed;
        if projected_fuel <= 0.0 {
            violations.push(SupplyConstraintViolation::FuelExhausted);
        } else if projected_fuel <= ledger.fuel_bingo_kg {
            violations.push(SupplyConstraintViolation::FuelBelowBingo {
                remaining_kg: projected_fuel,
                bingo_kg: ledger.fuel_bingo_kg,
            });
        }
        let batt_rate =
            ledger.consumption.battery_wh_per_s + req.required_power_w.max(0.0) / 3_600.0;
        let batt_needed =
            batt_rate * req.duration_s.max(0.0) * (1.0 + req.reserve_fraction.clamp(0.0, 1.0));
        let projected_batt = ledger.battery_wh - batt_needed;
        if projected_batt <= 0.0 {
            violations.push(SupplyConstraintViolation::BatteryExhausted);
        } else if projected_batt <= ledger.battery_bingo_wh {
            violations.push(SupplyConstraintViolation::BatteryBelowBingo {
                remaining_wh: projected_batt,
                bingo_wh: ledger.battery_bingo_wh,
            });
        }
        for (kind, &needed) in &req.required_ordnance {
            let available = ledger.ordnance.get(kind).copied().unwrap_or(0);
            if available < needed {
                violations.push(SupplyConstraintViolation::OrdnanceDepleted {
                    ordnance_kind: kind.clone(),
                    requested: needed,
                    available,
                });
            }
        }
        let mut projected_thermal = ledger.thermal;
        let heat_w = total_power_w * ledger.consumption.thermal_load_fraction.clamp(0.0, 1.0)
            + req.extra_heat_w;
        projected_thermal.step(heat_w, req.duration_s.max(0.0));
        if projected_thermal.is_over_budget() {
            violations.push(SupplyConstraintViolation::ThermalBudgetExceeded {
                temperature_c: projected_thermal.temperature_c,
                max_operating_c: projected_thermal.max_operating_c,
            });
        }
        Ok(SortieFeasibility {
            feasible: violations.is_empty(),
            endurance,
            violations,
        })
    }

    /// Captures an exact serializable snapshot.
    #[must_use]
    pub fn snapshot(&self) -> LogisticsStateSnapshot {
        LogisticsStateSnapshot {
            ledgers: self.ledgers.clone(),
            step_index: self.step_index,
            total_ordnance_expended: self.total_ordnance_expended,
            snapshot_digest: self.state_digest(),
        }
    }

    /// Restores state from a previously captured [`LogisticsStateSnapshot`].
    pub fn restore(&mut self, snapshot: &LogisticsStateSnapshot) {
        self.ledgers = snapshot.ledgers.clone();
        self.step_index = snapshot.step_index;
        self.total_ordnance_expended = snapshot.total_ordnance_expended;
    }

    /// Creates an independent forked logistics state from `snapshot`.
    #[must_use]
    pub fn fork(snapshot: &LogisticsStateSnapshot) -> Self {
        let mut state = Self::new();
        state.restore(snapshot);
        state
    }

    /// Computes a canonical SHA-256 content digest across all ledgers and counters.
    #[must_use]
    pub fn state_digest(&self) -> ContentHash {
        let mut h = DomainHasher::new(b"sim-logistics/state/v1");
        h.write_u64(self.step_index);
        h.write_u64(self.total_ordnance_expended);
        h.write_u64(self.ledgers.len() as u64);
        for (id, ledger) in &self.ledgers {
            h.write_bytes(id.as_bytes());
            h.write_u64(ledger.fuel_kg.to_bits());
            h.write_u64(ledger.battery_wh.to_bits());
            h.write_u64(ledger.peak_power_draw_w.to_bits());
            h.write_u64(ledger.thermal.temperature_c.to_bits());
            h.write_u64(ledger.ordnance.len() as u64);
            for (kind, qty) in &ledger.ordnance {
                h.write_bytes(kind.as_bytes());
                h.write_u32(*qty);
            }
        }
        h.finish()
    }
}

fn validate_ledger(ledger: &ResourceLedger) -> Result<(), LogisticsError> {
    if !ledger.fuel_capacity_kg.is_finite() || ledger.fuel_capacity_kg < 0.0 {
        return Err(LogisticsError::InvalidParameter {
            parameter: "fuel_capacity_kg",
            detail: String::from("capacity must be finite and non-negative"),
        });
    }
    if !ledger.battery_capacity_wh.is_finite() || ledger.battery_capacity_wh < 0.0 {
        return Err(LogisticsError::InvalidParameter {
            parameter: "battery_capacity_wh",
            detail: String::from("capacity must be finite and non-negative"),
        });
    }
    if !ledger.consumption.max_power_w.is_finite() || ledger.consumption.max_power_w <= 0.0 {
        return Err(LogisticsError::InvalidParameter {
            parameter: "max_power_w",
            detail: String::from("max_power_w must be finite and positive"),
        });
    }
    Ok(())
}

fn collect_level_violations(ledger: &ResourceLedger, out: &mut Vec<SupplyConstraintViolation>) {
    if ledger.fuel_kg <= 0.0 && ledger.fuel_capacity_kg > 0.0 {
        out.push(SupplyConstraintViolation::FuelExhausted);
    } else if ledger.fuel_capacity_kg > 0.0 && ledger.fuel_kg <= ledger.fuel_bingo_kg {
        out.push(SupplyConstraintViolation::FuelBelowBingo {
            remaining_kg: ledger.fuel_kg,
            bingo_kg: ledger.fuel_bingo_kg,
        });
    }
    if ledger.battery_wh <= 0.0 && ledger.battery_capacity_wh > 0.0 {
        out.push(SupplyConstraintViolation::BatteryExhausted);
    } else if ledger.battery_capacity_wh > 0.0 && ledger.battery_wh <= ledger.battery_bingo_wh {
        out.push(SupplyConstraintViolation::BatteryBelowBingo {
            remaining_wh: ledger.battery_wh,
            bingo_wh: ledger.battery_bingo_wh,
        });
    }
}

fn compute_endurance(ledger: &ResourceLedger, active_power_w: f64) -> EnduranceEstimate {
    let fuel_endurance_s = if ledger.consumption.fuel_kg_per_s > 0.0 {
        ledger.fuel_kg / ledger.consumption.fuel_kg_per_s
    } else {
        f64::INFINITY
    };
    let batt_rate = ledger.consumption.battery_wh_per_s + active_power_w / 3_600.0;
    let battery_endurance_s = if batt_rate > 0.0 {
        ledger.battery_wh / batt_rate
    } else {
        f64::INFINITY
    };
    let bingo_fuel_remaining_s = if ledger.consumption.fuel_kg_per_s > 0.0 {
        (ledger.fuel_kg - ledger.fuel_bingo_kg).max(0.0) / ledger.consumption.fuel_kg_per_s
    } else {
        f64::INFINITY
    };
    let bingo_battery_remaining_s = if batt_rate > 0.0 {
        (ledger.battery_wh - ledger.battery_bingo_wh).max(0.0) / batt_rate
    } else {
        f64::INFINITY
    };
    let fuel_margin_fraction = if ledger.fuel_capacity_kg > 0.0 {
        (ledger.fuel_kg / ledger.fuel_capacity_kg).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let battery_margin_fraction = if ledger.battery_capacity_wh > 0.0 {
        (ledger.battery_wh / ledger.battery_capacity_wh).clamp(0.0, 1.0)
    } else {
        1.0
    };
    EnduranceEstimate {
        fuel_endurance_s,
        battery_endurance_s,
        bingo_fuel_remaining_s,
        bingo_battery_remaining_s,
        limiting_endurance_s: fuel_endurance_s.min(battery_endurance_s),
        fuel_margin_fraction,
        battery_margin_fraction,
    }
}
