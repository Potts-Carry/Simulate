//! Remote-control guidance state and gimbal readout storage for [`super::AviateX500Rig`].

use aviate_core::control::{Command, CommandSource, ControlMode, Setpoint};
use aviate_core::math::Quaternion;
use aviate_core::types::{Meters, MetersPerSecond, NormalizedThrust, Radians};
use aviate_hal_io::SystemCommand;

#[cfg(test)]
use super::datalink::Datalink;
use super::guidance::Estimate;

/// Height over the place of launch at which the drone goes home by itself, metres, unless it
/// is higher already. Assumed; it clears trees and houses.
const RETURN_HEIGHT_M: f32 = 60.0;
/// Shortfall of that height with which it sets off across, metres.
const RETURN_SLACK_M: f32 = 3.0;

/// Active remote-control override layered on top of local stick inputs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum RemoteMode {
    /// Manual stick / auto-position-hold mode (no remote override active).
    None,
    /// Remote NED velocity + yaw-rate target (e.g. from Pilotage or Xbox RC).
    VelocityNed {
        vel_ned_m_s: [f32; 3],
        yaw_rate_rad_s: f32,
    },
    /// Explicit NED position + heading target.
    PositionNed {
        pos_ned_m: [f32; 3],
        heading_rad: f32,
    },
    /// Autonomous climb/takeoff target altitude AGL above the active ground plane, m.
    Takeoff { alt_agl_m: f32 },
    /// Autonomous vertical descent until skid ground contact, then disarm.
    Land,
    /// The way home that the drone takes by itself while it hears nothing from its operator:
    /// straight up to `down_m` over the place of launch, then across.
    Return { down_m: f32 },
}

/// Gimbal pose and optical zoom magnification persisted alongside the X500 rig.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct GimbalState {
    pub(super) pan_rad: f64,
    pub(super) tilt_rad: f64,
    pub(super) roll_rad: f64,
    pub(super) zoom_factor: f64,
}

impl Default for GimbalState {
    fn default() -> Self {
        Self {
            pan_rad: 0.0,
            tilt_rad: 0.0,
            roll_rad: 0.0,
            zoom_factor: 1.0,
        }
    }
}

pub(super) fn clamp_vel_lead(
    cur_vn: f32,
    cur_ve: f32,
    vn_des: f32,
    ve_des: f32,
    max_lead: f32,
) -> (f32, f32) {
    let (err_n, err_e) = (vn_des - cur_vn, ve_des - cur_ve);
    let err_h = err_n.hypot(err_e);
    let scale = if err_h > max_lead {
        max_lead / err_h
    } else {
        1.0
    };
    (cur_vn + err_n * scale, cur_ve + err_e * scale)
}

pub(super) fn velocity_command(vel_ned: [f32; 3], heading_rad: f32, seq: u32) -> SystemCommand {
    let [vn, ve, vd] = vel_ned;
    SystemCommand::FlightControl(Command {
        mode: ControlMode::VelocityControl,
        setpoint: Setpoint {
            velocity: Some([
                MetersPerSecond(vn),
                MetersPerSecond(ve),
                MetersPerSecond(vd),
            ]),
            heading: Some(Radians(heading_rad)),
            ..Setpoint::default()
        },
        config_mode_request: None,
        sensor_overrides: None,
        sequence: seq,
        source: CommandSource::Gcs,
    })
}

fn idle_on_ground_command(heading_rad: f32, seq: u32) -> SystemCommand {
    let half = 0.5 * heading_rad;
    let (sin_h, cos_h) = half.sin_cos();
    SystemCommand::FlightControl(Command {
        mode: ControlMode::Attitude,
        setpoint: Setpoint {
            attitude: Some(Quaternion::new(cos_h, 0.0, 0.0, sin_h).normalize()),
            collective_thrust: NormalizedThrust(0.0),
            ..Setpoint::default()
        },
        config_mode_request: None,
        sensor_overrides: None,
        sequence: seq,
        source: CommandSource::Gcs,
    })
}

pub(super) fn position_command(pos_ned: [f32; 3], heading_rad: f32, seq: u32) -> SystemCommand {
    let [n, e, d] = pos_ned;
    SystemCommand::FlightControl(Command {
        mode: ControlMode::PositionHold,
        setpoint: Setpoint {
            position: Some([Meters(n), Meters(e), Meters(d)]),
            heading: Some(Radians(heading_rad)),
            ..Setpoint::default()
        },
        config_mode_request: None,
        sensor_overrides: None,
        sequence: seq,
        source: CommandSource::Gcs,
    })
}

