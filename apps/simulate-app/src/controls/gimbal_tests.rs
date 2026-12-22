//! Unit tests for the Pilotage-modeled Xbox gimbal quasimode, zoom detents,
//! R3 rising-edge recenter, and flight-control masking.

use sim_input::{AxisSource, Control, GamepadAxis};

use super::gimbal::GIMBAL_INTEGRATION_STEP_S;
use super::*;

const RSX: AxisSource = AxisSource::Gamepad(GamepadAxis::RightStickX);
const RSY: AxisSource = AxisSource::Gamepad(GamepadAxis::RightStickY);
const LT: AxisSource = AxisSource::Gamepad(GamepadAxis::LeftTrigger);
const LSY: AxisSource = AxisSource::Gamepad(GamepadAxis::LeftStickY);

fn write_for(writes: &[(Control, f64)], control: Control) -> Option<f64> {
    writes.iter().find(|(c, _)| *c == control).map(|(_, v)| *v)
}

#[test]
fn lt_quasimode_masks_rs_and_lt_from_flight_and_neutralizes_on_entry_and_exit() {
    let mut scheme = ControlScheme::new(VehicleClass::Multirotor);
    assert_eq!(scheme.preset(), ControlPreset::QuadCamDrone);

    // Flying with right stick active before LT engages.
    let pre_roll = scheme.handle_axis(RSX, 0.7);
    assert!(write_for(&pre_roll, Control::Roll).is_some_and(|v| v > 0.3));
    let pre_pitch = scheme.handle_axis(RSY, 0.6);
    assert!(write_for(&pre_pitch, Control::Pitch).is_some_and(|v| v < -0.2));

    // Pulling LT > 0.5 engages quasimode AND neutralizes RS-bound flight controls.
    let enter = scheme.handle_axis(LT, 0.8);
    assert!(scheme.gimbal().is_quasimode_held());
    assert_eq!(write_for(&enter, Control::Roll), Some(0.0));
    assert_eq!(write_for(&enter, Control::Pitch), Some(0.0));
    assert_eq!(scheme.live().roll, 0.0);
    assert_eq!(scheme.live().pitch, 0.0);

    // Deflecting RS while LT is held produces ZERO flight writes and drives gimbal rates.
    assert!(scheme.handle_axis(RSX, 0.8).is_empty());
    assert!(scheme.handle_axis(RSY, 0.8).is_empty());
    assert_eq!(scheme.live().roll, 0.0);
    assert_eq!(scheme.live().pitch, 0.0);
    let demand = scheme.gimbal().demand();
    assert!(
        demand.yaw > 0.4,
        "right stick right -> pan right: {demand:?}"
    );
    assert!(demand.pitch > 0.4, "stick up -> camera up: {demand:?}");

    // Left stick climb still flies while aiming the camera.
    let climb = scheme.handle_axis(LSY, 0.5);
    assert_eq!(write_for(&climb, Control::Throttle), Some(0.75));

    // Plan one active tick, then release LT -> emits exactly one trailing neutral frame.
    let active_plan = scheme.gimbal_mut().step(GIMBAL_INTEGRATION_STEP_S).unwrap();
    assert!(active_plan.streaming);
    assert!(active_plan.pitch_rate_rps > 0.0);
    assert!(active_plan.yaw_rate_rps > 0.0);
    assert!(scheme.gimbal().pan_rad() > 0.0);
    assert!(scheme.gimbal().tilt_rad() > 0.0);

    assert!(scheme.handle_axis(LT, 0.0).is_empty());
    assert!(!scheme.gimbal().is_quasimode_held());
    let exit_plan = scheme.gimbal_mut().step(GIMBAL_INTEGRATION_STEP_S).unwrap();
    assert!(!exit_plan.streaming);
    assert_eq!(exit_plan.pitch_rate_rps, 0.0);
    assert_eq!(exit_plan.yaw_rate_rps, 0.0);
    assert_eq!(scheme.gimbal_mut().step(GIMBAL_INTEGRATION_STEP_S), None);
}

