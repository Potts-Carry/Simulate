use glam::{DQuat, DVec3};
use jsbsim::{Fdm, LoadOptions, NodeId, Resolver, Snapshot, TrimMode};
use sim_geo::Geodetic;

use crate::instrument_panel::MAX_ENGINES;
use crate::{
    AirframeArticulation, Block, BlockError, ControlInputs, EngineStartMode, EngineStatus,
    KinematicInput, SystemControls, TICKS_PER_SECOND, TickSpan, VehicleState,
};

mod articulation;
mod crash;
mod ground;
mod mass;
mod nodes;
mod start;
mod system;
mod weather;
mod wired;

use nodes::Nodes;
pub use start::StartConditions;
use wired::{WiredValues, Wiring};

#[cfg(test)]
mod tests;

const BLOCK: &str = "jsbsim_fdm";
const METRES_PER_FOOT: f64 = 0.3048;
const DEFAULT_RATE_HZ: u64 = 120;
// A rate that does not divide the master clock would drift, so it is a build
// error rather than a runtime fallback.
const _: () = assert!(TICKS_PER_SECOND.is_multiple_of(DEFAULT_RATE_HZ));

/// Default integration period, 120 Hz, JSBSim's own default rate.
pub const JSBSIM_DEFAULT_PERIOD: TickSpan =
    TickSpan::from_ticks(TICKS_PER_SECOND / DEFAULT_RATE_HZ);

/// What a [`JsbsimFdmBlock`] loads and how it starts.
pub struct JsbsimFdmConfig<'a> {
    /// Supplies the aircraft's XML documents.
    pub resolver: &'a dyn Resolver,
    /// Directory of aircraft inside the resolver.
    pub aircraft_path: &'a str,
    /// The aircraft's model name.
    pub model: &'a str,
    /// Integration period; [`JSBSIM_DEFAULT_PERIOD`] unless a test needs
    /// another.
    pub period: TickSpan,
    /// Starting position, on WGS84.
    pub initial: Geodetic,
    /// Starting heading from true north, radians.
    pub heading_rad: f64,
    /// Starting true airspeed, m/s.
    pub speed_m_s: f64,
    /// Starting angle of attack, radians, which is also the pitch attitude.
    pub alpha_rad: f64,
    /// Whether the engine starts running or shut down.
    pub engine_start: EngineStartMode,
}

/// Complete state of a [`JsbsimFdmBlock`].
#[derive(Debug, Clone, PartialEq)]
pub struct JsbsimFdmSnapshot {
    fdm: Snapshot,
    output: VehicleState,
    engines: [EngineStatus; MAX_ENGINES],
    engine_count: usize,
    articulation: AirframeArticulation,
    system: SystemControls,
    ground_version: Option<u64>,
    crashed: bool,
    cg_structural_in: DVec3,
    pub(super) weather_power_scale: f64,
    pub(super) weather_override_active: bool,
    wired: WiredValues,
}

impl JsbsimFdmSnapshot {
    /// The snapshot a block has before its first capture.
    fn before_capture(system: SystemControls, engine_count: usize) -> Self {
        Self {
            fdm: Snapshot::new(),
            output: VehicleState {
                position_ecef: DVec3::ZERO,
                velocity_ecef: DVec3::ZERO,
                attitude: DQuat::IDENTITY,
                angular_rate_body: DVec3::ZERO,
            },
            engines: [EngineStatus::default(); MAX_ENGINES],
            engine_count,
            articulation: AirframeArticulation::default(),
            system,
            ground_version: None,
            crashed: false,
            cg_structural_in: DVec3::ZERO,
            weather_power_scale: 1.0,
            weather_override_active: false,
            wired: WiredValues::default(),
        }
    }
}

/// A JSBSim aircraft as a flight dynamics [`Block`], with the same input and
/// output as [`crate::KinematicModel`] so either can fly a vehicle.
///
/// [`ControlInputs`] follow pilot sense: stick back is nose up and right pedal
/// is nose right. JSBSim's elevator and rudder commands run the other way, so
/// the block negates them.
///
/// The operator's [`SystemControls`] are latched rather than step inputs,
/// because they change far less often than the flight controls; the flight
/// controls stay the same [`KinematicInput`] for either dynamics source.
///
/// `Fdm::snapshot_into` needs exclusive access but [`Block::snapshot`] does
/// not have it, so each step keeps a snapshot of its result. That costs
/// microseconds, and it also lets a failed step put the executive back.
#[derive(Debug)]
pub struct JsbsimFdmBlock {
    fdm: Fdm,
    nodes: Nodes,
    period: TickSpan,
    latest: JsbsimFdmSnapshot,
    last_ground_sync_m: Option<f64>,
    wiring: Wiring,
}

