//! Checks an operator command before it touches the world, so a bad request is refused whole.

use crate::c2::engine::C2Engine;
use crate::c2::types::{
    BatteryRotationPolicy, CohortConfig, ExternalActor, MAX_COHORTS, SpatialField, TransferCriteria,
};
use crate::c2::wire::SwarmControlCommand;
use crate::world::FlockError;

/// Most spatial fields one engine holds; each is evaluated for every agent on every step.
pub const MAX_FIELDS: usize = 64;
/// Most external actors one engine holds.
pub const MAX_ACTORS: usize = 64;
/// Most turn-wave impulses in flight at once.
pub const MAX_TURN_WAVES: usize = 64;

/// Checks that `cmd` names existing cohorts, holds finite numbers, and fits the engine's limits.
///
/// # Errors
/// Returns the first [`FlockError`] that makes the command unusable.
pub(crate) fn validate_command(
    engine: &C2Engine,
    cmd: &SwarmControlCommand,
) -> Result<(), FlockError> {
    match cmd {
        SwarmControlCommand::TransferFraction(tf) => {
            known_cohort(engine, tf.from_cohort)?;
            known_cohort(engine, tf.to_cohort)?;
            finite("fraction", &[tf.fraction])?;
            match tf.criteria {
                TransferCriteria::SpatialLasso { center, radius_m } => {
                    finite("lasso", &center)?;
                    finite("lasso", &[radius_m])
                }
                TransferCriteria::Flank { axis } => finite("flank axis", &axis),
                TransferCriteria::HighestBattery | TransferCriteria::LowestBattery => Ok(()),
            }
        }
        SwarmControlCommand::SetBatteryRotation(policy) => validate_policy(engine, policy),
        SwarmControlCommand::UpsertCohort(cfg) => validate_cohort(cfg),
        SwarmControlCommand::UpsertField(field) => validate_field(engine, field),
        SwarmControlCommand::UpsertActor(actor) => validate_actor(engine, actor),
        SwarmControlCommand::TriggerTurnWave(wave) => {
            if let Some(cohort) = wave.cohort_filter {
                known_cohort(engine, cohort)?;
            }
            finite("turn wave", &wave.origin)?;
            finite("turn wave", &wave.torque)?;
            finite("turn wave", &[wave.radius_m, wave.ttl_s])?;
            room("turn waves", engine.turn_waves().len(), MAX_TURN_WAVES)
        }
        SwarmControlCommand::TriggerManualRotation {
            from_cohort,
            fraction,
        } => {
            known_cohort(engine, *from_cohort)?;
            finite("fraction", &[*fraction])?;
            if engine.rotation_policy().is_none() {
                return Err(FlockError::NoRotationPolicy);
            }
            Ok(())
        }
        SwarmControlCommand::RequestKeyClip { .. } => Err(FlockError::NeedsRenderer),
        SwarmControlCommand::RemoveField { .. }
        | SwarmControlCommand::RemoveActor { .. }
        | SwarmControlCommand::SetPhaseRegime { .. }
        | SwarmControlCommand::LoadDrill { .. } => Ok(()),
    }
}

fn known_cohort(engine: &C2Engine, cohort_id: u8) -> Result<(), FlockError> {
    engine
        .cohort(cohort_id)
        .map(|_| ())
        .ok_or(FlockError::UnknownCohort(cohort_id))
}

fn finite(what: &'static str, values: &[f32]) -> Result<(), FlockError> {
    if values.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(FlockError::NotFinite(what))
    }
}

fn room(what: &'static str, held: usize, limit: usize) -> Result<(), FlockError> {
    if held < limit {
        Ok(())
    } else {
        Err(FlockError::LimitReached { what, limit })
    }
}

fn validate_policy(engine: &C2Engine, policy: &BatteryRotationPolicy) -> Result<(), FlockError> {
    known_cohort(engine, policy.rtb_cohort)?;
    known_cohort(engine, policy.reserve_cohort)?;
    for &cohort in &policy.active_cohorts {
        known_cohort(engine, cohort)?;
    }
    finite("home base", &policy.home_base)?;
    finite(
        "battery limits",
        &[
            policy.low_battery_threshold_pct,
            policy.ready_battery_pct,
            policy.base_radius_m,
        ],
    )
}

fn validate_cohort(cfg: &CohortConfig) -> Result<(), FlockError> {
    if usize::from(cfg.cohort_id) >= MAX_COHORTS {
        return Err(FlockError::LimitReached {
            what: "cohorts",
            limit: MAX_COHORTS,
        });
    }
    finite("cohort goal", &cfg.goal)?;
    finite("cohort home base", &cfg.home_base)?;
    finite(
        "cohort rates",
        &[
            cfg.target_speed_mps,
            cfg.drain_pct_per_s,
            cfg.recharge_pct_per_s,
            cfg.sensor_radius_m,
        ],
    )
}

fn validate_field(engine: &C2Engine, field: &SpatialField) -> Result<(), FlockError> {
    use crate::c2::types::SpatialFieldKind::{Attractor, FlowCorridor, Repulsor, Vortex};
    finite("field", &field.center)?;
    finite("field", &[field.radius_m])?;
    match field.kind {
        Attractor { strength } | Repulsor { strength } => finite("field", &[strength]),
        FlowCorridor {
            direction,
            strength,
        } => finite("field", &direction).and_then(|()| finite("field", &[strength])),
        Vortex { axis, swirl } => finite("field", &axis).and_then(|()| finite("field", &[swirl])),
    }?;
    if engine.fields().iter().any(|f| f.id == field.id) {
        return Ok(());
    }
    room("spatial fields", engine.fields().len(), MAX_FIELDS)
}

fn validate_actor(engine: &C2Engine, actor: &ExternalActor) -> Result<(), FlockError> {
    finite("actor", &actor.pos)?;
    finite("actor", &actor.vel)?;
    finite("actor", &actor.target.unwrap_or_default())?;
    finite(
        "actor",
        &[
            actor.sensor_radius_m,
            actor.influence_radius_m,
            actor.influence_strength,
        ],
    )?;
    if engine.actors().iter().any(|a| a.id == actor.id) {
        return Ok(());
    }
    room("actors", engine.actors().len(), MAX_ACTORS)
}