#[test]
fn deadzone_expo_and_pitch_invert_match_pilotage_default_profile() {
    let mut gimbal = GimbalState::new();
    // Sub-deadzone (0.09 < 0.10) reads exactly zero.
    gimbal.update_right_stick(0.09, -0.09);
    assert_eq!(gimbal.demand().yaw, 0.0);
    assert_eq!(gimbal.demand().pitch, 0.0);

    // Mid deflection verifies deadzone=0.1, expo=0.35 curve exactly.
    gimbal.update_right_stick(0.55, 0.55);
    let m: f64 = (0.55 - 0.1) / 0.9; // 0.5
    let expected = m * (1.0 - 0.35) + m.powi(3) * 0.35;
    assert!((gimbal.demand().yaw - expected).abs() < 1e-6);
    assert!((gimbal.demand().pitch - expected).abs() < 1e-6);

    // Travel clamps match Pilotage pointing.rs (pan +-PI, tilt [-PI/2, +PI/6]).
    let clamped = gimbal.integrate_rate(5.0, 5.0, 10.0);
    assert!(clamped);
    assert_eq!(gimbal.pan_rad(), GIMBAL_PAN_LIMIT_RAD);
    assert_eq!(gimbal.tilt_rad(), GIMBAL_TILT_MAX_RAD);

    let clamped_down = gimbal.integrate_rate(-5.0, -5.0, 10.0);
    assert!(clamped_down);
    assert_eq!(gimbal.pan_rad(), -GIMBAL_PAN_LIMIT_RAD);
    assert_eq!(gimbal.tilt_rad(), GIMBAL_TILT_MIN_RAD);
}

#[test]
fn r3_rising_edge_recenters_while_preserving_zoom_detent() {
    let mut scheme = ControlScheme::new(VehicleClass::Multirotor);
    assert!(scheme.gimbal_mut().set_pointing(0.5, -0.3));
    scheme.handle_button(PadButton::RightBumper, true);
    scheme.handle_button(PadButton::RightBumper, false);
    scheme.handle_button(PadButton::RightBumper, true);
    scheme.handle_button(PadButton::RightBumper, false);
    assert_eq!(scheme.gimbal().zoom_detent(), 2);
    assert_eq!(scheme.gimbal().zoom_factor(), 4.0);

    // R3 held while switching presets must advance baseline without firing a stale edge.
    let mut gimbal = GimbalState::new();
    let _ = gimbal.set_pointing(0.4, -0.2);
    assert!(!gimbal.set_reset_button(true, false));
    assert!(!gimbal.set_reset_button(true, true));
    assert_eq!(gimbal.pan_rad(), 0.4);
    assert!(!gimbal.set_reset_button(false, true));
    assert!(gimbal.set_reset_button(true, true));
    assert_eq!(gimbal.pan_rad(), 0.0);
    assert_eq!(gimbal.tilt_rad(), 0.0);

    // Rising edge on ControlScheme recenters pan/tilt AND preserves zoom detent.
    assert!(scheme.handle_gimbal_reset_button(true));
    assert!(
        !scheme.handle_gimbal_reset_button(true),
        "held is not a new edge"
    );
    assert_eq!(scheme.gimbal().pan_rad(), 0.0);
    assert_eq!(scheme.gimbal().tilt_rad(), 0.0);
    assert_eq!(scheme.gimbal().zoom_detent(), 2);
    assert_eq!(scheme.gimbal().zoom_factor(), 4.0);
    assert!(!scheme.handle_gimbal_reset_button(false));
}

#[test]
fn lb_rb_step_zoom_detents_with_boundary_refusal() {
    let mut scheme = ControlScheme::new(VehicleClass::Multirotor);
    assert_eq!(scheme.gimbal().zoom_factor(), 1.0);
    assert!(!scheme.gimbal_mut().zoom_out(), "widest detent refuses");
    for expected_factor in [2.0, 4.0, 8.0] {
        scheme.handle_button(PadButton::RightBumper, true);
        scheme.handle_button(PadButton::RightBumper, false);
        assert_eq!(scheme.gimbal().zoom_factor(), expected_factor);
    }
    assert!(!scheme.gimbal_mut().zoom_in(), "narrowest detent refuses");
    // Held bumper does not step repeatedly.
    scheme.handle_button(PadButton::LeftBumper, true);
    assert_eq!(scheme.gimbal().zoom_factor(), 4.0);
    scheme.handle_button(PadButton::LeftBumper, true);
    assert_eq!(scheme.gimbal().zoom_factor(), 4.0);
    scheme.handle_button(PadButton::LeftBumper, false);
    assert_eq!(scheme.gimbal().zoom_detent(), 2);
}

#[test]
fn x500_camera_mode_cycles_fpv_gimbal_chase() {
    let mut mode = X500CameraMode::Fpv;
    mode = mode.cycle_next();
    assert_eq!(mode, X500CameraMode::Gimbal);
    mode = mode.cycle_next();
    assert_eq!(mode, X500CameraMode::Chase);
    mode = mode.cycle_next();
    assert_eq!(mode, X500CameraMode::Fpv);
}