fn fdm_error(source: jsbsim::Error) -> BlockError {
    BlockError::Fdm {
        block: BLOCK,
        source,
    }
}

/// Body-to-ECEF rotation from JSBSim's ECEF-to-body quaternion.
///
/// JSBSim stores `[w, x, y, z]` and its transformation matrix is the transpose
/// of the textbook rotation matrix of those components, so the same components
/// read as a Hamilton quaternion already rotate body components into ECEF.
fn body_to_ecef(ecef_to_body: [f64; 4]) -> DQuat {
    let [w, x, y, z] = ecef_to_body;
    DQuat::from_xyzw(x, y, z, w).normalize()
}

impl JsbsimFdmBlock {
    /// Loads the aircraft strictly, so content the port would ignore fails,
    /// and applies the initial conditions with the engine as
    /// [`JsbsimFdmConfig::engine_start`] says. Fails on a zero period, a failed
    /// load, or an aircraft without the standard flight controls.
    ///
    /// The ground starts at the ellipsoid. An aircraft that starts on or near
    /// real terrain belongs in [`Self::new_on_terrain`]: moving the ground
    /// afterwards cannot undo the gear forces the initial conditions saw.
    pub fn new(config: &JsbsimFdmConfig<'_>) -> Result<Self, BlockError> {
        Self::build(config, None, &StartConditions::default())
    }

    /// [`Self::new`] with the ground at `terrain_elevation_m` above the WGS84
    /// ellipsoid before the initial conditions run, so a parked aircraft
    /// starts at rest on its gear rather than buried or in free fall.
    pub fn new_on_terrain(
        config: &JsbsimFdmConfig<'_>,
        terrain_elevation_m: f64,
    ) -> Result<Self, BlockError> {
        Self::new_on_terrain_with_start(config, terrain_elevation_m, &StartConditions::default())
    }

    fn build(
        config: &JsbsimFdmConfig<'_>,
        terrain_elevation_m: Option<f64>,
        start: &StartConditions,
    ) -> Result<Self, BlockError> {
        if config.period == TickSpan::ZERO {
            return Err(BlockError::InputOutOfRange {
                block: BLOCK,
                input: "period",
                detail: "a zero period never advances".to_owned(),
            });
        }
        start.validate()?;
        let mut fdm = Fdm::with_options(LoadOptions::new().with_strict(true)).map_err(fdm_error)?;
        fdm.set_dt(config.period.as_seconds());
        fdm.load_model(config.resolver, config.aircraft_path, config.model)
            .map_err(fdm_error)?;
        let ic = [
            ("ic/lat-geod-deg", config.initial.lat_rad.to_degrees()),
            ("ic/long-gc-deg", config.initial.lon_rad.to_degrees()),
            ("ic/h-sl-ft", config.initial.height_m / METRES_PER_FOOT),
            ("ic/psi-true-deg", config.heading_rad.to_degrees()),
            ("ic/vt-fps", config.speed_m_s / METRES_PER_FOOT),
            ("ic/alpha-deg", config.alpha_rad.to_degrees()),
        ];
        for (path, value) in ic {
            fdm.set_property(path, value).map_err(fdm_error)?;
        }
        if config.speed_m_s.abs() < f64::EPSILON {
            // At rest there is no flight path for the angle of attack to be measured
            // from, so the attitude is set directly.
            fdm.set_property("ic/theta-deg", config.alpha_rad.to_degrees())
                .map_err(fdm_error)?;
        }
        if let Some(height_m) = terrain_elevation_m {
            // Sea-level altitude was set last, so the aircraft keeps its
            // height rather than its height above the moved ground.
            fdm.set_property("ic/terrain-elevation-ft", height_m / METRES_PER_FOOT)
                .map_err(fdm_error)?;
        }
        let mut nodes = Nodes::resolve(&fdm)?;
        let system = start.apply_to_system(match config.engine_start {
            EngineStartMode::ColdAndDark => SystemControls::cold_and_dark(),
            EngineStartMode::Running => SystemControls::running_defaults(),
        });
        nodes.system.write_and_sync_gear(&mut fdm, system)?;
        start.apply_to_fdm(&mut fdm)?;
        if config.engine_start == EngineStartMode::Running {
            nodes.system.set_running(&mut fdm)?;
        }
        fdm.run_ic().map_err(fdm_error)?;
        nodes.system.sync_gear_pos(&mut fdm, system)?;
        nodes.weather.capture_baselines(&mut fdm)?;
        let engine_count = nodes.system.engine_count();
        let mut block = Self {
            fdm,
            nodes,
            period: config.period,
            latest: JsbsimFdmSnapshot::before_capture(system, engine_count),
            last_ground_sync_m: terrain_elevation_m,
            wiring: Wiring::default(),
        };
        block.capture(0.0)?;
        Ok(block)
    }

