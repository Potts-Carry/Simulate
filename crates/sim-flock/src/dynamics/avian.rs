//! Avian dynamics: Ballerini k=7 topology, StarDisplay aerodynamics, Cavagna ISM, and falcon split.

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
struct AvianSample {
    pos: Vec3,
    vel: Vec3,
    dir: Vec3,
    speed: f32,
    bank: f32,
    spin: Vec3,
    phase: f32,
    agitation: f32,
    cohort_id: u8,
    battery_pct: f32,
}

#[derive(Debug, Default)]
struct TopoAccum {
    sep: Vec3,
    align_dir: Vec3,
    coh_sum: Vec3,
    spin_torque: Vec3,
    max_nbr_agitation: f32,
    count: usize,
    align_count: usize,
}

/// Steps an avian agent using exact topological `k=7` neighbors, ISM spin dynamics,
/// roll-to-turn banking, aerodynamic lift/drag, and optional peregrine falcon evasion.
#[must_use]
pub fn step_avian(
    agent_idx: usize,
    cur: &AgentBuffers,
    grid: &SpatialGrid,
    params: &FlockParams,
    ctx: &StepContext<'_>,
) -> AgentNext {
    let s = load_avian_sample(agent_idx, cur, params.speed_cruise);
    let mut nbr_idx = [u32::MAX; 7];
    let mut nbr_d2 = [f32::INFINITY; 7];
    let found = grid.find_k_nearest(
        agent_idx,
        [s.pos.x, s.pos.y, s.pos.z],
        (&cur.pos_x, &cur.pos_y, &cur.pos_z),
        &mut nbr_idx,
        &mut nbr_d2,
    );
    let cohort_scoped = ctx.c2.is_some();
    let acc = accumulate_topo_neighbors(s, &nbr_idx, &nbr_d2, found, cur, params, cohort_scoped);
    let (steer, spin_next, agitation_next, next_battery_pct) =
        combine_avian_forces(agent_idx, s, &acc, params, ctx);
    integrate_avian(
        s,
        steer,
        spin_next,
        agitation_next,
        next_battery_pct,
        params,
        ctx,
    )
}

fn load_avian_sample(i: usize, cur: &AgentBuffers, cruise: f32) -> AvianSample {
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
    let speed = vel.length().max(0.1);
    let spin = Vec3::new(
        cur.spin_x.get(i).copied().unwrap_or(0.0),
        cur.spin_y.get(i).copied().unwrap_or(0.0),
        cur.spin_z.get(i).copied().unwrap_or(0.0),
    );
    AvianSample {
        pos,
        vel,
        dir: vel / speed,
        speed,
        bank: cur.bank_rad.get(i).copied().unwrap_or(0.0),
        spin,
        phase: cur.phase.get(i).copied().unwrap_or(0.0),
        agitation: cur.agitation.get(i).copied().unwrap_or(0.0),
        cohort_id: cur.cohort_id.get(i).copied().unwrap_or(0),
        battery_pct: cur.battery_pct.get(i).copied().unwrap_or(100.0),
    }
}

fn accumulate_topo_neighbors(
    s: AvianSample,
    nbr_idx: &[u32; 7],
    nbr_d2: &[f32; 7],
    found: usize,
    cur: &AgentBuffers,
    params: &FlockParams,
    cohort_scoped: bool,
) -> TopoAccum {
    let mut acc = TopoAccum::default();
    let sep_r = params.sep_radius_m;
    let sep_r2 = sep_r * sep_r;

    for (&raw_j, &d2) in nbr_idx.iter().zip(nbr_d2.iter()).take(found) {
        let j = raw_j as usize;
        let (Some(&nx), Some(&ny), Some(&nz)) =
            (cur.pos_x.get(j), cur.pos_y.get(j), cur.pos_z.get(j))
        else {
            continue;
        };
        let offset = Vec3::new(nx - s.pos.x, ny - s.pos.y, nz - s.pos.z);
        let dist = d2.max(1e-6).sqrt();
        let dir_to_n = offset / dist;

        if d2 < sep_r2 {
            let push = (sep_r - dist) / sep_r;
            acc.sep -= dir_to_n * (push * (1.0 + push * 2.0));
        }

        if cohort_scoped && cur.cohort_id.get(j).copied().unwrap_or(0) != s.cohort_id {
            continue;
        }

        let nvel = Vec3::new(
            cur.vel_x.get(j).copied().unwrap_or(0.0),
            cur.vel_y.get(j).copied().unwrap_or(0.0),
            cur.vel_z.get(j).copied().unwrap_or(0.0),
        );
        let ndir = nvel.normalize_or(s.dir);
        let in_fov = s.dir.dot(dir_to_n) >= params.fov_cos;
        if in_fov {
            acc.align_dir += ndir;
            acc.spin_torque += s.dir.cross(ndir);
            acc.align_count = acc.align_count.saturating_add(1);
        }
        acc.coh_sum += offset;
        let n_agit = cur.agitation.get(j).copied().unwrap_or(0.0);
        if n_agit > acc.max_nbr_agitation {
            acc.max_nbr_agitation = n_agit;
        }
        acc.count = acc.count.saturating_add(1);
    }
    acc
}

