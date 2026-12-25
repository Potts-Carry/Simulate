use sim_core::ControlInputs;
use sim_geo::Geodetic;
use sim_scenario::SimTimeScale;
use sim_scenery::{AerodromeId, OsmAerodromeDiagram};

use super::*;
use crate::flight::SpawnMode;
use crate::weather_rig::{StartupSpawnOverride, StartupVehicle, WeatherShowcaseCase};

/// The Orion in level flight at `[latitude, longitude, height]`, away from the storm.
fn orion_over([lat, lon, height_m]: [f64; 3]) -> Flight {
    let mut flight = Flight::with_surface(WorldSurfaceHandle::new()).expect("flight");
    let mut cfg = WeatherShowcaseCase::HurricanePenetration.config();
    cfg.vehicle = Some(StartupVehicle::Wp3d);
    cfg.spawn = Some(StartupSpawnOverride::Airborne {
        spawn: Geodetic::from_degrees(lat, lon, height_m),
        heading_rad: 0.3,
        field_elev_m: 0.0,
    });
    flight
        .apply_startup_weather_at(&cfg, 1_780_000_000.0)
        .expect("weather");
    flight
}

fn fly(flight: &mut Flight, seconds: f64, frames_per_s: f64) {
    for _ in 0..(seconds * frames_per_s).round() as u32 {
        flight
            .advance_by(
                1.0 / frames_per_s,
                ControlInputs {
                    throttle: 0.7,
                    ..ControlInputs::default()
                },
                SimTimeScale::RealTime,
            )
            .expect("frame");
    }
}

/// Height of the wheels over the simulation's own ground straight below.
fn true_height_m(flight: &Flight) -> f64 {
    let at = ecef_to_geodetic(flight.vehicle_state().position_ecef);
    let ground_m = flight.surface.ellipsoidal_ground_m(&at).expect("ground");
    at.height_m - ground_m - WP3D_CG_OVER_WHEELS_M
}

#[test]
fn the_panel_shows_what_the_altimeter_hears_of_the_sea() {
    let mut flight = orion_over([38.4, -74.0, 600.0]);
    assert_eq!(flight.gauge_inputs().airframe.radar_height_m, None);
    fly(&mut flight, 1.0, 60.0);
    let heard = flight.radio_height_m().expect("an echo");
    let truth = true_height_m(&flight);
    assert!(
        (heard - truth).abs() < 0.02 * truth,
        "{heard:.1} m heard, {truth:.1} m true"
    );
    assert_eq!(
        flight.gauge_inputs().airframe.radar_height_m,
        Some(heard as f32)
    );
}

#[test]
fn out_of_reach_of_the_ground_the_panel_shows_nothing() {
    let mut flight = orion_over([38.4, -74.0, 3_000.0]);
    fly(&mut flight, 1.0, 60.0);
    assert_eq!(flight.gauge_inputs().airframe.radar_height_m, None);
}

#[test]
fn on_the_runway_it_reads_nought() {
    let diagram = OsmAerodromeDiagram::builtin(AerodromeId::NewarkKewr).expect("KEWR");
    let mut flight = Flight::new().expect("flight");
    flight
        .select_vehicle(FreeFlightVehicle::JsbsimWp3d)
        .expect("Orion");
    flight
        .spawn_at_aerodrome(&diagram, 0, SpawnMode::Threshold)
        .expect("threshold");
    for _ in 0..60 {
        flight
            .advance_by(1.0 / 30.0, ControlInputs::default(), SimTimeScale::RealTime)
            .expect("idle");
    }
    let heard = flight.radio_height_m().expect("an echo");
    assert!(heard.abs() < 0.6, "{heard:.2} m with the wheels down");
}

#[test]
fn frames_of_any_length_and_a_rewind_read_the_same() {
    let place = [38.4, -74.0, 900.0];
    let [mut smooth, mut stuttering] = [orion_over(place), orion_over(place)];
    fly(&mut smooth, 2.0, 60.0);
    fly(&mut stuttering, 2.0, 10.0);
    assert!(smooth.radio_height_m().is_some());
    assert_eq!(smooth.radio, stuttering.radio);

    fly(&mut smooth, 2.0, 30.0);
    let live = smooth.radio.clone();
    assert!(smooth.scrub_by_seconds(-1.0).expect("scrub"));
    assert!(smooth.radio != live);
    assert!(smooth.scrub_to_live().expect("return"));
    assert_eq!(smooth.radio, live);
}

#[test]
fn a_type_without_the_instrument_carries_no_altimeter() {
    let flight = Flight::new().expect("flight");
    assert_eq!(flight.free_vehicle(), Some(FreeFlightVehicle::JsbsimC172));
    assert!(flight.radio.storm.is_none());
    assert!(flight.radio.altimeter.is_none());
}

#[test]
fn the_receivers_hear_from_where_the_aircraft_is() {
    let flight = orion_over([39.30, -75.50, 900.0]);
    let heard = |state: &VehicleState| {
        flight
            .hear(state, None, |ether| {
                sim_navaids::NavReceiver::default().listen(111_400, &ether.listener, ether.scene)
            })
            .expect("radio")
    };
    let state = flight.vehicle_state();
    assert_eq!(heard(&state).map(|vor| vor.ident), Some(*b"ENO\0"));
    let ocean = Geodetic::from_degrees(39.3, -60.0, 900.0);
    let far = VehicleState {
        position_ecef: sim_geo::geodetic_to_ecef(&ocean),
        ..state
    };
    assert_eq!(heard(&far), None);
}
