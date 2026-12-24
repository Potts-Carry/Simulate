use std::collections::BTreeMap;

use sim_core::ControlInputs;
use sim_geo::{Geodetic, ecef_to_geodetic};
use sim_radar::{Radial, TailBeam};
use sim_scenario::SimTimeScale;
use sim_scenery::{LiveDemBridge, TerrariumTile, project_to_tile};

use super::*;
use crate::vehicles::FreeFlightVehicle;
use crate::weather_rig::{StartupSpawnOverride, StartupVehicle, WeatherShowcaseCase};
use crate::world_surface::WorldSurfaceHandle;

const START_UTC_S: f64 = 1_780_000_000.0;

/// The Orion at `[latitude, longitude, height]`, in the reconnaissance hurricane's world.
fn orion_over(
    surface: WorldSurfaceHandle,
    [lat, lon, height_m]: [f64; 3],
    heading_deg: f64,
) -> Flight {
    let mut flight = Flight::with_surface(surface).expect("flight");
    let mut cfg = WeatherShowcaseCase::HurricanePenetration.config();
    cfg.vehicle = Some(StartupVehicle::Wp3d);
    cfg.spawn = Some(StartupSpawnOverride::Airborne {
        spawn: Geodetic::from_degrees(lat, lon, height_m),
        heading_rad: heading_deg.to_radians(),
        field_elev_m: 0.0,
    });
    flight
        .apply_startup_weather_at(&cfg, START_UTC_S)
        .expect("storm");
    flight
}

