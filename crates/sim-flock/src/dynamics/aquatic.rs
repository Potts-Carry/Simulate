//! Aquatic dynamics: Couzin 3-zone torus, predator fountain vacuole, dipolar burst-and-coast,
//! and classic Reynolds (1987) Boids baseline.

use glam::Vec3;

use crate::c2::forces::evaluate_c2_agent;
use crate::dynamics::math::{
    clamp_vec_len, compute_banking_up, deterministic_noise_vec, elliptic_boundary_force,
    rotate_toward_bounded, torus_containment_force,
};
use crate::dynamics::{AgentNext, StepContext};
use crate::grid::SpatialGrid;
use crate::preset::{FlockParams, FlockPreset};
use crate::soa::AgentBuffers;

#[derive(Debug, Clone, Copy)]
struct AquaticSample {
    pos: Vec3,
    vel: Vec3,
    dir: Vec3,
    speed: f32,
    bank: f32,
    phase: f32,
    agitation: f32,
    burst_timer: f32,
    cohort_id: u8,
    battery_pct: f32,
}

#[derive(Debug, Default)]
struct ZoneAccum {
    zor: Vec3,
    zoo: Vec3,
    zoa: Vec3,
    dipole: Vec3,
    zor_n: usize,
    zoo_n: usize,
    zoa_n: usize,
    max_nbr_agit: f32,
}

/// Steps a fish agent using Couzin et al. (2002) ZOR/ZOO/ZOA with blind cone, optional
/// dipolar hydrodynamic coupling, burst-and-coast swimming, and pelagic predator evasion.
#[must_use]
pub fn step_aquatic(
    agent_idx: usize,
    cur: &AgentBuffers,
    grid: &SpatialGrid,
    params: &FlockParams,
    ctx: &StepContext<'_>,
) -> AgentNext {
    let s = load_aquatic_sample(agent_idx, cur, params.speed_cruise);
    let mut acc = ZoneAccum::default();
    let zor2 = params.sep_radius_m * params.sep_radius_m;
    let zoo2 = params.align_radius_m * params.align_radius_m;
    let zoa2 = params.cohesion_radius_m * params.cohesion_radius_m;

    grid.for_each_in_radius(s.pos.x, s.pos.y, s.pos.z, params.cohesion_radius_m, |j| {
        if j == agent_idx {
            return;
        }
        let (Some(&nx), Some(&ny), Some(&nz)) =
            (cur.pos_x.get(j), cur.pos_y.get(j), cur.pos_z.get(j))
        else {
            return;
        };
        let rel = Vec3::new(nx - s.pos.x, ny - s.pos.y, nz - s.pos.z);
        let d2 = rel.length_squared();
        if d2 <= 1e-6 || d2 > zoa2 {
            return;
        }
        let dist = d2.sqrt();
        let dir_to_n = rel / dist;
        if s.dir.dot(dir_to_n) < params.fov_cos {
            return;
        }
        accumulate_couzin_zone(j, cur, s.dir, dir_to_n, d2, dist, zor2, zoo2, &mut acc);
    });

    let (desired_dir, force, agitation_next, next_battery_pct) =
        combine_aquatic_forces(agent_idx, s, &acc, params, ctx);
    integrate_aquatic(
        s,
        desired_dir,
        force,
        agitation_next,
        next_battery_pct,
        params,
        ctx,
    )
}

/// Steps a classic Reynolds (1987) fixed-radius isotropic Boids baseline agent.
#[must_use]
pub fn step_boids(
    agent_idx: usize,
    cur: &AgentBuffers,
    grid: &SpatialGrid,
    params: &FlockParams,
    ctx: &StepContext<'_>,
) -> AgentNext {
    let s = load_aquatic_sample(agent_idx, cur, params.speed_cruise);
    let mut accel = accumulate_boids_steering(agent_idx, s, cur, grid, params);
    accel += elliptic_boundary_force(
        s.pos,
        params.boundary_center,
        params.boundary_half_extents,
        params.boundary_weight,
    );
    let mut next_battery_pct = s.battery_pct;
    if let Some(c2) = ctx.c2 {
        let contrib = evaluate_c2_agent(c2, s.pos, s.vel, s.cohort_id, s.battery_pct, ctx.dt_s);
        accel += contrib.force;
        next_battery_pct = contrib.next_battery_pct;
    }
    accel += deterministic_noise_vec(agent_idx, ctx.step_index) * params.noise_strength;
    accel = clamp_vec_len(accel, params.max_accel_mps2);

    let dt = ctx.dt_s;
    let raw_vel = s.vel + accel * dt;
    let speed = raw_vel.length().clamp(params.speed_min, params.speed_max);
    let next_dir = raw_vel.normalize_or(s.dir);
    let next_vel = next_dir * speed;
    let level_right = next_dir.cross(Vec3::Y).normalize_or(Vec3::Z);
    let up = level_right.cross(next_dir).normalize_or(Vec3::Y);

    AgentNext {
        pos: s.pos + next_vel * dt,
        vel: next_vel,
        up,
        bank_rad: 0.0,
        spin: Vec3::ZERO,
        phase: (s.phase + 14.0 * dt) % std::f32::consts::TAU,
        agitation: 0.0,
        burst_timer: 0.0,
        cohort_id: s.cohort_id,
        battery_pct: next_battery_pct,
    }
}

