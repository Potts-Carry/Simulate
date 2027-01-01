use super::*;

/// Yaw damper and flap hold valve of `vehicle` before and after its type switch is pressed.
fn pressed(vehicle: FreeFlightVehicle) -> [[bool; 2]; 2] {
    let mut flight = Flight::new().unwrap();
    flight.select_vehicle(vehicle).unwrap();
    let switches = |flight: &Flight| {
        let sys = flight.system_controls().unwrap();
        [sys.yaw_damper, sys.flap_valve_closed]
    };
    let before = switches(&flight);
    apply_aircraft_system_action(CockpitAction::ToggleTypeSwitch, &mut flight);
    [before, switches(&flight)]
}

#[test]
fn the_type_switch_works_what_the_type_has() {
    let orion = pressed(FreeFlightVehicle::JsbsimWp3d);
    assert_eq!(orion, [[true, false], [false, false]]);
    let [before, after] = pressed(FreeFlightVehicle::JsbsimP38g);
    assert_eq!((before[1], after[1]), (false, true));
    assert_eq!(before[0], after[0]);
}

#[test]
fn only_incremental_radio_controls_repeat() {
    use crate::host_guidance::radio::Command;
    for (key, action) in [
        (KeyCode::F5, Command::Training),
        (KeyCode::F9, Command::Select),
        (KeyCode::F10, Command::Vor),
        (KeyCode::F11, Command::Loc),
        (KeyCode::F12, Command::Direct),
    ] {
        assert_eq!(radio::command(key, false), Some(action));
        assert_eq!(radio::command(key, true), None);
    }
    for (key, steps) in [
        (KeyCode::F1, -20),
        (KeyCode::F2, 20),
        (KeyCode::PageDown, -1),
        (KeyCode::PageUp, 1),
    ] {
        assert_eq!(radio::command(key, true), Some(Command::Tune(steps)));
    }
    assert_eq!(radio::command(KeyCode::F4, true), Some(Command::Course(10)));
    assert_eq!(
        radio::command(KeyCode::Home, true),
        Some(Command::Course(-1))
    );
    assert_eq!(radio::command(KeyCode::F8, false), None);
}
