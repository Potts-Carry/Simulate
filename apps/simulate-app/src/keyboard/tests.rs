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