fn accumulate_boids_steering(
    agent_idx: usize,
    s: AquaticSample,
    cur: &AgentBuffers,
    grid: &SpatialGrid,
    params: &FlockParams,
) -> Vec3 {
    let mut sep = Vec3::ZERO;
    let mut ali = Vec3::ZERO;
    let mut coh = Vec3::ZERO;
    let mut sep_n = 0usize;
    let mut ali_n = 0usize;
    let mut coh_n = 0usize;
    let sep2 = params.sep_radius_m * params.sep_radius_m;
    let ali2 = params.align_radius_m * params.align_radius_m;
    let coh2 = params.cohesion_radius_m * params.cohesion_radius_m;

    grid.for_each_in_radius(s.pos.x, s.pos.y, s.pos.z, params.cohesion_radius_m, |j| {
        if j == agent_idx {
            return;
        }
        let (Some(&nx), Some(&ny), Some(&nz)) =
            (cur.pos_x.get(j), cur.pos_y.get(j), cur.pos_z.get(j))
        else {
            return;
        };
        let rel = Vec3::new(nx - s.pos.x, ny - s.pos.y, nz - s.pos.z);
        let d2 = rel.length_squared();
        if d2 <= 1e-6 || d2 > coh2 {
            return;
        }
        let dist = d2.sqrt();
        if d2 < sep2 {
            sep -= (rel / dist) * ((params.sep_radius_m - dist) / params.sep_radius_m);
            sep_n = sep_n.saturating_add(1);
        }
        if d2 < ali2 {
            let nvel = Vec3::new(
                cur.vel_x.get(j).copied().unwrap_or(0.0),
                cur.vel_y.get(j).copied().unwrap_or(0.0),
                cur.vel_z.get(j).copied().unwrap_or(0.0),
            );
            ali += nvel;
            ali_n = ali_n.saturating_add(1);
        }
        coh += rel;
        coh_n = coh_n.saturating_add(1);
    });

    let mut accel = Vec3::ZERO;
    if sep_n > 0 {
        accel += sep * params.sep_weight;
    }
    if ali_n > 0 {
        accel += ((ali / (ali_n as f32)) - s.vel) * (params.align_weight * 0.25);
    }
    if coh_n > 0 {
        accel += (coh / (coh_n as f32)) * (params.cohesion_weight * 0.35);
    }
    accel
}

fn load_aquatic_sample(i: usize, cur: &AgentBuffers, cruise: f32) -> AquaticSample {
    let pos = Vec3::new(
        cur.pos_x.get(i).copied().unwrap_or(0.0),
        cur.pos_y.get(i).copied().unwrap_or(0.0),
        cur.pos_z.get(i).copied().unwrap_or(0.0),
    );
    let vel = Vec3::new(
        cur.vel_x.get(i).copied().unwrap_or(cruise),
        cur.vel_y.get(i).copied().unwrap_or(0.0),
        cur.vel_z.get(i).copied().unwrap_or(0.0),
    );
    let speed = vel.length().max(0.05);
    AquaticSample {
        pos,
        vel,
        dir: vel / speed,
        speed,
        bank: cur.bank_rad.get(i).copied().unwrap_or(0.0),
        phase: cur.phase.get(i).copied().unwrap_or(0.0),
        agitation: cur.agitation.get(i).copied().unwrap_or(0.0),
        burst_timer: cur.burst_timer.get(i).copied().unwrap_or(0.0),
        cohort_id: cur.cohort_id.get(i).copied().unwrap_or(0),
        battery_pct: cur.battery_pct.get(i).copied().unwrap_or(100.0),
    }
}

