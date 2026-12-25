use sim_core::ControlInputs;
use sim_geo::{Geodetic, ecef_to_geodetic, geodetic_to_ecef};
use sim_scenario::SimTimeScale;

use super::*;
use crate::flight::Jammer;
use crate::weather_rig::{StartupSpawnOverride, StartupVehicle, WeatherShowcaseCase};
use crate::world_surface::WorldSurfaceHandle;

const FRAMES_PER_S: f64 = 30.0;

fn airborne(heading_rad: f64) -> Flight {
    let mut flight = Flight::with_surface(WorldSurfaceHandle::new()).expect("flight");
    let mut cfg = WeatherShowcaseCase::FairCumulus.config();
    cfg.vehicle = Some(StartupVehicle::C172s);
    cfg.spawn = Some(StartupSpawnOverride::Airborne {
        spawn: Geodetic::from_degrees(39.3, -75.5, 900.0),
        heading_rad,
        field_elev_m: 0.0,
    });
    flight
        .apply_startup_weather_at(&cfg, 1_780_000_000.0)
        .expect("weather");
    flight
}

fn fly(flight: &mut Flight, seconds: f64, roll: f64) {
    let steps = (seconds * FRAMES_PER_S).round() as u32;
    for _ in 0..steps {
        let controls = ControlInputs {
            roll,
            throttle: 0.72,
            ..ControlInputs::default()
        };
        flight
            .advance_by(1.0 / FRAMES_PER_S, controls, SimTimeScale::RealTime)
            .expect("frame");
    }
}

#[test]
fn silent_flight_reports_no_passive_intercepts_or_tracks() {
    let mut flight = airborne(0.0);
    fly(&mut flight, 3.0, 0.0);
    assert!(flight.passive_intercepts().is_empty());
    assert!(flight.passive_tracks().is_empty());
}

#[test]
fn passive_monitor_detects_and_triangulates_jammer_across_a_turn() {
    let mut flight = airborne(0.0);
    flight.set_jammer(Jammer::StormRadar);
    let emitter_ecef =
        geodetic_to_ecef(&match flight.transmitters.on_air(flight.now())[0].antenna {
            Antenna::Mast { foot, .. } => foot,
            Antenna::Aloft(pos) => pos,
        });
    fly(&mut flight, 2.0, 0.0);
    assert!(!flight.passive_intercepts().is_empty());
    assert_eq!(flight.passive_tracks().len(), 2);

    // Bank into a sustained turn to build bearing baseline parallax around the emitter.
    fly(&mut flight, 12.0, 0.25);
    fly(&mut flight, 20.0, 0.0);
    let fixed = flight
        .passive_tracks()
        .iter()
        .find_map(|track| track.fix)
        .expect("expected triangulated emitter fix");
    let true_geo = ecef_to_geodetic(emitter_ecef);
    let truth = geodetic_to_ecef(&Geodetic {
        height_m: fixed.position.height_m,
        ..true_geo
    });
    let err_m = geodetic_to_ecef(&fixed.position).distance(truth);
    assert!(
        err_m < (2.5 * fixed.accuracy_m).max(800.0),
        "{err_m:.0} m vs {:.0} m (span={:.1} deg, samples={})",
        fixed.accuracy_m,
        fixed.span_deg,
        fixed.samples,
    );
}

#[test]
fn rewind_restores_passive_monitor_state() {
    let mut flight = airborne(0.0);
    flight.set_jammer(Jammer::Regional);
    fly(&mut flight, 5.0, 0.0);
    let live = flight.radio.passive.clone();
    assert!(flight.scrub_by_seconds(-3.0).expect("scrub"));
    assert_ne!(flight.radio.passive, live);
    assert!(flight.scrub_to_live().expect("return"));
    assert_eq!(flight.radio.passive, live);
}