fn combine_avian_forces(
    agent_idx: usize,
    s: AvianSample,
    acc: &TopoAccum,
    params: &FlockParams,
    ctx: &StepContext<'_>,
) -> (Vec3, Vec3, f32, f32) {
    let mut force = acc.sep * params.sep_weight;
    let mut torque = Vec3::ZERO;

    if acc.align_count > 0 {
        let inv_a = 1.0 / (acc.align_count as f32);
        let avg_dir = (acc.align_dir * inv_a).normalize_or(s.dir);
        force += (avg_dir - s.dir) * params.align_weight;
        torque = acc.spin_torque * (params.ism_align_j * inv_a);
    }
    if acc.count > 0 {
        let inv_c = 1.0 / (acc.count as f32);
        force += (acc.coh_sum * inv_c).clamp_length_max(6.0) * (params.cohesion_weight * 0.45);
    }

    force += elliptic_boundary_force(
        s.pos,
        params.boundary_center,
        params.boundary_half_extents,
        params.boundary_weight,
    );
    if params.torus_radius_m > 0.0 {
        // Birds mill around the flock itself, wherever its cohorts have taken it.
        force += torus_containment_force(
            s.pos,
            ctx.centroid,
            params.torus_radius_m,
            params.torus_band_m,
            params.torus_swirl_weight,
            params.boundary_weight,
        );
    }
    if ctx.c2.is_none() && ctx.preset == FlockPreset::StarlingMurmurationRibbon {
        let ribbon_swirl = Vec3::new(
            (ctx.time_s * 0.45).cos() * 1.8 + 0.9,
            (ctx.time_s * 0.60 + s.pos.x * 0.055).sin() * 2.4,
            (ctx.time_s * 0.38 + s.pos.x * 0.042).cos() * 2.0,
        );
        force += ribbon_swirl;
    }

    if params.wave_pulse_enabled {
        torque += wave_pulse_torque(s.pos.x - ctx.centroid.x, ctx.time_s);
    }

    let mut agitation = (s.agitation * (1.0 - ctx.dt_s * 1.15)).max(acc.max_nbr_agitation * 0.94);
    if let Some(pred_pos) = ctx.predator_pos {
        let (evade, local_agit) = falcon_evasion(s.pos, s.dir, pred_pos, ctx.predator_vel, params);
        force += evade;
        agitation = agitation.max(local_agit);
    }

    let mut next_battery_pct = s.battery_pct;
    if let Some(c2) = ctx.c2 {
        let contrib = evaluate_c2_agent(c2, s.pos, s.vel, s.cohort_id, s.battery_pct, ctx.dt_s);
        force += contrib.force;
        torque += contrib.torque;
        agitation = agitation.max(contrib.agitation);
        next_battery_pct = contrib.next_battery_pct;
    }

    let (turning, spin_next) = inertial_spin(&s, torque, params, ctx.dt_s);
    force += turning;
    force += deterministic_noise_vec(agent_idx, ctx.step_index) * params.noise_strength;
    (
        clamp_vec_len(force, params.max_accel_mps2),
        spin_next,
        agitation.clamp(0.0, 1.0),
        next_battery_pct,
    )
}

/// Turning force and next spin of an agent whose heading has inertia.
fn inertial_spin(s: &AvianSample, torque: Vec3, params: &FlockParams, dt_s: f32) -> (Vec3, Vec3) {
    if params.ism_inertia <= 1e-4 {
        return (Vec3::ZERO, Vec3::ZERO);
    }
    let damp = (params.ism_damping / params.ism_inertia) * dt_s;
    let updated = s.spin + torque * dt_s - s.spin * damp.min(0.85);
    let turning = updated.cross(s.vel) / (params.ism_inertia.max(0.05) * s.speed.max(1.0));
    (turning, clamp_vec_len(updated, 14.0))
}

