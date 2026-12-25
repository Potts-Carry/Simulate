//! What the X500's outer loops ask of its flight controller, from what that controller itself
//! knows of the drone.

use aviate_core::control::{Command, CommandSource, ControlMode, Setpoint};
use aviate_core::math::Quaternion;
use aviate_core::types::NormalizedThrust;
use aviate_hal_io::SystemCommand;
use glam::{DVec3, Quat, Vec2, Vec3};
use sim_core::ControlInputs;

use super::plant::{
    RemoteMode, clamp_vel_lead, position_command, remote_guidance_cmd, velocity_command,
};
use super::{
    AviateX500Rig, X500_CLIMB_SPEED_M_S, X500_HOLD_SPEED_M_S, X500_LAND_SPEED_M_S,
    X500_MAX_VEL_LEAD_M_S, X500_PERIOD, X500_XY_SPEED_M_S, X500_YAW_RATE_RAD_S, wrap_pi_f32,
};

#[cfg(test)]
mod tests;

/// Lean at full stick of a drone that does not know its place, radians: as much as its velocity
/// loop may ask for.
const FULL_LEAN_RAD: f32 = 20.0 * core::f32::consts::PI / 180.0;
/// Thrust that holds the X500 up in still air at sea level, as a share of the most it has.
const HOVER_THRUST: f32 = 0.5929;
/// More thrust for each m/s that the drone climbs too slowly, and the same for each second that
/// it goes on. Assumed: they settle its climb within some seconds.
const THRUST_PER_M_S: f32 = 0.12;
const THRUST_PER_M: f32 = 0.04;
/// Most that the sum over time may add or take away.
const TRIM_LIMIT: f32 = 0.2;
/// Climb rate for each metre that is left to a height, 1/s.
const CLIMB_PER_M: f32 = 0.5;

/// What the flight controller makes of the drone's place and motion, north, east and down of
/// where it was launched.
#[derive(Debug, Clone, Copy)]
pub(super) struct Estimate {
    pub(super) position_ned_m: [f32; 3],
    pub(super) velocity_ned_m_s: DVec3,
    /// Where the nose points across the ground.
    nose: Vec2,
}

impl AviateX500Rig {
    /// The flight controller's own estimate, or `None` while it has none.
    pub(super) fn estimate(&self) -> Option<Estimate> {
        let state = self.runner.estimated_state()?;
        let ned = |ecef| self.origin_frame.ecef_to_ned_vector(ecef);
        let position = ned(state.position_ecef - self.origin_ecef).as_vec3();
        let nose = ned(state.attitude * DVec3::X).truncate().as_vec2();
        Some(Estimate {
            position_ned_m: position.to_array(),
            velocity_ned_m_s: ned(state.velocity_ecef),
            nose: nose
                .try_normalize()
                .unwrap_or(Vec2::from_angle(self.yaw_rad)),
        })
    }

    /// Whether the drone knows where it is.
    #[must_use]
    pub fn knows_place(&self) -> bool {
        self.runner.knows_place()
    }
}

/// Velocity the sticks ask for, north, east and down, and whether they ask for any.
fn stick_velocity_ned(controls: ControlInputs, nose: Vec2) -> ([f32; 3], bool) {
    let asked = Vec2::new(-controls.pitch as f32, controls.roll as f32) * X500_XY_SPEED_M_S;
    let across = nose.rotate(asked.clamp_length_max(X500_XY_SPEED_M_S));
    let down = if (controls.throttle - 0.5).abs() < 0.04 {
        0.0
    } else {
        ((0.5 - controls.throttle) * 2.0 * f64::from(X500_CLIMB_SPEED_M_S)) as f32
    };
    let moves = asked.abs().max_element() > 0.05 || down.abs() > 0.05;
    ([across.x, across.y, down], moves)
}

pub(super) fn update_x500_guidance(rig: &mut AviateX500Rig, controls: ControlInputs) {
    let Some(estimate) = rig.estimate() else {
        return;
    };
    let dt = X500_PERIOD.as_seconds() as f32;
    let tick = rig.seq;
    rig.seq = rig.seq.wrapping_add(1);
    let command = if rig.knows_place() {
        rig.climb_trim = 0.0;
        if rig.remote == RemoteMode::None {
            stick_guidance(rig, controls, &estimate, tick, dt)
        } else {
            remote_guidance_cmd(rig, &estimate, tick, dt)
        }
    } else {
        blind_guidance(rig, controls, &estimate, tick, dt)
    };
    if let Some(command) = command {
        rig.runner.send_command(command);
    }
}