    /// The operator controls in force.
    pub fn system_controls(&self) -> SystemControls {
        self.latest.system
    }

    /// Latches `controls`, limited to their ranges, from the next step on.
    pub fn set_system_controls(&mut self, controls: SystemControls) {
        self.latest.system = controls.clamped();
    }

    /// Sets the steady wind the airframe flies in from the next step on,
    /// north-east-down m/s, the direction the air moves toward. The flight
    /// model's aerodynamics then see the air-relative velocity.
    ///
    /// # Errors
    ///
    /// [`BlockError`] when JSBSim refuses the property write.
    pub fn set_wind_ned_m_s(&mut self, wind_ned_m_s: DVec3) -> Result<(), BlockError> {
        for (node, value) in self
            .nodes
            .wind_ned_fps
            .into_iter()
            .zip(wind_ned_m_s.to_array())
        {
            self.fdm
                .write_node(node, value / METRES_PER_FOOT)
                .map_err(fdm_error)?;
        }
        Ok(())
    }

    /// The first engine as of the latest step.
    pub fn engine_status(&self) -> EngineStatus {
        self.latest.engines.first().copied().unwrap_or_default()
    }

    /// Status of `engine` as of the latest step, or `None` when the aircraft has fewer engines
    /// (up to [`MAX_ENGINES`]).
    #[must_use]
    pub fn engine_status_for(&self, engine: usize) -> Option<EngineStatus> {
        self.engine_statuses().get(engine).copied()
    }

    /// Status of every engine on the aircraft as of the latest step (up to [`MAX_ENGINES`]).
    #[must_use]
    pub fn engine_statuses(&self) -> &[EngineStatus] {
        self.latest
            .engines
            .get(..self.latest.engine_count)
            .unwrap_or(&[])
    }

    /// Full powerplant, propeller, control-surface, and landing-gear articulation as of the latest step.
    #[must_use]
    pub fn articulation(&self) -> AirframeArticulation {
        self.latest.articulation
    }

    /// Trims the aircraft for steady level flight at its initial conditions
    /// and returns the flight controls that hold it, to feed every later step.
    /// The aircraft must sum `fcs/pitch-trim-cmd-norm` into its elevator, which
    /// is where the pitch solution stays. On failure the aircraft is back in
    /// the state it had before the call, engines included: JSBSim's own fallback
    /// re-runs the initial conditions, which leaves a running piston engine
    /// stopped.
    pub fn trim_level_flight(&mut self) -> Result<ControlInputs, BlockError> {
        let before = self.latest.clone();
        self.nodes
            .system
            .write_and_sync_gear(&mut self.fdm, self.latest.system)?;
        let trimmed = self.fdm.do_trim(TrimMode::Full).map(|_| ());
        if let Err(error) = trimmed {
            self.try_restore(&before)?;
            // The gear still goes where the controls put it, as on success.
            self.nodes
                .system
                .write_and_sync_gear(&mut self.fdm, self.latest.system)?;
            self.capture(0.0)?;
            return Err(fdm_error(error));
        }
        self.nodes
            .system
            .sync_gear_pos(&mut self.fdm, self.latest.system)?;
        self.capture(0.0)?;
        Ok(ControlInputs {
            roll: self.fdm.read_node(self.nodes.aileron).map_err(fdm_error)?,
            pitch: -self.fdm.read_node(self.nodes.elevator).map_err(fdm_error)?,
            yaw: -self.fdm.read_node(self.nodes.rudder).map_err(fdm_error)?,
            throttle: self.fdm.read_node(self.nodes.throttle).map_err(fdm_error)?,
        })
    }

    /// Restores `snapshot`, or reports that it does not fit this aircraft or the
    /// properties wired by [`Self::wire`], and leaves the block unchanged.
    pub fn try_restore(&mut self, snapshot: &JsbsimFdmSnapshot) -> Result<(), BlockError> {
        self.wiring.fits(&snapshot.wired)?;
        self.fdm.restore(&snapshot.fdm).map_err(fdm_error)?;
        self.latest.clone_from(snapshot);
        Ok(())
    }

    fn read_vector(&mut self, nodes: [NodeId; 3]) -> Result<DVec3, BlockError> {
        let [x, y, z] = nodes;
        Ok(DVec3::new(
            self.fdm.read_node(x).map_err(fdm_error)?,
            self.fdm.read_node(y).map_err(fdm_error)?,
            self.fdm.read_node(z).map_err(fdm_error)?,
        ))
    }

