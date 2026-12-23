//! `FlockWorld`: deterministic parallel SoA simulation world and geodetic placement helper.

mod error;
mod init;
mod step;

use glam::{DVec3, Vec3};
use sim_geo::{Geodetic, LocalFrame, geodetic_to_ecef};

use crate::c2::drills::build_drill;
use crate::c2::observe::observe_world;
use crate::c2::{
    C2Engine, C2Event, DrillKind, FactionObservationSnapshot, Perspective, SwarmControlCommand,
};
use crate::dynamics::{build_step_context, compute_centroid_and_heading};
use crate::grid::SpatialGrid;
use crate::metrics::{FlockMetrics, compute_metrics};
use crate::predator::PredatorState;
use crate::preset::{FlockParams, FlockPreset, InteractionMode, PredatorMode};
use crate::soa::AgentBuffers;
use error::check_agent_count;
pub use error::{FlockError, MAX_AGENT_COUNT};
use init::initialize_preset_buffers;
use step::step_buffers;

#[cfg(not(target_arch = "wasm32"))]
const MAX_WORKERS: usize = 8;

/// Complete serializable snapshot of a [`FlockWorld`] for deterministic restore.
#[derive(Debug, Clone)]
pub struct FlockWorldSnapshot {
    /// Preset configuration.
    pub preset: FlockPreset,
    /// Active physical parameters.
    pub params: FlockParams,
    /// Current SoA agent state buffers.
    pub buffers: AgentBuffers,
    /// Optional active predator state.
    pub predator: Option<PredatorState>,
    /// Optional active collective C2 engine state.
    pub c2: Option<C2Engine>,
    /// Accumulated simulation time (s).
    pub time_s: f32,
    /// Deterministic step count.
    pub step_index: u64,
    /// Deterministic seed used to construct the world.
    pub seed: u64,
}

/// Geodetic anchor placing a local flock frame onto the WGS84 Earth ellipsoid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeodeticPlacement {
    /// Anchor position in WGS84 geodetic coordinates.
    pub anchor: Geodetic,
    /// Anchor position in ECEF metres.
    pub anchor_ecef: DVec3,
    /// Local ENU-to-ECEF frame basis.
    pub frame_east: DVec3,
    /// Local north basis vector in ECEF.
    pub frame_north: DVec3,
    /// Local up (ellipsoid normal) basis vector in ECEF.
    pub frame_up: DVec3,
}

impl GeodeticPlacement {
    /// Builds a placement at `anchor` using [`sim_geo::LocalFrame`].
    #[must_use]
    pub fn at(anchor: Geodetic) -> Self {
        let frame = LocalFrame::at(&anchor);
        Self {
            anchor,
            anchor_ecef: geodetic_to_ecef(&anchor),
            frame_east: frame.east(),
            frame_north: frame.north(),
            frame_up: frame.up(),
        }
    }

    /// Converts a local flock coordinate `(x=east, y=up, z=south)` into ECEF metres.
    #[must_use]
    pub fn local_to_ecef(&self, local: Vec3) -> DVec3 {
        let enu = DVec3::new(f64::from(local.x), f64::from(-local.z), f64::from(local.y));
        self.anchor_ecef
            + self.frame_east * enu.x
            + self.frame_north * enu.y
            + self.frame_up * enu.z
    }

    /// Converts an ECEF position into local flock coordinates `(x=east, y=up, z=south)`.
    #[must_use]
    pub fn ecef_to_local(&self, ecef: DVec3) -> Vec3 {
        let delta = ecef - self.anchor_ecef;
        let east = delta.dot(self.frame_east);
        let north = delta.dot(self.frame_north);
        let up = delta.dot(self.frame_up);
        Vec3::new(east as f32, up as f32, (-north) as f32)
    }
}

/// Deterministic bird flocking and fish schooling world.
#[derive(Debug, Clone)]
pub struct FlockWorld {
    preset: FlockPreset,
    params: FlockParams,
    buffers: AgentBuffers,
    scratch: AgentBuffers,
    grid: SpatialGrid,
    predator: Option<PredatorState>,
    c2: Option<C2Engine>,
    time_s: f32,
    step_index: u64,
    seed: u64,
    centroid: Vec3,
    mean_heading: Vec3,
    worker_cap: usize,
}

impl FlockWorld {
    /// Creates a new world for `preset` with `count` agents and runs its default warmup.
    ///
    /// # Errors
    /// Returns [`FlockError::EmptyFlock`] if `count == 0`, and [`FlockError::TooManyAgents`] above
    /// [`MAX_AGENT_COUNT`].
    pub fn new(preset: FlockPreset, count: usize, seed: u64) -> Result<Self, FlockError> {
        let params = preset.default_params();
        let mut world = Self::with_params(preset, params, count, seed)?;
        let warmup_steps = world.params.warmup_steps;
        let warmup_dt = world.params.warmup_dt_s;
        for _ in 0..warmup_steps {
            world.step(warmup_dt);
        }
        Ok(world)
    }

