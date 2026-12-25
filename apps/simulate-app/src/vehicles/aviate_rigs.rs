use aviate_core::control::{Command, CommandSource, ControlMode, Setpoint, VehicleController};
use aviate_core::math::Quaternion;
use aviate_core::mixer::Mixer;
use aviate_core::types::NormalizedThrust;
use aviate_hal_io::SystemCommand;
use glam::{DVec3, EulerRot, Quat};
use sim_aviate::{
    AviateDirectConfig, AviateDirectRunner, DirectFixedWingKernel, DirectX500Kernel,
    X500_SKID_BELOW_CG_M, X500BemPlant, X500MultibodyPlant, build_direct_fixed_wing_kernel,
    build_direct_x500_kernel, direct_fixed_wing_controls,
};
use sim_core::{
    Block, ControlInputs, JSBSIM_DEFAULT_PERIOD, JsbsimFdmBlock, JsbsimFdmSnapshot,
    MultibodyVehicleSnapshot, SimInstant, TICKS_PER_SECOND, TickSpan, VehicleState,
};
use sim_geo::{BodyEllipsoid, Geodetic, LocalFrame, UtcTime};
use sim_pack::builtin_c172s_package;
use world_core::normal_gravity;

use super::jsbsim::{build_jsbsim_fdm, step_jsbsim_with_force};
use crate::{
    error::AppSimError, weather_rig::SharedWeatherField, world_surface::WorldSurfaceHandle,
};
use datalink::Datalink;
use guidance::update_x500_guidance;
use plant::{GimbalState, RemoteMode};
use satellites::Satellites;

mod datalink;
mod guidance;
mod plant;
mod satellites;
#[cfg(test)]
mod tests;

const X500_RATE_HZ: u64 = 400;
const _: () = assert!(TICKS_PER_SECOND.is_multiple_of(X500_RATE_HZ));
const X500_PERIOD: TickSpan = TickSpan::from_ticks(TICKS_PER_SECOND / X500_RATE_HZ);
const X500_XY_SPEED_M_S: f32 = 12.0;
const X500_CLIMB_SPEED_M_S: f32 = 5.0;
const X500_YAW_RATE_RAD_S: f32 = 1.2;
const X500_HOLD_SPEED_M_S: f32 = 0.25;
const X500_LAND_SPEED_M_S: f32 = 0.8;
/// Norm bound on horizontal velocity lead so `vel_p * lead` commands full `20°` tilt authority
/// without saturating Aviate's `1 g` per-axis NED acceleration box clamp at diagonal headings.
const X500_MAX_VEL_LEAD_M_S: f32 = 5.5;

/// Closed-loop Tier-0 Aviate X500 quadrotor plant backed by `mbd-multibody`
/// skid contacts and `mbd-aero` BEM rotor inflow physics.
pub struct AviateX500Rig {
    pub(super) body: X500MultibodyPlant,
    bem: X500BemPlant,
    wx: SharedWeatherField,
    pub(super) runner: AviateDirectRunner<
        aviate_core::control::multirotor::MultirotorController,
        aviate_core::mixer::QuadXMixerX500,
    >,
    sim_clock_offset: SimInstant,
    origin: Geodetic,
    origin_ecef: DVec3,
    origin_frame: LocalFrame,
    hold_ned_m: [f32; 3],
    holding_position: bool,
    yaw_rad: f32,
    /// Thrust added so far to hold a climb rate by the barometer alone.
    climb_trim: f32,
    remote: RemoteMode,
    gimbal: GimbalState,
    datalink: Datalink,
    satellites: Satellites,
    last_rotor_speeds_rad_s: [f64; 4],
    seq: u32,
}

/// Closed-loop Tier-0 Aviate fixed-wing plant.
pub struct AviateFixedWingRig {
    pub(super) fdm: JsbsimFdmBlock,
    pub(super) specific_force_frd_m_s2: DVec3,
    pub(super) runner: AviateDirectRunner<
        aviate_core::control::fixed_wing::FixedWingController,
        aviate_core::mixer::fixed_wing::FixedWingMixer,
    >,
    sim_clock_offset: SimInstant,
    origin: Geodetic,
    field_elev_m: f64,
    heading_rad: f32,
    seq: u32,
}

pub(super) fn build_aviate_x500(
    origin: Geodetic,
    heading_rad: f64,
    wx: &SharedWeatherField,
) -> Result<AviateX500Rig, AppSimError> {
    build_aviate_x500_with_ground(origin, heading_rad, None, wx)
}

