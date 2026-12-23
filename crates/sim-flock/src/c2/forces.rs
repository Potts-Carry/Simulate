//! Per-agent C2 steering forces, spatial fields, external actors, turn-wave impulses,
//! and deterministic battery drain / base recharge integration.

use glam::Vec3;

use crate::c2::engine::C2Engine;
use crate::c2::types::{ActorRole, CohortConfig, CohortRole, Faction, SpatialFieldKind};

/// Per-agent C2 contribution evaluated read-only during a parallel SoA step.
#[derive(Debug, Clone, Copy, Default)]
pub struct C2AgentContrib {
    /// Additional steering acceleration (m/s²).
    pub force: Vec3,
    /// Additional ISM angular spin torque.
    pub torque: Vec3,
    /// Additional agitation intensity `[0, 1]`.
    pub agitation: f32,
    /// Next battery percentage `[0, 100]`.
    pub next_battery_pct: f32,
}

/// Evaluates all cohort goals, spatial fields, external actors, turn-wave impulses,
/// and battery drain/recharge for a single agent.
#[must_use]
pub fn evaluate_c2_agent(
    c2: &C2Engine,
    pos: Vec3,
    vel: Vec3,
    cohort_id: u8,
    battery_pct: f32,
    dt_s: f32,
) -> C2AgentContrib {
    let cohort = c2.cohort(cohort_id);
    let faction = cohort.map_or(Faction::Blue, |c| c.faction);
    let mut out = C2AgentContrib {
        next_battery_pct: update_battery(c2, cohort, pos, battery_pct, dt_s),
        ..C2AgentContrib::default()
    };

    if let Some(cfg) = cohort {
        out.force += cohort_goal_force(cfg, pos, vel) + cruise_speed_force(cfg, vel);
    }
    out.force += evaluate_spatial_fields(c2, faction, cohort_id, pos);
    let (actor_force, actor_agit) = evaluate_external_actors(c2, faction, pos, vel);
    out.force += actor_force;
    out.agitation = actor_agit;
    out.torque += evaluate_turn_waves(c2, cohort_id, pos);
    out
}

fn update_battery(
    c2: &C2Engine,
    cohort: Option<&CohortConfig>,
    pos: Vec3,
    battery_pct: f32,
    dt_s: f32,
) -> f32 {
    let Some(cfg) = cohort else {
        return battery_pct;
    };
    let policy_base = c2
        .rotation_policy()
        .filter(|p| {
            p.enabled && (cfg.cohort_id == p.rtb_cohort || cfg.cohort_id == p.reserve_cohort)
        })
        .map(|p| (Vec3::from_array(p.home_base), p.base_radius_m));
    let (base_pos, base_r) = policy_base.unwrap_or((Vec3::from_array(cfg.home_base), 14.0));
    let near_base = (pos - base_pos).length_squared() <= base_r * base_r;

    let delta = if matches!(cfg.role, CohortRole::Rtb | CohortRole::Reserve) && near_base {
        cfg.recharge_pct_per_s * dt_s
    } else if matches!(cfg.role, CohortRole::Reserve) {
        // Reserve circling just outside base slowly tops off instead of draining.
        cfg.recharge_pct_per_s * 0.25 * dt_s
    } else {
        -cfg.drain_pct_per_s * dt_s
    };
    (battery_pct + delta).clamp(0.0, 100.0)
}

/// Pushes an agent along its path toward the cohort's preferred cruise speed.
fn cruise_speed_force(cfg: &CohortConfig, vel: Vec3) -> Vec3 {
    let short_by = cfg.target_speed_mps - vel.length();
    vel.normalize_or(Vec3::ZERO) * (short_by * 0.6).clamp(-6.0, 6.0)
}

fn cohort_goal_force(cfg: &CohortConfig, pos: Vec3, vel: Vec3) -> Vec3 {
    match cfg.role {
        CohortRole::Rtb => {
            let base = Vec3::from_array(cfg.home_base);
            let to_base = base - pos;
            let dist = to_base.length();
            if dist > 4.0 {
                (to_base / dist) * 14.5
            } else {
                // Gentle holding orbit right over recharge base.
                let radial = Vec3::new(pos.x - base.x, 0.0, pos.z - base.z);
                let tang = Vec3::new(-radial.z, 0.0, radial.x).normalize_or(Vec3::X);
                tang * 7.0 + to_base * 0.8
            }
        }
        CohortRole::Reserve => {
            let base = Vec3::from_array(cfg.home_base);
            let rel = pos - base;
            let horiz = Vec3::new(rel.x, 0.0, rel.z);
            let r = horiz.length().max(0.1);
            let orbit_r = 9.5_f32;
            let radial_err = orbit_r - r;
            let radial_dir = horiz / r;
            let tang = Vec3::new(-radial_dir.z, 0.0, radial_dir.x);
            tang * 8.5 + radial_dir * (radial_err * 0.9) - Vec3::Y * (rel.y * 0.9)
        }
        _ => {
            let goal = Vec3::from_array(cfg.goal);
            let to_goal = goal - pos;
            let dist = to_goal.length();
            if dist < 1e-3 {
                return Vec3::ZERO;
            }
            let dir = to_goal / dist;
            let pull = if dist > 16.0 {
                9.5
            } else if dist > 6.0 {
                5.5
            } else {
                // Orbit smoothly around the objective once reached instead of stalling.
                let tang = Vec3::new(-dir.z, 0.0, dir.x).normalize_or(Vec3::X);
                let speed_align = (vel.normalize_or(tang) * 0.3 + tang * 0.7).normalize_or(tang);
                return speed_align * 6.5 + dir * 2.0;
            };
            dir * pull
        }
    }
}

