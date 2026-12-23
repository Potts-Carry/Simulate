//! Autonomous hero external actor stepping and frozen partial-information enemy contact tracking.

use glam::Vec3;

use crate::c2::engine::C2Engine;
use crate::c2::types::{
    ActorRole, CohortConfig, CohortRole, ExternalActor, Faction, PhaseRegime, TransferCriteria,
};
use crate::c2::wire::SensedContactLobe;
use crate::preset::FlockParams;
use crate::soa::AgentBuffers;

const MAX_STALE_CONTACT_S: f32 = 15.0;

/// Advances one active [`ExternalActor`] along its operator waypoint or autonomous pattern.
pub(crate) fn step_one_actor(
    actor: &mut ExternalActor,
    dt_s: f32,
    t: f32,
    blue_center: Vec3,
    red_center: Vec3,
    all_center: Vec3,
) {
    let pos = Vec3::from_array(actor.pos);
    let vel = Vec3::from_array(actor.vel);
    let (desired_pos, max_speed) = if let Some(tgt) = actor.target {
        (Vec3::from_array(tgt), actor_speed(actor.role))
    } else {
        match actor.role {
            ActorRole::Predator => {
                let prey = match actor.faction {
                    Faction::Red => blue_center,
                    Faction::Blue => red_center,
                    Faction::Neutral => all_center,
                };
                let u = t * 1.15;
                let off = Vec3::new(
                    26.0 * u.sin(),
                    10.0 * (1.0 - u.cos()) - 6.0 * u.sin(),
                    14.0 * (2.0 * u).sin(),
                );
                (prey + off, 28.0)
            }
            ActorRole::Shepherd => {
                let focus = match actor.faction {
                    Faction::Blue => blue_center,
                    Faction::Red => red_center,
                    Faction::Neutral => all_center,
                };
                let u = t * 0.65;
                let off = Vec3::new(16.0 * u.cos(), 4.5 * (u * 1.4).sin(), 18.0 * u.sin());
                (focus + off, 18.0)
            }
            ActorRole::Camera => {
                let u = t * 0.35;
                let off = Vec3::new(28.0 * u.cos(), 10.0, 28.0 * u.sin());
                (all_center + off, 15.0)
            }
        }
    };
    let to_goal = desired_pos - pos;
    let dist = to_goal.length();
    let desired_vel = if dist > 1.0 {
        (to_goal / dist) * max_speed.min(dist * 2.4)
    } else {
        Vec3::ZERO
    };
    let next_vel = vel + (desired_vel - vel) * (dt_s * 4.5).min(1.0);
    let next_pos = pos + next_vel * dt_s;
    actor.pos = next_pos.to_array();
    actor.vel = next_vel.to_array();
}

const fn actor_speed(role: ActorRole) -> f32 {
    match role {
        ActorRole::Predator => 28.0,
        ActorRole::Shepherd => 18.0,
        ActorRole::Camera => 15.0,
    }
}

/// Computes the mean position of active cohorts belonging to `faction`.
pub(crate) fn faction_centroid(
    engine: &C2Engine,
    buffers: &AgentBuffers,
    faction: Faction,
) -> Vec3 {
    let mut sum = Vec3::ZERO;
    let mut n = 0_usize;
    for (i, &cid) in buffers.cohort_id.iter().enumerate() {
        let ok = engine
            .cohort(cid)
            .is_some_and(|c| c.faction == faction && !matches!(c.role, CohortRole::Reserve));
        if !ok {
            continue;
        }
        if let (Some(&x), Some(&y), Some(&z)) = (
            buffers.pos_x.get(i),
            buffers.pos_y.get(i),
            buffers.pos_z.get(i),
        ) {
            sum += Vec3::new(x, y, z);
            n = n.wrapping_add(1);
        }
    }
    if n == 0 {
        overall_centroid(buffers)
    } else {
        sum / (n as f32)
    }
}

/// Computes the mean position across all agents.
pub(crate) fn overall_centroid(buffers: &AgentBuffers) -> Vec3 {
    let n = buffers.len();
    if n == 0 {
        return Vec3::ZERO;
    }
    let mut sum = Vec3::ZERO;
    for ((&x, &y), &z) in buffers
        .pos_x
        .iter()
        .zip(buffers.pos_y.iter())
        .zip(buffers.pos_z.iter())
    {
        sum += Vec3::new(x, y, z);
    }
    sum / (n as f32)
}