fn stick_guidance(
    rig: &mut AviateX500Rig,
    controls: ControlInputs,
    estimate: &Estimate,
    tick: u32,
    dt: f32,
) -> Option<SystemCommand> {
    rig.yaw_rad = wrap_pi_f32(rig.yaw_rad + (controls.yaw as f32) * X500_YAW_RATE_RAD_S * dt);
    let ([north, east, down], moves) = stick_velocity_ned(controls, estimate.nose);
    let flown = estimate.velocity_ned_m_s;
    if moves || (flown.length() as f32) > X500_HOLD_SPEED_M_S {
        let entered = rig.holding_position;
        rig.holding_position = false;
        rig.hold_ned_m = estimate.position_ned_m;
        let (north, east) = clamp_vel_lead(
            flown.x as f32,
            flown.y as f32,
            north,
            east,
            X500_MAX_VEL_LEAD_M_S,
        );
        (entered || tick.is_multiple_of(2))
            .then(|| velocity_command([north, east, down], rig.yaw_rad, rig.seq))
    } else {
        let latched = !rig.holding_position;
        if latched {
            rig.hold_ned_m = estimate.position_ned_m;
            rig.holding_position = true;
        }
        (latched || tick.is_multiple_of(8))
            .then(|| position_command(rig.hold_ned_m, rig.yaw_rad, rig.seq))
    }
}

/// Flies a drone that does not know its place by what is left to it, its attitude and the
/// barometer: the operator leans it by hand, and one that has to come down or go home by itself
/// sinks where it is, wherever the wind takes it.
fn blind_guidance(
    rig: &mut AviateX500Rig,
    controls: ControlInputs,
    estimate: &Estimate,
    tick: u32,
    dt: f32,
) -> Option<SystemCommand> {
    let [_, _, down] = estimate.position_ned_m;
    let toward = |target: f32| {
        (CLIMB_PER_M * (target - down)).clamp(-X500_CLIMB_SPEED_M_S, X500_LAND_SPEED_M_S)
    };
    if matches!(rig.remote, RemoteMode::Return { .. }) && rig.on_ground() {
        rig.remote = RemoteMode::Land;
    }
    let ([north, east, sink], yaw_rate) = match rig.remote {
        RemoteMode::None => {
            let (asked, _) = stick_velocity_ned(controls, estimate.nose);
            (asked, (controls.yaw as f32) * X500_YAW_RATE_RAD_S)
        }
        RemoteMode::VelocityNed {
            vel_ned_m_s,
            yaw_rate_rad_s,
        } => (vel_ned_m_s, yaw_rate_rad_s),
        RemoteMode::PositionNed { pos_ned_m, .. } => ([0.0, 0.0, toward(pos_ned_m[2])], 0.0),
        RemoteMode::Takeoff { alt_agl_m } => {
            ([0.0, 0.0, toward(rig.ground_down_m() - alt_agl_m)], 0.0)
        }
        RemoteMode::Land if rig.on_ground() || !rig.is_armed() => {
            return remote_guidance_cmd(rig, estimate, tick, dt);
        }
        RemoteMode::Land | RemoteMode::Return { .. } => ([0.0, 0.0, X500_LAND_SPEED_M_S], 0.0),
    };
    rig.holding_position = false;
    rig.hold_ned_m = estimate.position_ned_m;
    rig.yaw_rad = wrap_pi_f32(rig.yaw_rad + yaw_rate * dt);
    let slow = estimate.velocity_ned_m_s.z as f32 - sink;
    if rig.is_armed() && !rig.body.in_ground_contact() {
        let trim = rig.climb_trim + THRUST_PER_M * slow * dt;
        rig.climb_trim = trim.clamp(-TRIM_LIMIT, TRIM_LIMIT);
    }
    let thrust = HOVER_THRUST + THRUST_PER_M_S * slow + rig.climb_trim;
    let lean = Vec2::new(north, east) / X500_XY_SPEED_M_S * FULL_LEAN_RAD;
    tick.is_multiple_of(2)
        .then(|| lean_command(lean, rig.yaw_rad, thrust, rig.seq))
}

/// Command to lean by `lean` radians toward north and east and to hold the drone up with
/// `thrust`, which is worth less the more it leans.
fn lean_command(lean: Vec2, heading_rad: f32, thrust: f32, seq: u32) -> SystemCommand {
    let lean = lean.clamp_length_max(FULL_LEAN_RAD);
    let angle = lean.length();
    let axis = Vec3::new(lean.y, -lean.x, 0.0).normalize_or(Vec3::X);
    let attitude = Quat::from_axis_angle(axis, angle) * Quat::from_rotation_z(heading_rad);
    let [x, y, z, w] = attitude.normalize().to_array();
    SystemCommand::FlightControl(Command {
        mode: ControlMode::Attitude,
        setpoint: Setpoint {
            attitude: Some(Quaternion::new(w, x, y, z).normalize()),
            collective_thrust: NormalizedThrust((thrust / angle.cos()).clamp(0.05, 1.0)),
            ..Setpoint::default()
        },
        config_mode_request: None,
        sensor_overrides: None,
        sequence: seq,
        source: CommandSource::Gcs,
    })
}
