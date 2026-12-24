//! What the surfaces follow when hands and servos hold the controls together.

use super::*;

const PILOT: ControlInputs = ControlInputs {
    throttle: 0.7,
    roll: 0.1,
    pitch: -0.2,
    yaw: 0.3,
};
const SERVO: ControlInputs = ControlInputs {
    throttle: 0.4,
    roll: -0.3,
    pitch: 0.4,
    yaw: -0.1,
};

#[test]
fn released_and_clutched_servos_give_exactly_one_side() {
    assert_eq!(ServoShares::RELEASED.combine(PILOT, SERVO), PILOT);
    assert_eq!(ServoShares::FULL.combine(PILOT, SERVO), SERVO);
    assert!(!ServoShares::RELEASED.connected());
    assert!(ServoShares::FULL.connected());
}

#[test]
fn a_two_axis_autopilot_leaves_throttle_and_rudder_to_the_pilot() {
    assert_eq!(
        ServoShares::TWO_AXIS.combine(PILOT, SERVO),
        ControlInputs {
            roll: SERVO.roll,
            pitch: SERVO.pitch,
            ..PILOT
        }
    );
    assert!(ServoShares::TWO_AXIS.connected());
}

/// A servo that slips under the pilot's hand moves only its own control, to where the two
/// efforts balance.
#[test]
fn a_slipping_servo_meets_the_hand_in_between() {
    let slipping = ServoShares {
        elevator: 0.25,
        ..ServoShares::RELEASED
    };
    let controls = slipping.combine(PILOT, SERVO);
    assert!((controls.pitch - -0.05).abs() < 1e-12);
    assert_eq!(
        ControlInputs {
            pitch: PILOT.pitch,
            ..controls
        },
        PILOT
    );
    assert!(slipping.connected());
}