fn wave_pulse_torque(rel_x: f32, time_s: f32) -> Vec3 {
    let pulse_period = 4.5_f32;
    let cycle = (time_s / pulse_period).floor() as i32;
    let sign = if cycle % 2 == 0 { 1.0_f32 } else { -1.0_f32 };
    let pulse_phase = time_s % pulse_period;
    if pulse_phase > 0.35 && pulse_phase < 1.15 && rel_x * sign > 10.0 {
        let ramp = ((rel_x * sign - 10.0) / 10.0).clamp(0.0, 1.0);
        Vec3::new(0.0, 16.5 * ramp * sign, 6.5 * ramp)
    } else {
        Vec3::ZERO
    }
}

fn falcon_evasion(
    pos: Vec3,
    dir: Vec3,
    pred_pos: Vec3,
    pred_vel: Vec3,
    params: &FlockParams,
) -> (Vec3, f32) {
    let p_fwd = pred_vel.normalize_or(Vec3::X);
    let predicted = pred_pos + p_fwd * 3.0;
    let offset_now = pos - pred_pos;
    let offset_pred = pos - predicted;
    let dist_now = offset_now.length();
    let dist_pred = offset_pred.length();
    let dist = dist_now.min(dist_pred);
    let detect = params.predator_detect_radius_m;
    if dist >= detect || dist_now < 1e-4 {
        return (Vec3::ZERO, 0.0);
    }
    let closeness = 1.0 - dist / detect;
    let offset = if dist_now < dist_pred {
        offset_now
    } else {
        offset_pred
    };
    let radial = offset_now / dist_now;
    let perp =
        (offset - p_fwd * offset.dot(p_fwd)).normalize_or(dir.cross(Vec3::Y).normalize_or(Vec3::Z));
    // Strong lateral crescent parting + hard inner radial clearance carves an unmistakable corridor.
    let escape = (perp * 0.78 + radial * 0.62).normalize_or(radial);
    let boost = if dist_now < 9.5 {
        4.2
    } else {
        1.0 + closeness * closeness * 2.6
    };
    let mag = params.predator_avoid_weight * boost;
    (escape * mag, (closeness * 1.45).clamp(0.0, 1.0))
}

fn integrate_avian(
    s: AvianSample,
    steer: Vec3,
    spin_next: Vec3,
    agitation_next: f32,
    next_battery_pct: f32,
    params: &FlockParams,
    ctx: &StepContext<'_>,
) -> AgentNext {
    let dt = ctx.dt_s;
    let target_vel = s.vel + steer * dt;
    let raw_dir = target_vel.normalize_or(s.dir);
    let next_dir = rotate_toward_bounded(s.dir, raw_dir, params.max_turn_rate_rad_s * dt);

    // Induced drag slightly slows tight banking turns; agitation adds escape burst speed.
    let target_speed = (params.speed_cruise + agitation_next * 4.2
        - s.bank.abs() * params.drag_coeff * params.speed_cruise * 0.35)
        .clamp(params.speed_min, params.speed_max);
    let relax = (dt / params.speed_relax_s.max(0.05)).clamp(0.0, 1.0);
    let next_speed =
        (s.speed + (target_speed - s.speed) * relax).clamp(params.speed_min, params.speed_max);

    let next_vel = next_dir * next_speed;
    let accel = if dt > 1e-5 {
        (next_vel - s.vel) / dt
    } else {
        Vec3::ZERO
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
    // Soft hard-core exclusion prevents high-speed falcon stoop from clipping through birds.
    if ctx.preset == FlockPreset::FalconPredatorSplit
        && let Some(pred_pos) = ctx.predator_pos
    {
        let diff = next_pos - pred_pos;
        let min_r = 7.4_f32;
        let d2 = diff.length_squared();
        if d2 < min_r * min_r && d2 > 1e-6 {
            next_pos = pred_pos + diff * (min_r / d2.sqrt());
        }
    }
    let phase_rate = 18.0 + agitation_next * 8.0;
    let next_phase = (s.phase + phase_rate * dt) % std::f32::consts::TAU;

    AgentNext {
        pos: next_pos,
        vel: next_vel,
        up,
        bank_rad,
        spin: spin_next,
        phase: next_phase,
        agitation: agitation_next,
        burst_timer: 0.0,
        cohort_id: s.cohort_id,
        battery_pct: next_battery_pct,
    }
}
