use std::collections::BTreeMap;

use sim_oms::ElementId;
use sim_spacetime::SimInstant;

use crate::{
    ConsumptionProfile, LogisticsError, LogisticsState, ResourceLedger, SortieRequirement,
    SupplyConstraintViolation, ThermalBudget,
};

fn sample_ledger(id: &str) -> ResourceLedger {
    let mut ordnance = BTreeMap::new();
    ordnance.insert(String::from("AAM"), 4);
    ResourceLedger {
        entity_id: ElementId(String::from(id)),
        fuel_kg: 1_000.0,
        fuel_capacity_kg: 1_000.0,
        fuel_bingo_kg: 250.0,
        battery_wh: 500.0,
        battery_capacity_wh: 500.0,
        battery_bingo_wh: 100.0,
        ordnance,
        peak_power_draw_w: 0.0,
        thermal: ThermalBudget {
            ambient_c: 20.0,
            temperature_c: 25.0,
            derate_threshold_c: 70.0,
            max_operating_c: 85.0,
            thermal_capacity_j_per_c: 500.0,
            dissipation_w_per_c: 5.0,
        },
        consumption: ConsumptionProfile {
            fuel_kg_per_s: 1.0,
            battery_wh_per_s: 0.5,
            base_power_w: 200.0,
            max_power_w: 1_200.0,
            thermal_load_fraction: 0.4,
        },
        violations: Vec::new(),
    }
}

#[test]
fn fuel_bingo_power_thermal_and_ordnance_violations_trigger() -> Result<(), LogisticsError> {
    let mut state = LogisticsState::new();
    state.register_entity(sample_ledger("blue-1"))?;

    let report = state.step_entity("blue-1", SimInstant::START, 800.0, 1_500.0, 400.0)?;
    assert!(
        report
            .violations
            .iter()
            .any(|v| matches!(v, SupplyConstraintViolation::FuelBelowBingo { .. }))
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| matches!(v, SupplyConstraintViolation::PowerDrawExceeded { .. }))
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| matches!(v, SupplyConstraintViolation::ThermalBudgetExceeded { .. }))
    );

    let ok_exp = state.consume_ordnance("blue-1", "AAM", 3)?;
    assert!(ok_exp.is_empty());
    let short_exp = state.consume_ordnance("blue-1", "AAM", 2)?;
    assert_eq!(short_exp.len(), 1);
    assert!(matches!(
        short_exp.first(),
        Some(SupplyConstraintViolation::OrdnanceDepleted {
            requested: 2,
            available: 1,
            ..
        })
    ));
    Ok(())
}

#[test]
fn sortie_feasibility_and_snapshot_fork_determinism() -> Result<(), LogisticsError> {
    let mut state = LogisticsState::new();
    state.register_entity(sample_ledger("blue-1"))?;

    let mut req_ord = BTreeMap::new();
    req_ord.insert(String::from("AAM"), 2);
    let good = state.check_sortie_feasibility(
        "blue-1",
        &SortieRequirement {
            duration_s: 300.0,
            required_power_w: 400.0,
            extra_heat_w: 0.0,
            required_ordnance: req_ord.clone(),
            reserve_fraction: 0.1,
        },
    )?;
    assert!(good.feasible);

    let bad = state.check_sortie_feasibility(
        "blue-1",
        &SortieRequirement {
            duration_s: 1_200.0,
            required_power_w: 1_400.0,
            extra_heat_w: 500.0,
            required_ordnance: req_ord,
            reserve_fraction: 0.1,
        },
    )?;
    assert!(!bad.feasible);
    assert!(bad.violations.len() >= 3);

    let snap = state.snapshot();
    let mut fork_a = LogisticsState::fork(&snap);
    let mut fork_b = LogisticsState::fork(&snap);
    let _a = fork_a.step_entity("blue-1", SimInstant::START, 60.0, 200.0, 10.0)?;
    let _b = fork_b.step_entity("blue-1", SimInstant::START, 60.0, 200.0, 10.0)?;
    assert_eq!(fork_a.state_digest(), fork_b.state_digest());
    Ok(())
}
