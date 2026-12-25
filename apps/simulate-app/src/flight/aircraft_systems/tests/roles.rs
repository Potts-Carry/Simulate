//! Routing keyboard, touch, anti-ice, and axis inputs by [`Role`] on flights with and
//! without aircraft systems.

use sim_core::ControlInputs;
use sim_input::{InputMapper, ProfileLibrary};
use winit::keyboard::KeyCode;

use super::*;
use crate::controls::touch::TouchFlightState;
use crate::controls::{ControlScheme, KeyBindings, VehicleClass};
use crate::keyboard::{CockpitAction, Keyboard, apply_aircraft_system_action};
use crate::tests::one_bus::{
    GEAR, IDLE_DEG, LANDING_LIGHT, STARTER_L, THROTTLE_L, THROTTLE_R, TO_DEG, WHEEL_BRAKE,
};

fn value(flight: &Flight, control: &str) -> f64 {
    let id = flight.control_called(control).unwrap();
    flight.fitted().unwrap().positions().value(id).unwrap()
}

#[test]
fn aircraft_without_systems_keeps_existing_system_control_behavior() {
    let mut flight = Flight::new().unwrap();
    assert!(!flight.has_systems());
    let mut mapper = InputMapper::new(ProfileLibrary::default());
    let mut keyboard = Keyboard::default();
    let keys = KeyBindings::default();

    apply_aircraft_system_action(CockpitAction::FlapsDown, &mut flight);
    let _ = keyboard.handle_code(KeyCode::KeyB, true, &keys, &mut mapper, &mut flight);
    let _ = keyboard.handle_code(KeyCode::KeyE, true, &keys, &mut mapper, &mut flight);
    fly(&mut flight, 0.25, 0.25);
    let sys = flight.system_controls().unwrap();
    assert!(sys.flaps_norm > 0.3);
    assert_eq!(sys.wheel_brake_norm, 1.0);
    assert!(sys.starter);

    let mut touch = TouchFlightState {
        brakes_held: false,
        ..Default::default()
    };
    let mut controls = ControlScheme::new(VehicleClass::FixedWing);
    keyboard.release_all(&mut mapper, &mut flight);
    let _ = touch.apply_to(&mut mapper, &mut controls, &mut flight, true);
    fly(&mut flight, 0.25, 0.25);
    let after = flight.system_controls().unwrap();
    assert_eq!(after.wheel_brake_norm, 0.0);
    assert!(!after.starter);
    assert!(flight.role_notice().is_none());
}

#[test]
fn discrete_keys_and_anti_ice_route_by_role_and_obey_guards() {
    let package = Package::new("roles_discrete");
    let mut flight = package.airborne(OneBusMaker::of(&package.id));
    let before_sys = flight.system_controls().unwrap();

    // Flaps step via Role::FlapLever.
    apply_aircraft_system_action(CockpitAction::FlapsDown, &mut flight);
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(detent(&flight, FLAPS), 1);
    apply_aircraft_system_action(CockpitAction::FlapsUp, &mut flight);
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(detent(&flight, FLAPS), 0);

    // Gear behind shut pull guard refuses with notice.
    apply_aircraft_system_action(CockpitAction::ToggleGear, &mut flight);
    assert!(flight.role_notice().is_some_and(|m| m.contains("GUARDED")));
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(detent(&flight, GEAR), 0);
    work(&mut flight, GEAR, ControlWork::Guard { open: true });
    apply_aircraft_system_action(CockpitAction::ToggleGear, &mut flight);
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(detent(&flight, GEAR), 1);

    // Three-position landing light resting at index 1 toggles 1 <-> 0.
    assert_eq!(detent(&flight, LANDING_LIGHT), 1);
    apply_aircraft_system_action(CockpitAction::ToggleLandingLight, &mut flight);
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(detent(&flight, LANDING_LIGHT), 0);
    apply_aircraft_system_action(CockpitAction::ToggleLandingLight, &mut flight);
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(detent(&flight, LANDING_LIGHT), 1);

    // Anti-ice refuses shut cover without opening it, then toggles once open.
    let state = flight.toggle_all_anti_ice();
    assert!(!state.pitot_heat);
    assert!(flight.role_notice().is_some_and(|m| m.contains("GUARDED")));
    work(&mut flight, PITOT_HEAT, ControlWork::Guard { open: true });
    let state_on = flight.toggle_all_anti_ice();
    assert!(state_on.pitot_heat);
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(detent(&flight, PITOT_HEAT), 1);

    // Nothing touched SystemControls on the systems aircraft.
    assert_eq!(flight.system_controls().unwrap(), before_sys);
}