    /// Creates a new world without running warmup steps (useful for custom stepping or tests).
    ///
    /// # Errors
    /// Returns [`FlockError::EmptyFlock`] if `count == 0`, and [`FlockError::TooManyAgents`] above
    /// [`MAX_AGENT_COUNT`].
    pub fn with_params(
        preset: FlockPreset,
        params: FlockParams,
        count: usize,
        seed: u64,
    ) -> Result<Self, FlockError> {
        check_agent_count(count)?;
        let mut buffers = AgentBuffers::with_len(count);
        let scratch = AgentBuffers::with_len(count);
        initialize_preset_buffers(preset, &params, &mut buffers, seed);
        let (centroid, mean_heading) = compute_centroid_and_heading(&buffers);
        let predator =
            PredatorState::for_mode(params.predator_mode, params.predator_speed_mps, centroid);
        let grid = SpatialGrid::with_capacity(count, params.cell_size_m);
        let worker_cap = default_worker_cap();

        Ok(Self {
            preset,
            params,
            buffers,
            scratch,
            grid,
            predator,
            c2: None,
            time_s: 0.0,
            step_index: 0,
            seed,
            centroid,
            mean_heading,
            worker_cap,
        })
    }

    /// Creates a coupled collective-C2 drill world with cohorts, battery rotation,
    /// spatial fields, and hero actors pre-configured.
    ///
    /// # Errors
    /// Returns [`FlockError::EmptyFlock`] if `count == 0`, and [`FlockError::TooManyAgents`] above
    /// [`MAX_AGENT_COUNT`].
    pub fn from_drill(drill: DrillKind, count: usize, seed: u64) -> Result<Self, FlockError> {
        check_agent_count(count)?;
        let mut buffers = AgentBuffers::with_len(count);
        let scratch = AgentBuffers::with_len(count);
        let (preset, params, mut c2) = build_drill(drill, &mut buffers, seed);
        let (centroid, mean_heading) = compute_centroid_and_heading(&buffers);
        let grid = SpatialGrid::with_capacity(count, params.cell_size_m);
        c2.step_actors_and_tracks(0.0, &buffers, 0);
        Ok(Self {
            preset,
            params,
            buffers,
            scratch,
            grid,
            predator: None,
            c2: Some(c2),
            time_s: 0.0,
            step_index: 0,
            seed,
            centroid,
            mean_heading,
            worker_cap: default_worker_cap(),
        })
    }

    /// Attaches or replaces the collective C2 engine on this world.
    pub fn set_c2(&mut self, engine: Option<C2Engine>) {
        self.c2 = engine;
    }

    /// Read-only view of the attached collective C2 engine, if enabled.
    #[must_use]
    pub fn c2(&self) -> Option<&C2Engine> {
        self.c2.as_ref()
    }

    /// Mutable view of the attached collective C2 engine, if enabled.
    pub fn c2_mut(&mut self) -> Option<&mut C2Engine> {
        self.c2.as_mut()
    }

    /// Applies a wire-compatible [`SwarmControlCommand`] deterministically to this world.
    ///
    /// A refused command leaves the world as it was.
    ///
    /// # Errors
    /// Returns a [`FlockError`] saying what is wrong with the command.
    pub fn apply_command(&mut self, cmd: &SwarmControlCommand) -> Result<Vec<C2Event>, FlockError> {
        if let SwarmControlCommand::LoadDrill {
            drill,
            agent_count,
            seed,
        } = cmd
        {
            let kind =
                DrillKind::from_id(drill).ok_or_else(|| FlockError::UnknownDrill(drill.clone()))?;
            *self = Self::from_drill(kind, *agent_count, *seed)?;
            return Ok(Vec::new());
        }
        let mut engine = self.c2.clone().unwrap_or_default();
        let events = engine.apply_command(cmd, &mut self.buffers, &mut self.params, self.time_s)?;
        self.c2 = Some(engine);
        Ok(events)
    }

    /// Produces an honest perspective-filtered [`FactionObservationSnapshot`] for `perspective`.
    #[must_use]
    pub fn observe(&self, perspective: Perspective) -> FactionObservationSnapshot {
        observe_world(self, perspective)
    }

    /// Active preset.
    #[must_use]
    pub fn preset(&self) -> FlockPreset {
        self.preset
    }

    /// Active parameter set.
    #[must_use]
    pub fn params(&self) -> &FlockParams {
        &self.params
    }

    /// Read-only view of SoA agent state buffers.
    #[must_use]
    pub fn buffers(&self) -> &AgentBuffers {
        &self.buffers
    }

    /// Number of agents.
    #[must_use]
    pub fn len(&self) -> usize {
        self.buffers.len()
    }