/// Advances honest partial-information enemy contact tracks for `observer`, freezing last-sensed
/// position & velocity whenever an enemy cohort leaves all friendly sensor spheres.
pub(crate) fn compute_next_tracks(
    engine: &C2Engine,
    observer: Faction,
    prev: &[SensedContactLobe],
    dt_s: f32,
    buffers: &AgentBuffers,
    step_index: u64,
) -> Vec<SensedContactLobe> {
    let sensors = collect_faction_sensors(engine, observer, buffers);
    let mut out = Vec::new();
    for enemy_cfg in engine.cohorts() {
        if enemy_cfg.faction == observer || enemy_cfg.faction == Faction::Neutral {
            continue;
        }
        let track_id = 1000_u32.wrapping_add(u32::from(enemy_cfg.cohort_id));
        if let Some(fresh) = sense_enemy_cohort(enemy_cfg, track_id, &sensors, buffers, step_index)
        {
            out.push(fresh);
        } else if let Some(old) = prev.iter().find(|t| t.track_id == track_id) {
            let next_stale = old.staleness_s + dt_s;
            if next_stale <= MAX_STALE_CONTACT_S {
                let mut frozen = old.clone();
                frozen.staleness_s = next_stale;
                frozen.uncertainty_radius_m += dt_s * 1.8;
                frozen.confidence = (frozen.confidence * (1.0 - dt_s * 0.08)).max(0.05);
                out.push(frozen);
            }
        }
    }
    out
}

/// Collects `(center, sensor_radius_m)` spheres for every active cohort and actor of `observer`.
pub(crate) fn collect_faction_sensors(
    engine: &C2Engine,
    observer: Faction,
    buffers: &AgentBuffers,
) -> Vec<(Vec3, f32)> {
    let mut sensors = Vec::new();
    for cfg in engine.cohorts() {
        if cfg.faction != observer || cfg.sensor_radius_m <= 0.0 {
            continue;
        }
        let mut sum = Vec3::ZERO;
        let mut count = 0_usize;
        for (i, &cid) in buffers.cohort_id.iter().enumerate() {
            if cid != cfg.cohort_id {
                continue;
            }
            if let (Some(&x), Some(&y), Some(&z)) = (
                buffers.pos_x.get(i),
                buffers.pos_y.get(i),
                buffers.pos_z.get(i),
            ) {
                sum += Vec3::new(x, y, z);
                count = count.wrapping_add(1);
            }
        }
        if count > 0 {
            sensors.push((sum / (count as f32), cfg.sensor_radius_m));
        }
    }
    for actor in engine.actors() {
        if actor.active && actor.faction == observer && actor.sensor_radius_m > 0.0 {
            sensors.push((Vec3::from_array(actor.pos), actor.sensor_radius_m));
        }
    }
    sensors
}

fn sense_enemy_cohort(
    enemy_cfg: &CohortConfig,
    track_id: u32,
    sensors: &[(Vec3, f32)],
    buffers: &AgentBuffers,
    step_index: u64,
) -> Option<SensedContactLobe> {
    if sensors.is_empty() {
        return None;
    }
    let mut sum_pos = Vec3::ZERO;
    let mut sum_vel = Vec3::ZERO;
    let mut detected = 0_usize;
    let mut min_dist = f32::INFINITY;
    let mut reach = 0.0_f32;

    for (i, &cid) in buffers.cohort_id.iter().enumerate() {
        if cid != enemy_cfg.cohort_id {
            continue;
        }
        let (Some(&px), Some(&py), Some(&pz), Some(&vx), Some(&vy), Some(&vz)) = (
            buffers.pos_x.get(i),
            buffers.pos_y.get(i),
            buffers.pos_z.get(i),
            buffers.vel_x.get(i),
            buffers.vel_y.get(i),
            buffers.vel_z.get(i),
        ) else {
            continue;
        };
        let p = Vec3::new(px, py, pz);
        let mut best_d = f32::INFINITY;
        let mut best_reach = 0.0_f32;
        for &(sc, sr) in sensors {
            let d = (p - sc).length();
            if d <= sr && d < best_d {
                (best_d, best_reach) = (d, sr);
            }
        }
        if best_d.is_finite() {
            sum_pos += p;
            sum_vel += Vec3::new(vx, vy, vz);
            detected = detected.wrapping_add(1);
            if best_d < min_dist {
                (min_dist, reach) = (best_d, best_reach);
            }
        }
    }
    if detected == 0 {
        return None;
    }
    let inv = 1.0 / (detected as f32);
    let noise = deterministic_sensor_jitter(track_id, step_index);
    let uncertainty = 3.5 + min_dist * 0.11;
    let est_center = sum_pos * inv + noise * (uncertainty * 0.25);
    let est_vel = sum_vel * inv + noise * 0.8;
    // Judged from range alone: the share of the cohort detected would reveal its true size.
    let closeness = 1.0 - (min_dist / reach.max(1.0)).clamp(0.0, 1.0);
    Some(SensedContactLobe {
        track_id,
        faction: enemy_cfg.faction,
        centroid: est_center.to_array(),
        uncertainty_radius_m: uncertainty,
        estimated_count: detected,
        last_vel_hint: est_vel.to_array(),
        staleness_s: 0.0,
        confidence: 0.30 + 0.68 * closeness,
    })
}