#[test]
fn held_brakes_and_starter_release_on_key_up_menu_and_rewind() {
    let package = Package::new("roles_held");
    let mut flight = package.airborne(OneBusMaker::of(&package.id));
    let mut mapper = InputMapper::new(ProfileLibrary::default());
    let mut keyboard = Keyboard::default();
    let keys = KeyBindings::default();
    let mut touch = TouchFlightState::default();
    let mut controls = ControlScheme::new(VehicleClass::FixedWing);
    let before_sys = flight.system_controls().unwrap();

    fly(&mut flight, 0.5, 0.25);
    let _ = keyboard.handle_code(KeyCode::KeyB, true, &keys, &mut mapper, &mut flight);
    let _ = keyboard.handle_code(KeyCode::KeyE, true, &keys, &mut mapper, &mut flight);
    fly(&mut flight, 1.0, 0.25);
    assert_eq!(value(&flight, WHEEL_BRAKE), 1.0);
    assert_eq!(detent(&flight, STARTER_L), 1);

    // Releasing via release_all drops both.
    keyboard.release_all(&mut mapper, &mut flight);
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(value(&flight, WHEEL_BRAKE), 0.0);
    assert_eq!(detent(&flight, STARTER_L), 0);

    // Rewind to when both were held with no key held now: both release.
    let _ = flight.rewind_by_seconds(0.75).unwrap();
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(value(&flight, WHEEL_BRAKE), 0.0);
    assert_eq!(detent(&flight, STARTER_L), 0);

    // Touch BRK also drives Role::WheelBrake and never writes SystemControls.
    touch.brakes_held = true;
    let _ = touch.apply_to(&mut mapper, &mut controls, &mut flight, true);
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(value(&flight, WHEEL_BRAKE), 1.0);
    touch.release_flight_inputs();
    let _ = touch.apply_to(&mut mapper, &mut controls, &mut flight, true);
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(value(&flight, WHEEL_BRAKE), 0.0);

    // Continuous wheel brake axis respects pointer hold and clear_pointer_held.
    let brk = flight.control_called(WHEEL_BRAKE).unwrap();
    flight.set_pointer_held(brk, true);
    flight.set_wheel_brake_axis(0.5, true);
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(value(&flight, WHEEL_BRAKE), 0.0);
    flight.clear_pointer_held();
    flight.set_wheel_brake_axis(0.5, true);
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(value(&flight, WHEEL_BRAKE), 0.5);
    assert_eq!(flight.system_controls().unwrap(), before_sys);
}

#[test]
fn thrust_levers_obey_cutoff_guard_per_engine_and_pointer_priority() {
    let package = Package::new("roles_thrust");
    let mut flight = package.airborne(OneBusMaker::of(&package.id));
    let thr_l = flight.control_called(THROTTLE_L).unwrap();

    // Running flight starts at IDLE with shut cutoff latch; throttle 0..1 maps IDLE..TO.
    assert_eq!(value(&flight, THROTTLE_L), IDLE_DEG);
    assert_eq!(value(&flight, THROTTLE_R), IDLE_DEG);
    flight.sync_role_axes(
        ControlInputs {
            throttle: 0.0,
            ..Default::default()
        },
        true,
    );
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(value(&flight, THROTTLE_L), IDLE_DEG);
    assert_eq!(value(&flight, THROTTLE_R), IDLE_DEG);

    // Pointer holds left lever: axis moves only right lever.
    flight.set_pointer_held(thr_l, true);
    flight.sync_role_axes(
        ControlInputs {
            throttle: 1.0,
            ..Default::default()
        },
        false,
    );
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(value(&flight, THROTTLE_L), IDLE_DEG);
    assert_eq!(value(&flight, THROTTLE_R), TO_DEG);
    flight.set_pointer_held(thr_l, false);

    // Stationary axis does not overwrite left lever after pointer release.
    flight.sync_role_axes(
        ControlInputs {
            throttle: 1.0,
            ..Default::default()
        },
        false,
    );
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(value(&flight, THROTTLE_L), IDLE_DEG);

    // Per-engine thrust lever moves only the addressed engine.
    flight.set_thrust_lever(Some(0), 0.5, true);
    fly(&mut flight, 0.25, 0.25);
    assert!((value(&flight, THROTTLE_L) - (IDLE_DEG + TO_DEG) * 0.5).abs() < 1e-6);
    assert_eq!(value(&flight, THROTTLE_R), TO_DEG);

    // Cold and dark start keeps levers at CUT OFF behind shut latch.
    let (_, dover) = sim_scenery::builtin_airport_database()
        .by_code("KDOV")
        .unwrap();
    flight
        .spawn_at_airport_record(dover, 0, SpawnMode::Ramp)
        .unwrap();
    assert_eq!(value(&flight, THROTTLE_L), 0.0);
    flight.sync_role_axes(
        ControlInputs {
            throttle: 0.5,
            ..Default::default()
        },
        true,
    );
    assert!(flight.role_notice().is_some_and(|m| m.contains("GUARDED")));
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(value(&flight, THROTTLE_L), 0.0);
}

#[test]
fn missing_roles_and_legacy_keys_notify_once_per_flight() {
    let package = Package::new("roles_missing");
    let mut flight = package.airborne(OneBusMaker::of(&package.id));
    let before_sys = flight.system_controls().unwrap();

    assert!(!flight.toggle_airframe_deice());
    assert!(flight.role_notice().is_some_and(|m| m.contains("DE-ICE")));
    flight.tick_role_notice(5.0);
    assert!(flight.role_notice().is_none());
    assert!(!flight.toggle_airframe_deice());
    assert!(flight.role_notice().is_none());

    for action in [
        CockpitAction::MixtureRich,
        CockpitAction::CycleMagnetos,
        CockpitAction::ToggleTypeSwitch,
        CockpitAction::CycleCoolingFlaps,
        CockpitAction::ToggleFeatherLeft,
    ] {
        apply_aircraft_system_action(action, &mut flight);
        assert!(flight.role_notice().is_some(), "{action:?}");
        flight.tick_role_notice(5.0);
        apply_aircraft_system_action(action, &mut flight);
        assert!(flight.role_notice().is_none(), "{action:?}");
    }

    assert!(!flight.toggle_carb_heat());
    assert!(
        flight
            .role_notice()
            .is_some_and(|m| m.contains("CARB HEAT"))
    );
    flight.tick_role_notice(5.0);
    assert!(!flight.toggle_carb_heat());
    assert!(flight.role_notice().is_none());

    assert_eq!(flight.system_controls().unwrap(), before_sys);
}