    /// Returns `true` if there are no agents.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.buffers.is_empty()
    }

    /// Active predator state, if any.
    #[must_use]
    pub fn predator(&self) -> Option<&PredatorState> {
        self.predator.as_ref()
    }

    /// Current flock centroid in local coordinates (m).
    #[must_use]
    pub fn centroid(&self) -> Vec3 {
        self.centroid
    }

    /// Current mean normalized flock heading.
    #[must_use]
    pub fn mean_heading(&self) -> Vec3 {
        self.mean_heading
    }

    /// Accumulated simulation time (s).
    #[must_use]
    pub fn time_s(&self) -> f32 {
        self.time_s
    }

    /// Deterministic step index.
    #[must_use]
    pub fn step_index(&self) -> u64 {
        self.step_index
    }

    /// Toggles the predator on or off for interactive exploration.
    pub fn toggle_predator(&mut self) {
        if self.predator.is_some() {
            self.predator = None;
            return;
        }
        let mode = match self.params.predator_mode {
            PredatorMode::None => match self.preset.domain() {
                crate::preset::DomainKind::Avian => PredatorMode::FalconDive,
                crate::preset::DomainKind::Aquatic => PredatorMode::PelagicSlash,
            },
            other => other,
        };
        self.predator =
            PredatorState::for_mode(mode, self.params.predator_speed_mps, self.centroid);
    }

    /// Advances the entire flock deterministically by `dt_s` seconds.
    ///
    /// Agent, grid, and scratch buffers are reused between steps. An attached C2 engine allocates
    /// a little to rebuild its contact tracks.
    pub fn step(&mut self, dt_s: f32) {
        let dt = dt_s.clamp(1e-4, 0.05);
        let cell_size = self.choose_cell_size();
        self.grid.rebuild(
            &self.buffers.pos_x,
            &self.buffers.pos_y,
            &self.buffers.pos_z,
            cell_size,
        );

        let (centroid, heading) = compute_centroid_and_heading(&self.buffers);
        self.centroid = centroid;
        self.mean_heading = heading;

        if let Some(pred) = &mut self.predator {
            pred.step(dt, centroid, heading);
        }
        if let Some(c2) = &mut self.c2 {
            c2.step_actors_and_tracks(dt, &self.buffers, self.step_index);
        }

        let ctx = build_step_context(
            self.preset,
            dt,
            self.time_s,
            self.step_index,
            centroid,
            self.predator.as_ref(),
            self.c2.as_ref(),
        );

        step_buffers(
            &self.buffers,
            &self.grid,
            &self.params,
            &ctx,
            &mut self.scratch,
            self.worker_cap,
        );
        std::mem::swap(&mut self.buffers, &mut self.scratch);
        self.time_s += dt;
        self.step_index = self.step_index.wrapping_add(1);
        if let Some(c2) = &mut self.c2 {
            c2.apply_battery_rotation(&mut self.buffers, self.time_s);
        }
    }

    /// Computes live collective-motion order parameters and diagnostics.
    #[must_use]
    pub fn compute_metrics(&self) -> FlockMetrics {
        compute_metrics(self)
    }

    /// Access to the reusable spatial hash grid (used by metrics and tests).
    #[must_use]
    pub fn spatial_grid(&self) -> &SpatialGrid {
        &self.grid
    }

    /// Captures complete deterministic state for save/restore or replay.
    #[must_use]
    pub fn snapshot(&self) -> FlockWorldSnapshot {
        FlockWorldSnapshot {
            preset: self.preset,
            params: self.params.clone(),
            buffers: self.buffers.clone(),
            predator: self.predator.clone(),
            c2: self.c2.clone(),
            time_s: self.time_s,
            step_index: self.step_index,
            seed: self.seed,
        }
    }

    /// Restores state captured by [`Self::snapshot`].
    pub fn restore(&mut self, snapshot: &FlockWorldSnapshot) {
        self.preset = snapshot.preset;
        self.params = snapshot.params.clone();
        self.buffers.clone_from(&snapshot.buffers);
        let n = self.buffers.len();
        if self.scratch.len() != n {
            self.scratch = AgentBuffers::with_len(n);
        }
        self.predator.clone_from(&snapshot.predator);
        self.c2.clone_from(&snapshot.c2);
        self.time_s = snapshot.time_s;
        self.step_index = snapshot.step_index;
        self.seed = snapshot.seed;
        let (centroid, heading) = compute_centroid_and_heading(&self.buffers);
        self.centroid = centroid;
        self.mean_heading = heading;
    }

    fn choose_cell_size(&self) -> f32 {
        match self.params.interaction {
            InteractionMode::Topological { .. } => {
                // Keep expected agents/cell nearly constant across 1k..32k+ for O(N) scaling.
                let n = self.buffers.len().max(256) as f32;
                let density_scale = (4_000.0 / n).cbrt().clamp(0.45, 2.2);
                (self.params.cell_size_m * density_scale).max(0.85)
            }
            InteractionMode::MetricCouzin | InteractionMode::MetricBoids => {
                (self.params.cohesion_radius_m * 0.5).max(self.params.cell_size_m)
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn default_worker_cap() -> usize {
    std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(1)
        .clamp(1, MAX_WORKERS)
}

#[cfg(target_arch = "wasm32")]
fn default_worker_cap() -> usize {
    1
}
