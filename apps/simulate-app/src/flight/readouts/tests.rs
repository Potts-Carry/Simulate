use sim_core::ControlInputs;
use sim_scenario::SimTimeScale;

use super::*;

const DIVE: ControlInputs = ControlInputs {
    roll: 0.0,
    pitch: -0.6,
    yaw: 0.0,
    throttle: 1.0,
};

/// Flies `flight` with the stick held forward for up to `seconds`, until it hits the ground.
fn dive(flight: &mut Flight, seconds: usize) {
    for _ in 0..seconds {
        flight
            .advance_by(1.0, DIVE, SimTimeScale::RealTime)
            .expect("a crash is no error");
        if flight.crash_notice().is_some() {
            return;
        }
    }
}

#[test]
fn a_dive_into_the_ground_leaves_a_still_aircraft_that_a_rewind_flies_again() {
    let mut flight = Flight::new().expect("flight");
    assert_eq!(flight.crash_notice(), None);
    dive(&mut flight, 240);
    assert_eq!(flight.crash_notice(), Some(CRASHED));
    let wreck = flight.vehicle_state();
    assert_eq!(wreck.velocity_ecef, DVec3::ZERO);
    dive(&mut flight, 1);
    assert_eq!(flight.vehicle_state().position_ecef, wreck.position_ecef);

    let _ = flight.rewind_by_seconds(10.0).expect("rewind");
    assert_eq!(flight.crash_notice(), None);
    assert!(flight.vehicle_state().velocity_ecef.length() > 20.0);

    dive(&mut flight, 60);
    assert_eq!(flight.crash_notice(), Some(CRASHED));
    flight.restart().expect("restart");
    assert_eq!(flight.crash_notice(), None);
}