pub(super) fn remote_guidance_cmd(
    rig: &mut super::AviateX500Rig,
    estimate: &Estimate,
    tick: u32,
    dt: f32,
) -> Option<SystemCommand> {
    let seq = rig.seq;
    let (current_pos_ned, vel_ned) = (estimate.position_ned_m, estimate.velocity_ned_m_s);
    match rig.remote {
        RemoteMode::VelocityNed {
            vel_ned_m_s: [vn_des, ve_des, vd_des],
            yaw_rate_rad_s,
        } => {
            rig.yaw_rad = super::wrap_pi_f32(rig.yaw_rad + yaw_rate_rad_s * dt);
            rig.holding_position = false;
            rig.hold_ned_m = current_pos_ned;
            let (vn, ve) = clamp_vel_lead(
                vel_ned.x as f32,
                vel_ned.y as f32,
                vn_des,
                ve_des,
                super::X500_MAX_VEL_LEAD_M_S,
            );
            tick.is_multiple_of(2)
                .then(|| velocity_command([vn, ve, vd_des], rig.yaw_rad, seq))
        }
        RemoteMode::PositionNed {
            pos_ned_m,
            heading_rad,
        } => {
            rig.yaw_rad = super::wrap_pi_f32(heading_rad);
            rig.hold_ned_m = pos_ned_m;
            rig.holding_position = true;
            tick.is_multiple_of(8)
                .then(|| position_command(pos_ned_m, rig.yaw_rad, seq))
        }
        RemoteMode::Takeoff { alt_agl_m } => {
            let [hold_n, hold_e, _] = rig.hold_ned_m;
            let target = [hold_n, hold_e, rig.ground_down_m() - alt_agl_m];
            rig.hold_ned_m = target;
            rig.holding_position = true;
            tick.is_multiple_of(8)
                .then(|| position_command(target, rig.yaw_rad, seq))
        }
        RemoteMode::Land => land_command(rig, current_pos_ned, vel_ned.z, tick, seq),
        RemoteMode::Return { down_m } => {
            rig.holding_position = false;
            rig.hold_ned_m = current_pos_ned;
            let velocity = homeward(current_pos_ned, vel_ned, down_m);
            tick.is_multiple_of(2)
                .then(|| velocity_command(velocity, rig.yaw_rad, seq))
        }
        RemoteMode::None => None,
    }
}

fn land_command(
    rig: &mut super::AviateX500Rig,
    current_pos_ned: [f32; 3],
    vel_down_m_s: f64,
    tick: u32,
    seq: u32,
) -> Option<SystemCommand> {
    if !rig.runner.is_armed() {
        rig.remote = RemoteMode::None;
        rig.hold_ned_m = current_pos_ned;
        rig.holding_position = true;
        return None;
    }
    rig.holding_position = false;
    if rig.on_ground() {
        if tick.is_multiple_of(40) {
            // Without valid velocity, aviate-core's landed debounce cannot clear
            // Airborne, so cut outputs via EmergencyTerminate once at rest.
            let command = if !rig.knows_place() && vel_down_m_s.abs() < 0.2 {
                SystemCommand::EmergencyTerminate
            } else {
                SystemCommand::Disarm
            };
            rig.runner.send_command(command);
        }
        tick.is_multiple_of(2)
            .then(|| idle_on_ground_command(rig.yaw_rad, seq))
    } else {
        tick.is_multiple_of(2)
            .then(|| velocity_command([0.0, 0.0, super::X500_LAND_SPEED_M_S], rig.yaw_rad, seq))
    }
}

/// Velocity to command to a drone that flies at `vel_ned`, so that it comes home at `down_m`:
/// north, east and down.
fn homeward([north, east, down]: [f32; 3], vel_ned: glam::DVec3, down_m: f32) -> [f32; 3] {
    let climb =
        (0.5 * (down_m - down)).clamp(-super::X500_CLIMB_SPEED_M_S, super::X500_LAND_SPEED_M_S);
    let away = north.hypot(east);
    let speed = if down > down_m + RETURN_SLACK_M {
        0.0
    } else {
        (0.5 * away).min(super::X500_XY_SPEED_M_S)
    };
    let (vn, ve) = clamp_vel_lead(
        vel_ned.x as f32,
        vel_ned.y as f32,
        -north / away.max(0.1) * speed,
        -east / away.max(0.1) * speed,
        super::X500_MAX_VEL_LEAD_M_S,
    );
    [vn, ve, climb]
}