pub(super) fn build_aviate_x500_with_ground(
    origin: Geodetic,
    heading_rad: f64,
    ground_m_override: Option<f64>,
    wx: &SharedWeatherField,
) -> Result<AviateX500Rig, AppSimError> {
    let g = normal_gravity(origin.into()).unwrap_or(9.806_65);
    let ground_m = ground_m_override
        .unwrap_or_else(|| {
            WorldSurfaceHandle::new()
                .ellipsoidal_ground_m(&origin)
                .unwrap_or(origin.height_m - super::X500_AIRBORNE_HOVER_AGL_M)
        })
        .min(origin.height_m - X500_SKID_BELOW_CG_M);
    let earth_gravity = sim_bodies::BodyDescriptor::earth()
        .map_err(sim_scenario::ScenarioError::from)?
        .fields()
        .gravity;
    let body = X500MultibodyPlant::new(
        origin,
        heading_rad,
        X500_PERIOD,
        UtcTime::from_unix_seconds(0.0),
        Box::new(wx.clone()),
        earth_gravity,
        ground_m,
    )
    .map_err(sim_scenario::ScenarioError::from)?;
    let bem = X500BemPlant::new()?;
    let kernel: DirectX500Kernel =
        build_direct_x500_kernel().ok_or(AppSimError::AviateKernel { detail: "x500" })?;
    let mut runner = AviateDirectRunner::new(kernel, AviateDirectConfig::industrial(origin))?;
    let mut at = SimInstant::START;
    let rest_force = DVec3::new(0.0, 0.0, -g);
    for _ in 0..400 {
        let _act = runner.step_cg(at, &body.output(), rest_force)?;
        at = at.advanced(X500_PERIOD);
    }
    runner.send_command(SystemCommand::Arm);
    let _act = runner.step_cg(at, &body.output(), rest_force)?;
    at = at.advanced(X500_PERIOD);
    Ok(AviateX500Rig {
        body,
        bem,
        wx: wx.clone(),
        runner,
        sim_clock_offset: at,
        origin,
        origin_ecef: BodyEllipsoid::WGS84.geodetic_to_fixed(&origin),
        origin_frame: LocalFrame::at(&origin),
        hold_ned_m: [0.0, 0.0, 0.0],
        holding_position: true,
        yaw_rad: wrap_pi_f32(heading_rad as f32),
        climb_trim: 0.0,
        remote: RemoteMode::None,
        gimbal: GimbalState::default(),
        datalink: Datalink::new(origin),
        satellites: Satellites::default(),
        last_rotor_speeds_rad_s: [0.0; 4],
        seq: 0,
    })
}

fn wrap_pi_f32(angle_rad: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (angle_rad + PI).rem_euclid(TAU) - PI
}

pub(super) fn step_aviate_x500(
    rig: &mut AviateX500Rig,
    controls: ControlInputs,
) -> Result<(), AppSimError> {
    update_x500_guidance(rig, controls);
    let act = rig.runner.step_cg(
        rig.sim_clock_offset,
        &rig.body.output(),
        rig.body.specific_force_cg_body(),
    )?;
    rig.sim_clock_offset = rig.sim_clock_offset.advanced(X500_PERIOD);
    rig.last_rotor_speeds_rad_s = rig.bem.rotor_speeds_rad_s(&act);
    let air = rig.body.air_state(&rig.wx);
    let wrenches = rig.bem.evaluate_direct_wrenches(&act, &air)?;
    rig.body
        .step_wrenches(&wrenches)
        .map_err(sim_scenario::ScenarioError::from)?;
    Ok(())
}