#[allow(clippy::too_many_arguments)]
fn accumulate_couzin_zone(
    j: usize,
    cur: &AgentBuffers,
    my_dir: Vec3,
    dir_to_n: Vec3,
    d2: f32,
    dist: f32,
    zor2: f32,
    zoo2: f32,
    acc: &mut ZoneAccum,
) {
    let n_agit = cur.agitation.get(j).copied().unwrap_or(0.0);
    if n_agit > acc.max_nbr_agit {
        acc.max_nbr_agit = n_agit;
    }
    if d2 < zor2 {
        acc.zor -= dir_to_n;
        acc.zor_n = acc.zor_n.saturating_add(1);
        return;
    }
    let nvel = Vec3::new(
        cur.vel_x.get(j).copied().unwrap_or(0.0),
        cur.vel_y.get(j).copied().unwrap_or(0.0),
        cur.vel_z.get(j).copied().unwrap_or(0.0),
    );
    let ndir = nvel.normalize_or(my_dir);
    if d2 < zoo2 {
        acc.zoo += ndir;
        acc.zoo_n = acc.zoo_n.saturating_add(1);
        // Filella et al. (2018) far-field hydrodynamic dipole velocity field (softened core).
        let cos_theta = my_dir.dot(dir_to_n);
        let r_soft = dist.max(1.25);
        let inv_r3 = 1.0 / (r_soft * r_soft * r_soft);
        let dipole_vec = dir_to_n * (3.0 * cos_theta) - ndir;
        acc.dipole += dipole_vec * (inv_r3 * 8.0);
    } else {
        acc.zoa += dir_to_n;
        acc.zoa_n = acc.zoa_n.saturating_add(1);
    }
}

fn combine_aquatic_forces(
    agent_idx: usize,
    s: AquaticSample,
    acc: &ZoneAccum,
    params: &FlockParams,
    ctx: &StepContext<'_>,
) -> (Vec3, Vec3, f32, f32) {
    let mut goal = Vec3::ZERO;
    if acc.zor_n > 0 {
        goal += acc.zor.normalize_or(Vec3::ZERO) * params.sep_weight;
    } else {
        if acc.zoo_n > 0 {
            goal += acc.zoo.normalize_or(Vec3::ZERO) * params.align_weight;
        }
        if acc.zoa_n > 0 {
            goal += acc.zoa.normalize_or(Vec3::ZERO) * params.cohesion_weight;
        }
    }
    if params.dipolar_weight > 0.0 && acc.zoo_n > 0 {
        goal += acc.dipole.normalize_or(Vec3::ZERO) * params.dipolar_weight;
    }

    let mut force = aquatic_boundary_force(s.pos, params, ctx);

    if ctx.preset == FlockPreset::FishParallelStream {
        let rel_x = s.pos.x - ctx.centroid.x;
        let current_z = (rel_x * 0.075 - ctx.time_s * 0.75).cos() * 1.15;
        let current_y = (rel_x * 0.060 - ctx.time_s * 0.45).sin() * 0.25;
        let flow = Vec3::new(3.8, current_y, current_z).normalize_or(Vec3::X);
        goal += flow * 8.2;
    }

    let mut agitation = (s.agitation * (1.0 - ctx.dt_s * 1.2)).max(acc.max_nbr_agit * 0.85);
    if let Some(pred_pos) = ctx.predator_pos {
        let (evade, local_agit) =
            pelagic_fountain_evasion(s.pos, pred_pos, ctx.predator_vel, params);
        force += evade;
        goal += evade * 0.55;
        if ctx.preset == FlockPreset::FishFountainVacuole {
            goal += Vec3::X * 18.0;
        }
        agitation = agitation.max(local_agit);
    } else if ctx.preset == FlockPreset::FishFountainVacuole {
        goal += Vec3::X * 6.0;
    }

    let mut next_battery_pct = s.battery_pct;
    if let Some(c2) = ctx.c2 {
        let contrib = evaluate_c2_agent(c2, s.pos, s.vel, s.cohort_id, s.battery_pct, ctx.dt_s);
        force += contrib.force;
        goal += contrib.force * 0.45;
        agitation = agitation.max(contrib.agitation);
        next_battery_pct = contrib.next_battery_pct;
    }

    let combined =
        goal + force + deterministic_noise_vec(agent_idx, ctx.step_index) * params.noise_strength;
    let desired = if combined.length_squared() > 1e-4 {
        combined.normalize()
    } else {
        s.dir
    };
    (
        desired,
        clamp_vec_len(force, params.max_accel_mps2),
        agitation.clamp(0.0, 1.0),
        next_battery_pct,
    )
}

fn aquatic_boundary_force(pos: Vec3, params: &FlockParams, ctx: &StepContext<'_>) -> Vec3 {
    if params.torus_radius_m > 0.0 {
        return torus_containment_force(
            pos,
            params.boundary_center,
            params.torus_radius_m,
            params.torus_band_m,
            params.torus_swirl_weight,
            params.boundary_weight,
        );
    }
    let center = if matches!(
        ctx.preset,
        FlockPreset::FishParallelStream | FlockPreset::FishFountainVacuole
    ) {
        // Co-moving pelagic corridor keeps migrating schools smoothly shaped with zero +X wall pile-up.
        Vec3::new(
            ctx.centroid.x,
            params.boundary_center.y,
            params.boundary_center.z,
        )
    } else {
        params.boundary_center
    };
    elliptic_boundary_force(
        pos,
        center,
        params.boundary_half_extents,
        params.boundary_weight,
    )
}