impl super::AviateX500Rig {
    /// Whether the radio link to the operator holds.
    #[must_use]
    pub const fn hears_operator(&self) -> bool {
        self.datalink.up()
    }

    /// Puts the operator somewhere else than at the place of launch.
    #[cfg(test)]
    pub(crate) fn operate_from(&mut self, place: sim_geo::Geodetic) {
        self.datalink = Datalink::new(place);
    }

    /// Lets a step go by for the drone's radios. One that has just lost its link goes home by
    /// itself, unless it is landing already or stands on the ground. One that has it back
    /// waits where it is for orders.
    pub(crate) fn step_radios(
        &mut self,
        scene: sim_rf::RfScene<'_>,
    ) -> Result<(), sim_rf::RfError> {
        let state = self.body.output();
        let drone = sim_geo::ecef_to_geodetic(state.position_ecef);
        let up = state.attitude * glam::DVec3::NEG_Z;
        if let Some(fixed) = self.satellites.step(&drone, up, scene)? {
            self.runner.hear_satellites(fixed);
        }
        let had = self.datalink.up();
        self.datalink.step(&drone, scene)?;
        match (had, self.datalink.up()) {
            (true, false)
                if self.remote != RemoteMode::Land
                    && self.is_armed()
                    && !self.body.in_ground_contact() =>
            {
                let [_, _, down] = self
                    .estimate()
                    .map_or(self.hold_ned_m, |estimate| estimate.position_ned_m);
                self.remote = RemoteMode::Return {
                    down_m: down.min(-RETURN_HEIGHT_M),
                };
            }
            (false, true) if matches!(self.remote, RemoteMode::Return { .. }) => {
                self.command_position_hold();
                self.remote = RemoteMode::None;
            }
            _ => {}
        }
        Ok(())
    }

    /// Whether the skids rest on or just above the ground plane.
    pub(super) fn on_ground(&self) -> bool {
        let geo = sim_geo::BodyEllipsoid::WGS84.fixed_to_geodetic(self.body.output().position_ecef);
        let agl = geo.height_m - self.body.ground_elevation_m();
        self.body.in_ground_contact() || agl <= super::X500_SKID_BELOW_CG_M + 0.04
    }

    /// The ground below, down from the place of launch, metres.
    pub(super) fn ground_down_m(&self) -> f32 {
        (self.origin.height_m - self.body.ground_elevation_m()) as f32
    }

    /// Arms the Aviate X500 flight controller.
    pub fn arm(&mut self) {
        self.runner.send_command(SystemCommand::Arm);
    }

    /// Disarms the Aviate X500 flight controller.
    pub fn disarm(&mut self) {
        self.runner.send_command(SystemCommand::Disarm);
    }

    /// Sets the armed state of the Aviate X500 flight controller.
    pub fn set_armed(&mut self, armed: bool) {
        if armed {
            self.arm();
        } else {
            self.disarm();
        }
    }

    /// Returns whether the Aviate X500 flight controller is currently armed.
    #[must_use]
    pub fn is_armed(&self) -> bool {
        self.runner.is_armed()
    }