pub(super) fn build_aviate_fixed_wing(
    origin: Geodetic,
    heading_rad: f64,
    field_elev_m: f64,
) -> Result<AviateFixedWingRig, AppSimError> {
    let pkg = builtin_c172s_package().map_err(sim_scenario::ScenarioError::from)?;
    let (fdm, specific_force_frd_m_s2) = build_jsbsim_fdm(
        &pkg,
        origin,
        heading_rad,
        52.0,
        field_elev_m,
        JSBSIM_DEFAULT_PERIOD,
    )?;
    let kernel: DirectFixedWingKernel =
        build_direct_fixed_wing_kernel(&sim_aviate::c172_airframe()).ok_or(
            AppSimError::AviateKernel {
                detail: "fixed_wing",
            },
        )?;
    let mut runner = AviateDirectRunner::new(kernel, AviateDirectConfig::industrial(origin))?;
    let mut at = SimInstant::START;
    let state = fdm.output();
    for _ in 0..480 {
        let _act = runner.step_cg(at, &state, specific_force_frd_m_s2)?;
        at = at.advanced(JSBSIM_DEFAULT_PERIOD);
        if runner.is_ready() {
            break;
        }
    }
    runner.send_command(SystemCommand::Arm);
    let _act = runner.step_cg(at, &state, specific_force_frd_m_s2)?;
    at = at.advanced(JSBSIM_DEFAULT_PERIOD);
    Ok(AviateFixedWingRig {
        fdm,
        specific_force_frd_m_s2,
        runner,
        sim_clock_offset: at,
        origin,
        field_elev_m,
        heading_rad: heading_rad as f32,
        seq: 1,
    })
}

pub(super) fn step_aviate_fixed_wing(
    rig: &mut AviateFixedWingRig,
    controls: ControlInputs,
    surface: &WorldSurfaceHandle,
) -> Result<(), AppSimError> {
    let dt = rig.fdm.period().as_seconds() as f32;
    rig.heading_rad += (controls.yaw as f32) * 0.45 * dt;
    let roll_rad = (controls.roll as f32) * 35.0_f32.to_radians();
    let pitch_rad = (controls.pitch as f32) * 18.0_f32.to_radians();
    let q = Quat::from_euler(EulerRot::ZYX, rig.heading_rad, pitch_rad, roll_rad).normalize();
    let thrust = if controls.throttle > 0.01 {
        controls.throttle as f32
    } else {
        0.62
    };
    if rig.seq.is_multiple_of(4) {
        rig.runner
            .send_command(SystemCommand::FlightControl(Command {
                mode: ControlMode::Attitude,
                setpoint: Setpoint {
                    attitude: Some(Quaternion::new(q.w, q.x, q.y, q.z).normalize()),
                    collective_thrust: NormalizedThrust(thrust),
                    ..Setpoint::default()
                },
                config_mode_request: None,
                sensor_overrides: None,
                sequence: rig.seq,
                source: CommandSource::Gcs,
            }));
    }
    rig.seq = rig.seq.wrapping_add(1);
    let act = rig.runner.step_cg(
        rig.sim_clock_offset,
        &rig.fdm.output(),
        rig.specific_force_frd_m_s2,
    )?;
    rig.sim_clock_offset = rig.sim_clock_offset.advanced(rig.fdm.period());
    let fbw_controls = direct_fixed_wing_controls(&act);
    step_jsbsim_with_force(
        &mut rig.fdm,
        &mut rig.specific_force_frd_m_s2,
        fbw_controls,
        surface,
    )
}

/// Steps an Aviate runner on a frozen plant state until its estimator is ready (at least
/// `min_steps`, at most `max_steps`), arms it, and returns the runner's next clock instant.
fn fast_warm<C: VehicleController, M: Mixer>(
    runner: &mut AviateDirectRunner<C, M>,
    state: &VehicleState,
    specific_force_frd_m_s2: DVec3,
    period: TickSpan,
    [min_steps, max_steps]: [u32; 2],
) -> Result<SimInstant, AppSimError> {
    let mut at = SimInstant::START;
    for step in 0..max_steps {
        let _act = runner.step_cg(at, state, specific_force_frd_m_s2)?;
        at = at.advanced(period);
        if step.saturating_add(1) >= min_steps && runner.is_ready() {
            break;
        }
    }
    runner.send_command(SystemCommand::Arm);
    let _act = runner.step_cg(at, state, specific_force_frd_m_s2)?;
    Ok(at.advanced(period))
}

/// Rewindable state of an [`AviateX500Rig`]; the flight controller is rebuilt on restore.
#[derive(Debug, Clone)]
pub struct X500Snapshot {
    body: MultibodyVehicleSnapshot,
    ground_m: f64,
    origin: Geodetic,
    hold_ned_m: [f32; 3],
    holding_position: bool,
    yaw_rad: f32,
    climb_trim: f32,
    remote: RemoteMode,
    gimbal: GimbalState,
    datalink: Datalink,
    satellites: Satellites,
}

