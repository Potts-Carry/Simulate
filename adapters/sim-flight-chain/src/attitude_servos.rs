//! The autopilot's servos: the attitude installed avionics ask for, flown by the aircraft's
//! flight controller through the ailerons and the elevator.

use aviate_core::control::{Command, CommandSource, ControlMode, Setpoint};
use aviate_core::math::Quaternion;
use aviate_core::types::NormalizedThrust;
use aviate_hal_io::SystemCommand;
use glam::{DQuat, EulerRot};
use sim_avionics_bay::{AxisDemand, ServoDemand, ServoReport, ServoState, TrimSwitch};
use sim_core::ControlInputs;

use crate::{C172_PITCH_SERVO_HOLDS, C172Board, ServoShares, servo_controls};

#[cfg(test)]
mod tests;

/// A pilot who holds a control further than this from its centre slips the servo's clutch,
/// and with all of its travel leaves the servo no more than the least grip.
const SLIPS_FROM: f64 = 0.35;
const LEAST_GRIP: f64 = 0.2;
/// The load the pitch servo is reported at is its mean over this long, seconds.
const EFFORT_OVER_S: f64 = 1.5;
/// Above this load, a share of the servo's limit, the trim motor runs, until it is below the
/// lower one.
const TRIM_FROM: f64 = 0.5;
const TRIM_UNTIL: f64 = 0.125;
/// Speed of the trim motor for the servo and for the pilot's switch, full travels per
/// second.
const TRIM_PER_S: f64 = 0.03;
const SWITCH_PER_S: f64 = 0.06;

/// The roll and pitch servos and the pitch trim motor. A copy is their state, to come back
/// to with the aircraft's.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AttitudeServos {
    sequence: u32,
    /// Load on the pitch servo as a share of its limit, nose up positive.
    effort: f64,
    trimming: bool,
}

impl AttitudeServos {
    /// Does as the avionics have `asked` for the next `dt_s` seconds. The flight controller
    /// flies an attitude only while it goes on being told, so this belongs in every step of
    /// the avionics. The pilot keeps the throttle and the rudder.
    pub fn drive(&mut self, board: &mut C172Board, asked: &ServoDemand, dt_s: f64) {
        let switch = match asked.yoke.trim {
            _ if asked.yoke.disconnect => 0.0,
            TrimSwitch::Released => 0.0,
            TrimSwitch::NoseUp => SWITCH_PER_S,
            TrimSwitch::NoseDown => -SWITCH_PER_S,
        };
        if switch != 0.0 {
            run_trim(board, switch * dt_s);
        }
        let shares = if asked.yoke.disconnect {
            ServoShares::RELEASED
        } else {
            shares(asked, board.airframe().pilot_controls())
        };
        board.airframe_mut().set_servos(shares);
        if !shares.connected() {
            self.effort = 0.0;
            self.trimming = false;
            return;
        }
        if !board.controller().is_armed() {
            board.send_command(SystemCommand::Arm);
        }
        // The flight controller flies an axis whose servo is released level, where nothing
        // follows it.
        let flown = |axis: Option<AxisDemand>| axis.map_or(0.0, |axis| axis.attitude_deg);
        let throttle = board.airframe().pilot_controls().throttle;
        self.sequence = self.sequence.wrapping_add(1);
        board.send_command(attitude(
            self.sequence,
            flown(asked.roll),
            flown(asked.pitch),
            throttle,
        ));
        // A servo holds no more than its share of the control, and a released one nothing.
        let share = asked.pitch.map_or(0.0, |axis| axis.share);
        let held = share * servo_controls(board.last_command()).pitch;
        let load = (held / C172_PITCH_SERVO_HOLDS).clamp(-1.0, 1.0);
        self.effort += (load - self.effort) * (dt_s / EFFORT_OVER_S).min(1.0);
        self.trim(board, asked.auto_trim, dt_s);
    }

    /// Runs the trim motor, while it is `asked` to, until the elevator servo holds nothing.
    fn trim(&mut self, board: &mut C172Board, asked: bool, dt_s: f64) {
        let bears = if self.trimming { TRIM_UNTIL } else { TRIM_FROM };
        self.trimming = asked && self.effort.abs() > bears;
        if self.trimming {
            run_trim(board, self.effort.signum() * TRIM_PER_S * dt_s);
        }
    }

    /// What the servos tell the avionics.
    #[must_use]
    pub fn report(&self, board: &C172Board) -> ServoReport {
        let controller = board.controller();
        let servo = ServoState {
            ready: controller.is_ready() || controller.is_armed(),
            // Nothing in the simulated motors breaks.
            failed: false,
            effort: None,
        };
        ServoReport {
            roll: Some(servo),
            pitch: Some(ServoState {
                effort: Some(self.effort),
                ..servo
            }),
            yaw: None,
            trim: Some(servo),
        }
    }
}

/// Runs the elevator trim by `nose_up` of its full travel.
fn run_trim(board: &mut C172Board, nose_up: f64) {
    let airframe = board.airframe_mut();
    let mut controls = airframe.fdm().system_controls();
    let [_, elevator, _] = &mut controls.trim_norm;
    // The flight model's trim is positive nose down.
    *elevator = (*elevator - nose_up).clamp(-1.0, 1.0);
    airframe.set_system_controls(controls);
}

/// What the servos have of the controls while the pilot holds them at `hands`.
fn shares(asked: &ServoDemand, hands: ControlInputs) -> ServoShares {
    let share = |axis: Option<AxisDemand>, hand| match axis {
        Some(axis) if axis.share < 1.0 => axis.share,
        Some(_) => grip(hand),
        None => 0.0,
    };
    ServoShares {
        aileron: share(asked.roll, hands.roll),
        elevator: share(asked.pitch, hands.pitch),
        ..ServoShares::RELEASED
    }
}

/// What the clutch of a servo keeps of a control the pilot holds at `hand`.
fn grip(hand: f64) -> f64 {
    let slip = ((hand.abs() - SLIPS_FROM) / (1.0 - SLIPS_FROM)).clamp(0.0, 1.0);
    1.0 - slip * (1.0 - LEAST_GRIP)
}

fn attitude(sequence: u32, roll_deg: f64, pitch_deg: f64, throttle: f64) -> SystemCommand {
    let q = DQuat::from_euler(
        EulerRot::ZYX,
        0.0,
        pitch_deg.to_radians(),
        roll_deg.to_radians(),
    );
    SystemCommand::FlightControl(Command {
        mode: ControlMode::Attitude,
        setpoint: Setpoint {
            attitude: Some(Quaternion::new(
                q.w as f32, q.x as f32, q.y as f32, q.z as f32,
            )),
            collective_thrust: NormalizedThrust(throttle as f32),
            ..Setpoint::default()
        },
        config_mode_request: None,
        sensor_overrides: None,
        sequence,
        source: CommandSource::Autopilot,
    })
}