/// West-north-west of the eye.
fn orion() -> Flight {
    orion_over(WorldSurfaceHandle::new(), [38.4, -74.45, 3_000.0], 20.0)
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

fn radars(flight: &Flight) -> &StormRadars {
    flight.storm_radars().expect("the Orion carries radars")
}

fn radar(flight: &Flight) -> &WeatherRadar {
    &radars(flight).lower_fuselage
}

fn by_bearing(flight: &Flight) -> BTreeMap<i64, Radial> {
    radar(flight)
        .radials()
        .map(|radial| (radial.azimuth_deg.round() as i64, radial.clone()))
        .collect()
}

#[test]
fn the_echo_stands_where_the_storm_does() {
    let mut flight = orion();
    flight.fill_radar_scope().expect("sweep");
    let (north, east) = flight.cyclone_offset_ne_m().expect("a storm");
    let mut centre = [0.0, 0.0];
    for radial in radar(&flight).radials() {
        let (sin, cos) = radial.azimuth_deg.to_radians().sin_cos();
        for (gate, dbz) in radial.gates_dbz.iter().enumerate() {
            let range_m = (gate as f64 + 0.5) * radial.gate_m;
            if range_m > 20_000.0 && dbz.is_some_and(|dbz| dbz >= 35.0) {
                centre[0] += range_m * cos;
                centre[1] += range_m * sin;
            }
        }
    }
    let [n, e] = centre;
    assert!(n.hypot(e) > 0.0, "a hurricane 80 km away must echo");
    let shown = e.atan2(n).to_degrees();
    let truth = (-east).atan2(-north).to_degrees();
    let off = (shown - truth + 180.0).rem_euclid(360.0) - 180.0;
    assert!(
        off.abs() < 15.0,
        "echo toward {shown:.0}, eye at {truth:.0}"
    );
}

#[test]
fn frames_of_any_length_paint_the_same_radials() {
    let [mut smooth, mut stuttering] = [orion(), orion()];
    fly(&mut smooth, 3.0, 60.0);
    fly(&mut stuttering, 3.0, 7.0);
    let (smooth, stuttering) = (by_bearing(&smooth), by_bearing(&stuttering));
    let shared: Vec<_> = smooth
        .iter()
        .filter_map(|(bearing, radial)| Some((radial, stuttering.get(bearing)?)))
        .collect();
    assert!(shared.len() >= 34, "{} radials in both", shared.len());
    assert!(shared.iter().all(|(a, b)| a == b));
}

/// Rays of the tail radar's beams, by direction about the fuselage.
fn tail_rays(flight: &Flight) -> Vec<sim_radar::TailRay> {
    let tail = &radars(flight).tail;
    [TailBeam::Fore, TailBeam::Aft]
        .into_iter()
        .flat_map(|beam| (0..360).map(move |turn| (beam, f64::from(turn) + 0.5)))
        .filter_map(|(beam, turn)| tail.ray_toward(beam, turn).cloned())
        .collect()
}

#[test]
fn the_tail_radar_reads_the_storm_the_same_however_frames_fall() {
    let [mut smooth, mut stuttering] = [orion(), orion()];
    fly(&mut smooth, 7.0, 60.0);
    fly(&mut stuttering, 7.0, 7.0);
    let smooth = tail_rays(&smooth);
    assert!(smooth.len() > 400, "{} rays", smooth.len());
    let speeds =
        |ray: &sim_radar::TailRay| ray.gates.iter().filter(|g| g.speed_m_s().is_some()).count();
    assert!(smooth.iter().map(speeds).sum::<usize>() > 1_000);
    let stuttering = tail_rays(&stuttering);
    let twins = |ray: &sim_radar::TailRay| smooth.iter().find(|other| other.at == ray.at).cloned();
    let pairs: Vec<_> = stuttering
        .iter()
        .filter_map(|ray| Some((ray, twins(ray)?)))
        .collect();
    assert!(pairs.len() > 400, "{} pairs", pairs.len());
    assert!(pairs.iter().all(|(ray, twin)| *ray == twin));
}

#[test]
fn rewinding_unpaints_the_scope_and_coming_back_repaints_it() {
    let mut flight = orion();
    fly(&mut flight, 4.0, 30.0);
    let live = radars(&flight).clone();
    assert!(flight.scrub_by_seconds(-2.0).expect("scrub"));
    let now = flight.now();
    assert!(radar(&flight).radials().count() < live.lower_fuselage.radials().count());
    assert!(radar(&flight).radials().all(|radial| radial.at <= now));
    assert!(radars(&flight).tail.rays().all(|ray| ray.at <= now));
    assert!(flight.scrub_to_live().expect("return"));
    assert!(radars(&flight) == &live);
}

#[test]
fn a_new_flight_keeps_the_knobs_and_clears_the_scope() {
    let mut flight = orion();
    flight.turn_radar_knob(RadarKnob::Range, Step::Next);
    flight.turn_radar_knob(RadarKnob::Tilt, Step::Prev);
    flight.turn_radar_knob(RadarKnob::TailRange, Step::Prev);
    fly(&mut flight, 0.5, 30.0);
    assert!(radar(&flight).radials().count() > 0);
    flight.restart().expect("restart");
    let controls = radar(&flight).controls();
    assert_eq!((controls.range_nm, controls.tilt_deg), (160.0, -1.0));
    assert_eq!(radars(&flight).tail.controls().range_km, 20.0);
    assert_eq!(radar(&flight).radials().count(), 0);
    assert_eq!(radars(&flight).tail.rays().count(), 0);
    flight
        .select_vehicle(FreeFlightVehicle::JsbsimC172)
        .expect("vehicle");
    assert!(flight.storm_radars().is_none());
}

#[test]
fn knobs_click_between_their_stops() {
    let turn = |knob, step, clicks| {
        let start = StormRadarControls::default();
        (0..clicks).fold(start, |controls, _| turned(controls, knob, step))
    };
    let scope = |knob, step, clicks| turn(knob, step, clicks).lower_fuselage;
    assert_eq!(scope(RadarKnob::Range, Step::Prev, 9).range_nm, 10.0);
    assert_eq!(scope(RadarKnob::Range, Step::Next, 9).range_nm, 160.0);
    assert_eq!(scope(RadarKnob::Gain, Step::Next, 2).gain_db, 10.0);
    assert!(!scope(RadarKnob::Transmit, Step::Next, 1).transmitting);
    assert!(scope(RadarKnob::Transmit, Step::Next, 2).transmitting);
    let tail = |knob, step, clicks| turn(knob, step, clicks).tail;
    assert_eq!(tail(RadarKnob::TailRange, Step::Prev, 9).range_km, 10.0);
    assert_eq!(tail(RadarKnob::TailRange, Step::Next, 9).range_km, 75.0);
    assert_eq!(
        tail(RadarKnob::TailWindHeight, Step::Prev, 1).wind_height_km,
        2.5
    );
    assert!(!tail(RadarKnob::TailTransmit, Step::Next, 1).transmitting);
}

/// Range along `bearing_deg` at which `flight` would hit rising ground.
fn cliff_m(flight: &Flight, bearing_deg: f64) -> Option<f64> {
    const EARTH_M: f64 = 6_378_137.0;
    let from = ecef_to_geodetic(flight.vehicle_state().position_ecef);
    let (sin, cos) = bearing_deg.to_radians().sin_cos();
    (10..400)
        .map(|step| f64::from(step) * 100.0)
        .find(|range_m| {
            let at = Geodetic {
                lat_rad: from.lat_rad + range_m * cos / EARTH_M,
                lon_rad: from.lon_rad + range_m * sin / (EARTH_M * from.lat_rad.cos()),
                height_m: 0.0,
            };
            let ground_m = flight.surface.ellipsoidal_ground_m(&at);
            ground_m.is_some_and(|ground_m| ground_m > from.height_m)
        })
}

#[test]
fn streamed_high_ground_echoes_and_hides_what_lies_behind_it() {
    const ZOOM: u8 = 10;
    let surface = WorldSurfaceHandle::new_bare_earth();
    let bridge = LiveDemBridge::new();
    // A plain with a plateau to its east, on ground no catalog covers.
    for (lon_deg, height_m) in [(8.0, 400.0), (8.0 + 360.0 / 1024.0, 3_600.0)] {
        let at = Geodetic::from_degrees(46.5, lon_deg, 0.0);
        let tile = project_to_tile(&at, ZOOM).expect("tile").tile;
        let heights = TerrariumTile::from_heights(16, 16, vec![height_m; 256]).expect("heights");
        bridge.ingest_terrarium_tile(tile, heights).expect("ingest");
    }
    assert_eq!(surface.drain(&bridge), 2);
    let mut flight = orion_over(surface, [46.5, 8.0, 2_500.0], 0.0);
    flight.turn_radar_knob(RadarKnob::Range, Step::Prev);
    flight.fill_radar_scope().expect("sweep");
    let radial = radar(&flight).radial_toward(90.0).expect("radial east");
    let cliff_m = cliff_m(&flight, radial.azimuth_deg).expect("a cliff to the east");
    let (gate, _) = radial
        .gates_dbz
        .iter()
        .enumerate()
        .filter_map(|(gate, dbz)| Some((gate, (*dbz)?)))
        .max_by(|(_, a), (_, b)| a.total_cmp(b))
        .expect("an echo");
    let seen_m = (gate as f64 + 0.5) * radial.gate_m;
    assert!(
        (seen_m - cliff_m).abs() <= 1.5 * radial.gate_m,
        "{seen_m} vs {cliff_m}"
    );
    // The plateau's top rises out of the beam, so only noise can follow.
    let behind = &radial.gates_dbz[gate + 3..];
    let strongest = behind.iter().flatten().copied().fold(f32::MIN, f32::max);
    assert!(strongest < 20.0, "{strongest} dBZ behind the cliff");
}