    fn write_controls(&mut self, controls: ControlInputs) -> Result<(), BlockError> {
        let eff_throttle = (controls.throttle * self.latest.weather_power_scale).clamp(0.0, 1.0);
        let held = |node| self.wiring.is_held(&self.latest.wired, node);
        // The system nodes already drive throttle zero, including weather,
        // feather and split-throttle corrections. Do not send a preliminary value.
        for (node, value) in [
            (self.nodes.aileron, controls.roll),
            (self.nodes.elevator, -controls.pitch),
            (self.nodes.rudder, -controls.yaw),
        ] {
            if !held(node) {
                self.fdm.write_node(node, value).map_err(fdm_error)?;
            }
        }
        let selector_held = self
            .nodes
            .system
            .engine_selector()
            .is_some_and(|node| self.wiring.is_held(&self.latest.wired, node));
        self.nodes.system.unclaimed(held).write_step(
            &mut self.fdm,
            eff_throttle,
            self.latest.system,
            selector_held,
            self.period.as_seconds(),
        )?;
        self.wiring.write_held(&mut self.fdm, &self.latest.wired)
    }

    /// Reads the output and takes the snapshot of this instant.
    fn capture(&mut self, dt_s: f64) -> Result<(), BlockError> {
        let position_ft = self.fdm.location().ecef();
        let attitude = body_to_ecef(self.fdm.quaternion_ecef().to_array());
        let velocity_body_ft_s = self.read_vector(self.nodes.velocity_body)?;
        let rate_body = self.read_vector(self.nodes.rate_body)?;
        let output = VehicleState {
            position_ecef: DVec3::from_array(position_ft.to_array()) * METRES_PER_FOOT,
            velocity_ecef: attitude * (velocity_body_ft_s * METRES_PER_FOOT),
            attitude,
            angular_rate_body: rate_body,
        };
        if !(output.position_ecef.is_finite()
            && output.velocity_ecef.is_finite()
            && output.attitude.is_finite()
            && output.angular_rate_body.is_finite())
        {
            return Err(BlockError::NonFiniteState {
                block: BLOCK,
                detail: format!("{output:?}"),
            });
        }
        self.fdm
            .snapshot_into(&mut self.latest.fdm)
            .map_err(fdm_error)?;
        self.latest.output = output;
        self.latest.cg_structural_in = self.nodes.mass.sample(&mut self.fdm)?;
        self.latest.engines = self.nodes.system.engine_statuses(&mut self.fdm)?;
        let gear_legs_held = self
            .nodes
            .articulation
            .gear_unit_nodes()
            .into_iter()
            .flatten()
            .any(|node| self.wiring.is_held(&self.latest.wired, node));
        self.latest.articulation = self.nodes.articulation.sample(
            &mut self.fdm,
            &self.latest.articulation,
            self.latest.system,
            dt_s,
            gear_legs_held,
        )?;
        self.wiring.read_into(&mut self.fdm, &mut self.latest.wired)
    }

    fn advance(&mut self, controls: ControlInputs) -> Result<(), BlockError> {
        if self.latest.crashed {
            return Ok(());
        }
        if self.is_under_ground() {
            return self.crash();
        }
        self.write_controls(controls)?;
        if !self.fdm.run().map_err(fdm_error)? {
            return Err(BlockError::FdmTerminated { block: BLOCK });
        }
        self.capture(self.period.as_seconds())
    }
}

impl Block for JsbsimFdmBlock {
    type Input = KinematicInput;
    type Output = VehicleState;
    type Snapshot = JsbsimFdmSnapshot;

    fn period(&self) -> TickSpan {
        self.period
    }

    /// Advances one period. A step that fails leaves the aircraft where it
    /// was, and so does one with the centre of gravity under the ground, which
    /// ends the flight as [`JsbsimFdmBlock::crashed`] says.
    fn step(&mut self, input: &KinematicInput) -> Result<(), BlockError> {
        let result = self.advance(input.controls.clamped());
        if result.is_err() {
            self.fdm.restore(&self.latest.fdm).map_err(fdm_error)?;
        }
        result
    }

    fn output(&self) -> VehicleState {
        self.latest.output
    }

    fn snapshot(&self) -> JsbsimFdmSnapshot {
        self.latest.clone()
    }

    /// Restores `snapshot`. One that does not fit this aircraft or its wired
    /// properties is logged and ignored; [`JsbsimFdmBlock::try_restore`] reports it.
    fn restore(&mut self, snapshot: &JsbsimFdmSnapshot) {
        if let Err(error) = self.try_restore(snapshot) {
            tracing::error!(%error, "JSBSim snapshot does not fit this block");
        }
    }
}