    /// Returns whether the onboard EKF and pre-arm gates report ready.
    #[allow(dead_code, reason = "public readiness query for RC/harness callers")]
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.runner.is_ready()
    }

    /// Commands remote NED velocity (`m/s`) and yaw rate (`rad/s`), or holds
    /// current position when `vel_ned_m_s` is `None`.
    pub fn set_remote_velocity_ned(&mut self, vel_ned_m_s: Option<[f32; 3]>, yaw_rate_rad_s: f32) {
        match vel_ned_m_s {
            Some(vel) => {
                self.remote = RemoteMode::VelocityNed {
                    vel_ned_m_s: vel,
                    yaw_rate_rad_s,
                };
            }
            None => self.command_position_hold(),
        }
    }

    /// Commands an explicit NED position (`m`) and heading (`rad`) setpoint.
    #[allow(dead_code, reason = "public RC setpoint API for harness callers")]
    pub fn set_position_target_ned(&mut self, pos_ned_m: [f32; 3], heading_rad: f32) {
        self.remote = RemoteMode::PositionNed {
            pos_ned_m,
            heading_rad,
        };
    }

    /// Latches the current estimated position and holds hover via Aviate's `PositionHold`.
    pub fn command_position_hold(&mut self) {
        let cur = self
            .estimate()
            .map_or(self.hold_ned_m, |estimate| estimate.position_ned_m);
        self.hold_ned_m = cur;
        self.holding_position = true;
        self.remote = RemoteMode::PositionNed {
            pos_ned_m: cur,
            heading_rad: self.yaw_rad,
        };
    }

    /// Arms and climbs to `alt_agl_m` above the active landing-skid ground plane.
    pub fn command_takeoff(&mut self, alt_agl_m: f32) {
        if let Some(estimate) = self.estimate() {
            self.hold_ned_m = estimate.position_ned_m;
        }
        self.holding_position = true;
        self.remote = RemoteMode::Takeoff {
            alt_agl_m: alt_agl_m.max(1.0),
        };
        if !self.runner.is_armed() {
            self.arm();
        }
    }

    /// Descends vertically until skid ground contact, then disarms automatically.
    pub fn command_land(&mut self) {
        self.remote = RemoteMode::Land;
    }

    /// Clears any active remote-control command immediately for neutral handover
    /// or operator takeover.
    pub fn clear_remote_command(&mut self) {
        self.remote = RemoteMode::None;
    }

    /// Updates the ellipsoidal ground elevation beneath the landing skids, m.
    #[allow(
        dead_code,
        reason = "public ground-elevation setter for harness callers"
    )]
    pub fn set_ground_elevation_m(&mut self, ground_ellipsoidal_m: f64) {
        self.body.set_ground_elevation_m(ground_ellipsoidal_m);
    }

    /// Current ellipsoidal ground elevation beneath the landing skids, m.
    #[allow(
        dead_code,
        reason = "public ground-elevation query for harness callers"
    )]
    #[must_use]
    pub fn ground_elevation_m(&self) -> f64 {
        self.body.ground_elevation_m()
    }

    /// `true` while any landing skid carries normal ground reaction load.
    #[allow(dead_code, reason = "public ground-contact telemetry for callers")]
    #[must_use]
    pub fn in_ground_contact(&self) -> bool {
        self.body.in_ground_contact()
    }

    /// Latest commanded rotor shaft speeds in Aviate Quad-X lane order, rad/s.
    #[allow(dead_code, reason = "public rotor-speed telemetry for callers")]
    #[must_use]
    pub const fn rotor_speeds_rad_s(&self) -> [f64; 4] {
        self.last_rotor_speeds_rad_s
    }

    /// Returns `(pan_rad, tilt_rad, roll_rad, zoom_factor)` for the 3-axis payload gimbal.
    #[allow(dead_code, reason = "public gimbal telemetry readout for callers")]
    #[must_use]
    pub const fn gimbal_state(&self) -> (f64, f64, f64, f64) {
        (
            self.gimbal.pan_rad,
            self.gimbal.tilt_rad,
            self.gimbal.roll_rad,
            self.gimbal.zoom_factor,
        )
    }

    /// Stores the latest 3-axis payload gimbal angles (`rad`) and optical zoom factor (`>= 1.0`).
    pub fn set_gimbal_state(
        &mut self,
        pan_rad: f64,
        tilt_rad: f64,
        roll_rad: f64,
        zoom_factor: f64,
    ) {
        self.gimbal = GimbalState {
            pan_rad: if pan_rad.is_finite() { pan_rad } else { 0.0 },
            tilt_rad: if tilt_rad.is_finite() { tilt_rad } else { 0.0 },
            roll_rad: if roll_rad.is_finite() { roll_rad } else { 0.0 },
            zoom_factor: if zoom_factor.is_finite() {
                zoom_factor.max(1.0)
            } else {
                1.0
            },
        };
    }

    /// Steps the closed-loop Aviate X500 rig once at `400 Hz`.
    #[allow(dead_code, reason = "public step helper for harness callers")]
    pub fn step_with_controls(
        &mut self,
        controls: sim_core::ControlInputs,
    ) -> Result<(), crate::error::AppSimError> {
        super::step_aviate_x500(self, controls)
    }
}