/// Deterministic zero-allocation sensor drift vector keyed by track id and step index.
///
/// Hermite-interpolates keyframes spaced 90 steps apart (1.5 s at 60 Hz) so partial-info
/// contact tracks drift realistically without high-frequency per-tick pixel buzz.
pub(crate) fn deterministic_sensor_jitter(seed_id: u32, step_index: u64) -> Vec3 {
    const PERIOD_STEPS: u64 = 90;
    let k0 = step_index / PERIOD_STEPS;
    let k1 = k0.wrapping_add(1);
    let t = (step_index % PERIOD_STEPS) as f32 / (PERIOD_STEPS as f32);
    let smooth = t * t * (3.0 - 2.0 * t);
    let a = jitter_keyframe(seed_id, k0);
    let b = jitter_keyframe(seed_id, k1);
    a.lerp(b, smooth)
}

fn jitter_keyframe(seed_id: u32, keyframe: u64) -> Vec3 {
    let mut s = (u64::from(seed_id) << 32) ^ keyframe.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let mut next_signed = || -> f32 {
        s = s
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let u = ((s >> 40) as u32) as f32 / ((1_u32 << 24) as f32);
        u * 2.0 - 1.0
    };
    Vec3::new(next_signed(), next_signed() * 0.4, next_signed())
}

/// Scores an agent for [`TransferCriteria`] ranking (higher score transfers first).
pub(crate) fn transfer_score(
    idx: usize,
    buffers: &AgentBuffers,
    criteria: TransferCriteria,
) -> f32 {
    let bat = buffers.battery_pct.get(idx).copied().unwrap_or(50.0);
    let pos = Vec3::new(
        buffers.pos_x.get(idx).copied().unwrap_or(0.0),
        buffers.pos_y.get(idx).copied().unwrap_or(0.0),
        buffers.pos_z.get(idx).copied().unwrap_or(0.0),
    );
    match criteria {
        TransferCriteria::HighestBattery => bat,
        TransferCriteria::LowestBattery => -bat,
        TransferCriteria::SpatialLasso { center, radius_m } => {
            let d = (pos - Vec3::from_array(center)).length();
            let inside_bonus = if d <= radius_m.max(0.5) { 1_000.0 } else { 0.0 };
            inside_bonus - d
        }
        TransferCriteria::Flank { axis } => pos.dot(Vec3::from_array(axis).normalize_or(Vec3::Z)),
    }
}

/// Steers coupling weights toward the operator-selected `$P$`–`$M$` phase regime.
pub(crate) fn apply_phase_regime(regime: PhaseRegime, params: &mut FlockParams) {
    match regime {
        PhaseRegime::Ribbon => {
            params.align_weight = 5.4;
            params.cohesion_weight = 3.2;
            params.sep_weight = 6.2;
            params.torus_radius_m = 0.0;
        }
        PhaseRegime::Torus => {
            params.align_weight = 4.2;
            params.cohesion_weight = 5.6;
            params.sep_weight = 5.2;
            params.torus_radius_m = 22.0;
            params.torus_band_m = 7.0;
            params.torus_swirl_weight = 8.5;
        }
        PhaseRegime::Stream => {
            params.align_weight = 9.2;
            params.cohesion_weight = 2.6;
            params.sep_weight = 5.8;
            params.torus_radius_m = 0.0;
        }
        PhaseRegime::Split => {
            params.align_weight = 3.2;
            params.cohesion_weight = 1.6;
            params.sep_weight = 10.5;
            params.torus_radius_m = 0.0;
        }
    }
}
