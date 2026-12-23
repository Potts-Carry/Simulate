//! Per-agent dynamics dispatcher for all seven collective-motion models.

mod aquatic;
mod avian;
mod math;

use glam::Vec3;

use crate::c2::C2Engine;
use crate::grid::SpatialGrid;
use crate::predator::PredatorState;
use crate::preset::{FlockParams, FlockPreset, InteractionMode};
use crate::soa::AgentBuffers;

/// Read-only frame context shared across all worker threads during a step.
#[derive(Debug, Clone, Copy)]
pub struct StepContext<'a> {
    /// Active preset identifier (for subtle preset-specific dynamics).
    pub preset: FlockPreset,
    /// Step delta time in seconds.
    pub dt_s: f32,
    /// Accumulated simulation time in seconds.
    pub time_s: f32,
    /// Current deterministic step counter.
    pub step_index: u64,
    /// Current flock centroid in local coordinates (m).
    pub centroid: Vec3,
    /// Active predator position and velocity, if present.
    pub predator_pos: Option<Vec3>,
    /// Active predator velocity vector, if present.
    pub predator_vel: Vec3,
    /// Optional active collective C2 engine (cohorts, spatial fields, actors, impulses).
    pub c2: Option<&'a C2Engine>,
}

/// Newly computed state for a single agent written to double-buffered SoA slices.
#[derive(Debug, Clone, Copy)]
pub struct AgentNext {
    /// Next position (m).
    pub pos: Vec3,
    /// Next velocity (m/s).
    pub vel: Vec3,
    /// Next unit up vector (including roll bank).
    pub up: Vec3,
    /// Next bank angle (rad).
    pub bank_rad: f32,
    /// Next ISM generalized spin vector.
    pub spin: Vec3,
    /// Next wingbeat or caudal phase (rad).
    pub phase: f32,
    /// Next predator agitation level in `[0, 1]`.
    pub agitation: f32,
    /// Next burst-and-coast timer in `[0, 1)`.
    pub burst_timer: f32,
    /// Next cohort identifier.
    pub cohort_id: u8,
    /// Next battery percentage `[0, 100]`.
    pub battery_pct: f32,
}

/// Computes the next state for `agent_idx` purely from immutable `cur` buffers and `grid`.
#[must_use]
pub fn evaluate_agent(
    agent_idx: usize,
    cur: &AgentBuffers,
    grid: &SpatialGrid,
    params: &FlockParams,
    ctx: &StepContext<'_>,
) -> AgentNext {
    match params.interaction {
        InteractionMode::Topological { .. } => avian::step_avian(agent_idx, cur, grid, params, ctx),
        InteractionMode::MetricCouzin => aquatic::step_aquatic(agent_idx, cur, grid, params, ctx),
        InteractionMode::MetricBoids => aquatic::step_boids(agent_idx, cur, grid, params, ctx),
    }
}

/// Extracts centroid and mean unit heading from `buffers` in a single O(N) pass.
#[must_use]
pub fn compute_centroid_and_heading(buffers: &AgentBuffers) -> (Vec3, Vec3) {
    let n = buffers.len();
    if n == 0 {
        return (Vec3::ZERO, Vec3::X);
    }
    let mut cx = 0.0_f64;
    let mut cy = 0.0_f64;
    let mut cz = 0.0_f64;
    let mut hx = 0.0_f64;
    let mut hy = 0.0_f64;
    let mut hz = 0.0_f64;

    for ((&px, &py), &pz) in buffers
        .pos_x
        .iter()
        .zip(buffers.pos_y.iter())
        .zip(buffers.pos_z.iter())
    {
        cx += f64::from(px);
        cy += f64::from(py);
        cz += f64::from(pz);
    }
    for ((&vx, &vy), &vz) in buffers
        .vel_x
        .iter()
        .zip(buffers.vel_y.iter())
        .zip(buffers.vel_z.iter())
    {
        let v = Vec3::new(vx, vy, vz);
        let dir = v.normalize_or(Vec3::ZERO);
        hx += f64::from(dir.x);
        hy += f64::from(dir.y);
        hz += f64::from(dir.z);
    }

    let inv = 1.0 / (n as f64);
    let centroid = Vec3::new((cx * inv) as f32, (cy * inv) as f32, (cz * inv) as f32);
    let mean_dir = Vec3::new((hx * inv) as f32, (hy * inv) as f32, (hz * inv) as f32);
    (centroid, mean_dir.normalize_or(Vec3::X))
}

/// Builds a [`StepContext`] from the current world state, optional predator, and optional C2 engine.
#[must_use]
pub fn build_step_context<'a>(
    preset: FlockPreset,
    dt_s: f32,
    time_s: f32,
    step_index: u64,
    centroid: Vec3,
    predator: Option<&PredatorState>,
    c2: Option<&'a C2Engine>,
) -> StepContext<'a> {
    let (predator_pos, predator_vel) = match predator {
        Some(p) => (Some(p.pos), p.vel),
        None => (None, Vec3::ZERO),
    };
    StepContext {
        preset,
        dt_s,
        time_s,
        step_index,
        centroid,
        predator_pos,
        predator_vel,
        c2,
    }
}
