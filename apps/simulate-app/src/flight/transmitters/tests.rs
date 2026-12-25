use super::*;
use crate::world_surface::WorldSurfaceHandle;

#[test]
fn a_jammer_stands_on_the_ground_ahead_and_only_from_then_on() {
    let mut flight = Flight::with_surface(WorldSurfaceHandle::new()).expect("flight");
    assert!(flight.transmitters.on_air(flight.now()).is_empty());
    flight.set_jammer(Jammer::StormRadar);
    let set_up = &flight.transmitters;
    assert_eq!(set_up.on_air(flight.now()).len(), 2);

    let here = flight.vehicle_state();
    let nose = here.attitude * DVec3::X;
    for emitter in set_up.on_air(flight.now()) {
        let Antenna::Mast { foot, .. } = emitter.antenna else {
            panic!("{emitter:?}");
        };
        let away = sim_geo::geodetic_to_ecef(&foot) - here.position_ecef;
        assert!((away.length() - AHEAD_M).abs() < 0.2 * AHEAD_M, "{away}");
        assert!(away.normalize().dot(nose) > 0.9, "{away}");
    }

    flight.set_jammer(Jammer::None);
    assert!(flight.transmitters.on_air(flight.now()).is_empty());
}

#[test]
fn turning_the_knob_forward_and_back_returns_to_the_same_jammer() {
    let mut jammer = Jammer::None;
    for _ in 0..5 {
        assert_eq!(jammer.next().previous(), jammer);
        jammer = jammer.next();
    }
    assert_eq!(jammer, Jammer::None);
}