/// Rewindable state of an [`AviateFixedWingRig`]; the flight controller is rebuilt on restore.
#[derive(Debug, Clone)]
pub struct FixedWingSnapshot {
    fdm: JsbsimFdmSnapshot,
    origin: Geodetic,
    field_elev_m: f64,
    specific_force_frd_m_s2: DVec3,
    heading_rad: f32,
}

const X500_REWIND_WARM_STEPS: [u32; 2] = [60, 400];
const FIXED_WING_REWIND_WARM_STEPS: [u32; 2] = [80, 480];

impl AviateX500Rig {
    pub(super) fn snapshot(&self) -> X500Snapshot {
        let (body, ground_m) = self.body.snapshot();
        X500Snapshot {
            body,
            ground_m,
            origin: self.origin,
            hold_ned_m: self.hold_ned_m,
            holding_position: self.holding_position,
            yaw_rad: self.yaw_rad,
            climb_trim: self.climb_trim,
            remote: self.remote,
            gimbal: self.gimbal,
            datalink: self.datalink,
            satellites: self.satellites.clone(),
        }
    }

    /// Restores the body and rebuilds, fast-warms, and arms the controller at the restored state.
    pub(super) fn restore(&mut self, snap: &X500Snapshot) -> Result<(), AppSimError> {
        self.body
            .try_restore(&snap.body, snap.ground_m)
            .map_err(sim_scenario::ScenarioError::from)?;
        let kernel: DirectX500Kernel =
            build_direct_x500_kernel().ok_or(AppSimError::AviateKernel { detail: "x500" })?;
        let mut runner =
            AviateDirectRunner::new(kernel, AviateDirectConfig::industrial(snap.origin))?;
        let state = self.body.output();
        let force = self.body.specific_force_cg_body();
        self.sim_clock_offset = fast_warm(
            &mut runner,
            &state,
            force,
            X500_PERIOD,
            X500_REWIND_WARM_STEPS,
        )?;
        runner.hear_satellites(snap.satellites.fixed());
        self.runner = runner;
        self.origin = snap.origin;
        self.origin_ecef = BodyEllipsoid::WGS84.geodetic_to_fixed(&snap.origin);
        self.origin_frame = LocalFrame::at(&snap.origin);
        self.hold_ned_m = snap.hold_ned_m;
        self.holding_position = snap.holding_position;
        self.yaw_rad = snap.yaw_rad;
        self.climb_trim = snap.climb_trim;
        self.remote = snap.remote;
        self.gimbal = snap.gimbal;
        self.datalink = snap.datalink;
        self.satellites = snap.satellites.clone();
        self.seq = 0;
        Ok(())
    }
}

impl AviateFixedWingRig {
    pub(super) fn snapshot(&self) -> FixedWingSnapshot {
        FixedWingSnapshot {
            fdm: self.fdm.snapshot(),
            origin: self.origin,
            field_elev_m: self.field_elev_m,
            specific_force_frd_m_s2: self.specific_force_frd_m_s2,
            heading_rad: self.heading_rad,
        }
    }

    /// Restores the aircraft and rebuilds, fast-warms, and arms the controller there.
    pub(super) fn restore(&mut self, snap: &FixedWingSnapshot) -> Result<(), AppSimError> {
        self.fdm
            .try_restore(&snap.fdm)
            .map_err(sim_scenario::ScenarioError::from)?;
        self.fdm
            .set_terrain_elevation_m(snap.field_elev_m)
            .map_err(sim_scenario::ScenarioError::from)?;
        let kernel: DirectFixedWingKernel = build_direct_fixed_wing_kernel(
            &sim_aviate::c172_airframe(),
        )
        .ok_or(AppSimError::AviateKernel {
            detail: "fixed_wing",
        })?;
        let mut runner =
            AviateDirectRunner::new(kernel, AviateDirectConfig::industrial(snap.origin))?;
        let state = self.fdm.output();
        self.sim_clock_offset = fast_warm(
            &mut runner,
            &state,
            snap.specific_force_frd_m_s2,
            self.fdm.period(),
            FIXED_WING_REWIND_WARM_STEPS,
        )?;
        self.runner = runner;
        self.origin = snap.origin;
        self.field_elev_m = snap.field_elev_m;
        self.specific_force_frd_m_s2 = snap.specific_force_frd_m_s2;
        self.heading_rad = snap.heading_rad;
        Ok(())
    }
}