fn pelagic_fountain_evasion(
    pos: Vec3,
    pred_pos: Vec3,
    pred_vel: Vec3,
    params: &FlockParams,
) -> (Vec3, f32) {
    let offset = pos - pred_pos;
    let dist = offset.length();
    let detect = params.predator_detect_radius_m;
    if dist >= detect || dist < 1e-4 {
        return (Vec3::ZERO, 0.0);
    }
    let p_fwd = pred_vel.normalize_or(-Vec3::X);
    let stream_fwd = -p_fwd;
    let along = offset.dot(p_fwd);
    // Bias parting strongly into the horizontal XZ plane so overhead fountain arms look crisp.
    let mut lateral_vec = offset - p_fwd * along;
    lateral_vec.y *= 0.25;
    let lat_dist = lateral_vec.length();
    let lat_dir = if lat_dist > 1e-3 {
        lateral_vec / lat_dist
    } else {
        Vec3::Z
    };
    let closeness = 1.0 - dist / detect;

    // Classic Fountain Effect: fish ahead/beside predator deflect ~35-45 deg sideways around a
    // teardrop vacuole while continuing forward; behind the predator arms curve back inward.
    let mut evade = Vec3::ZERO;
    if along > -8.0 {
        let push = (1.0 - (dist / detect).clamp(0.0, 1.0)).powf(1.4);
        let bypass_dir = (lat_dir * 0.56 + stream_fwd * 0.83).normalize_or(stream_fwd);
        evade += bypass_dir * (params.predator_avoid_weight * (0.35 + push * 1.15));
    } else {
        let rejoin_strength = ((dist - 5.5) / detect).clamp(0.0, 1.0);
        let rejoin_dir = (-lat_dir * 0.32 + stream_fwd * 0.94).normalize_or(stream_fwd);
        evade += rejoin_dir * (params.predator_avoid_weight * 0.42 * rejoin_strength);
    }
    (evade, (closeness * 1.15).clamp(0.0, 1.0))
}

fn integrate_aquatic(
    s: AquaticSample,
    desired_dir: Vec3,
    force: Vec3,
    agitation_next: f32,
    next_battery_pct: f32,
    params: &FlockParams,
    ctx: &StepContext<'_>,
) -> AgentNext {
    let dt = ctx.dt_s;
    let next_dir = rotate_toward_bounded(s.dir, desired_dir, params.max_turn_rate_rad_s * dt);

    // Calovi et al. (2014/2018) exponential burst-and-coast speed modulation.
    let (next_burst, burst_mod) = if params.burst_coast_enabled && params.burst_period_s > 0.05 {
        let t = (s.burst_timer + dt / params.burst_period_s) % 1.0;
        let boost = if t < 0.14 {
            1.08 + (t / 0.14) * 0.28
        } else {
            1.36 * (-(t - 0.14) / 1.85).exp()
        };
        (t, boost)
    } else {
        (0.0, 1.0)
    };

    let target_speed = (params.speed_cruise * burst_mod + agitation_next * 2.2)
        .clamp(params.speed_min, params.speed_max);
    let relax = (dt / params.speed_relax_s.max(0.05)).clamp(0.0, 1.0);
    let next_speed =
        (s.speed + (target_speed - s.speed) * relax).clamp(params.speed_min, params.speed_max);
    let next_vel = next_dir * next_speed;
    let accel = if dt > 1e-5 {
        (next_vel - s.vel) / dt
    } else {
        force
    };
    let (bank_rad, up) = compute_banking_up(
        next_dir,
        accel,
        s.bank,
        params.bank_gain,
        params.bank_response,
        dt,
    );
    let mut next_pos = s.pos + next_vel * dt;
    if ctx.preset == FlockPreset::FishFountainVacuole
        && let Some(pred_pos) = ctx.predator_pos
    {
        let diff = next_pos - pred_pos;
        let min_r = 5.8_f32;
        let d2 = diff.length_squared();
        if d2 < min_r * min_r && d2 > 1e-6 {
            next_pos = pred_pos + diff * (min_r / d2.sqrt());
        }
    }
    let tail_rate = 10.0 + next_speed * 2.8 + agitation_next * 6.0;
    let next_phase = (s.phase + tail_rate * dt) % std::f32::consts::TAU;

    AgentNext {
        pos: next_pos,
        vel: next_vel,
        up,
        bank_rad,
        spin: Vec3::ZERO,
        phase: next_phase,
        agitation: agitation_next,
        burst_timer: next_burst,
        cohort_id: s.cohort_id,
        battery_pct: next_battery_pct,
    }
}