fn evaluate_spatial_fields(c2: &C2Engine, faction: Faction, cohort_id: u8, pos: Vec3) -> Vec3 {
    let mut sum = Vec3::ZERO;
    for field in c2.fields() {
        if let Some(ff) = field.faction_filter
            && ff != faction
        {
            continue;
        }
        if let Some(cf) = field.cohort_filter
            && cf != cohort_id
        {
            continue;
        }
        let center = Vec3::from_array(field.center);
        let radius = field.radius_m.max(1.0);
        let rel = pos - center;
        let dist = rel.length();
        if dist >= radius {
            continue;
        }
        let falloff = (1.0 - dist / radius).clamp(0.0, 1.0);
        let smooth = falloff * falloff * (3.0 - 2.0 * falloff);
        match field.kind {
            SpatialFieldKind::Attractor { strength } => {
                if dist > 0.5 {
                    sum -= (rel / dist) * (strength * smooth);
                }
            }
            SpatialFieldKind::Repulsor { strength } => {
                let away = if dist > 1e-3 { rel / dist } else { Vec3::Y };
                sum += away * (strength * (0.35 + 0.65 * falloff));
            }
            SpatialFieldKind::FlowCorridor {
                direction,
                strength,
            } => {
                let dir = Vec3::from_array(direction).normalize_or(Vec3::X);
                sum += dir * (strength * (0.4 + 0.6 * smooth));
            }
            SpatialFieldKind::Vortex { axis, swirl } => {
                let ax = Vec3::from_array(axis).normalize_or(Vec3::Y);
                let tang = ax.cross(rel).normalize_or(Vec3::X);
                sum += tang * (swirl * smooth);
            }
        }
    }
    sum
}

fn evaluate_external_actors(c2: &C2Engine, faction: Faction, pos: Vec3, vel: Vec3) -> (Vec3, f32) {
    let mut force = Vec3::ZERO;
    let mut max_agit = 0.0_f32;
    for actor in c2.actors() {
        if !actor.active {
            continue;
        }
        let apos = Vec3::from_array(actor.pos);
        let avel = Vec3::from_array(actor.vel);
        let rel = pos - apos;
        let dist = rel.length();
        let radius = actor.influence_radius_m.max(0.5);
        if dist >= radius || dist < 1e-4 {
            continue;
        }
        let closeness = (1.0 - dist / radius).clamp(0.0, 1.0);
        match actor.role {
            ActorRole::Predator => {
                // Predators scatter opposing/neutral collectives aggressively; mild clearance for friendlies.
                let is_enemy = actor.faction != faction || faction == Faction::Neutral;
                let weight = if is_enemy {
                    actor.influence_strength
                } else {
                    actor.influence_strength * 0.2
                };
                let p_fwd = avel.normalize_or(Vec3::X);
                let radial = rel / dist;
                let perp = (rel - p_fwd * rel.dot(p_fwd))
                    .normalize_or(vel.cross(Vec3::Y).normalize_or(Vec3::Z));
                let escape = (perp * 0.72 + radial * 0.68).normalize_or(radial);
                let boost = if dist < 8.5 && is_enemy {
                    3.2
                } else {
                    1.0 + closeness * closeness * 2.0
                };
                force += escape * (weight * boost);
                if is_enemy {
                    max_agit = max_agit.max((closeness * 1.4).clamp(0.0, 1.0));
                }
            }
            ActorRole::Shepherd => {
                // Friendly or neutral shepherd steers agents gently along its motion + lateral herding.
                let afwd = avel.normalize_or(Vec3::X);
                let radial = rel / dist;
                let herd = (afwd * 0.65 + radial * 0.35).normalize_or(afwd);
                force += herd * (actor.influence_strength * closeness);
            }
            ActorRole::Camera => {
                // Camera maintains a tiny collision-avoidance bubble without perturbing the flock.
                if dist < 4.5 {
                    let push = (4.5 - dist) / 4.5;
                    force += (rel / dist) * (actor.influence_strength * push);
                }
            }
        }
    }
    (force, max_agit)
}

fn evaluate_turn_waves(c2: &C2Engine, cohort_id: u8, pos: Vec3) -> Vec3 {
    let mut torque = Vec3::ZERO;
    for wave in c2.turn_waves() {
        if let Some(cf) = wave.cohort_filter
            && cf != cohort_id
        {
            continue;
        }
        let dist = (pos - Vec3::from_array(wave.origin)).length();
        let radius = wave.radius_m.max(1.0);
        if dist >= radius {
            continue;
        }
        let ramp = (1.0 - dist / radius).clamp(0.0, 1.0);
        torque += Vec3::from_array(wave.torque) * ramp;
    }
    torque
}
