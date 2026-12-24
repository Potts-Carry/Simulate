use sim_atmosphere::GeoidStandardAtmosphere;
use sim_core::ControlInputs;
use sim_geo::{Geodetic, LocalFrame, UtcTime, ecef_to_geodetic};
use sim_rf::{Emitter, RadarSurface, SurfaceKind, SurfacePatch};
use sim_scenario::SimTimeScale;
use sim_scenery::SceneryError;

use super::*;
use crate::flight::Jammer;
use crate::flight::radio_sets::platform;
use crate::weather_rig::{StartupSpawnOverride, StartupVehicle, WeatherShowcaseCase};
use crate::world_surface::WorldSurfaceHandle;

const FRAMES_PER_S: f64 = 30.0;

fn airborne(vehicle: StartupVehicle) -> Flight {
    let mut flight = Flight::with_surface(WorldSurfaceHandle::new()).expect("flight");
    let mut cfg = WeatherShowcaseCase::HurricanePenetration.config();
    cfg.vehicle = Some(vehicle);
    cfg.spawn = Some(StartupSpawnOverride::Airborne {
        spawn: Geodetic::from_degrees(39.3, -75.5, 900.0),
        heading_rad: 0.3,
        field_elev_m: 0.0,
    });
    flight
        .apply_startup_weather_at(&cfg, 1_780_000_000.0)
        .expect("weather");
    flight
}

fn fly(flight: &mut Flight, seconds: f64) {
    for _ in 0..(seconds * FRAMES_PER_S).round() as u32 {
        let controls = ControlInputs {
            throttle: 0.7,
            ..ControlInputs::default()
        };
        flight
            .advance_by(1.0 / FRAMES_PER_S, controls, SimTimeScale::RealTime)
            .expect("frame");
    }
}

/// How far the position the aircraft believes in is from the true one, over the ground.
fn astray_m(flight: &Flight) -> f64 {
    let ned = |state: &VehicleState| {
        let frame = LocalFrame::at(&ecef_to_geodetic(state.position_ecef));
        let away = flight.estimated_vehicle_state().position_ecef - state.position_ecef;
        frame.ecef_to_ned_vector(away)
    };
    ned(&flight.vehicle_state()).truncate().length()
}

#[test]
fn with_nothing_on_the_air_the_errors_are_those_of_the_sensors() {
    let mut flight = airborne(StartupVehicle::C172s);
    fly(&mut flight, 5.0);
    assert_eq!(flight.position_basis(), Some(PositionBasis::Satellites));
    assert_eq!(flight.sensor_errors(false), Some(flight.sensors.current()));
}

#[test]
fn a_cessna_that_loses_the_satellites_reckons_on_until_they_are_back() {
    let mut flight = airborne(StartupVehicle::C172s);
    fly(&mut flight, 2.0);
    flight.set_jammer(Jammer::Regional);
    fly(&mut flight, 60.0);
    assert_eq!(flight.position_basis(), Some(PositionBasis::DeadReckoning));
    let strayed_m = astray_m(&flight);
    assert!((0.5..300.0).contains(&strayed_m), "{strayed_m:.1} m");

    flight.set_jammer(Jammer::None);
    fly(&mut flight, 15.0);
    assert_eq!(flight.position_basis(), Some(PositionBasis::Satellites));
    let back_m = astray_m(&flight);
    assert!(back_m < 10.0, "{back_m:.1} m");
}

#[test]
fn the_orion_goes_on_by_its_inertial_set() {
    let mut flight = airborne(StartupVehicle::Wp3d);
    fly(&mut flight, 1.0);
    flight.set_jammer(Jammer::Regional);
    fly(&mut flight, 60.0);
    assert_eq!(flight.position_basis(), Some(PositionBasis::Inertial));
    let quiet = flight.sensors.current();
    let errors = flight.sensor_errors(false).expect("sensors");
    let drifted_m = (errors.position_ned_m - quiet.position_ned_m).length();
    // One nautical mile an hour, for the minute less what the receiver held out.
    assert!((15.0..32.0).contains(&drifted_m), "{drifted_m:.1} m");
    assert_eq!(errors.position_ned_m.z, quiet.position_ned_m.z);
}

#[test]
fn a_rewind_takes_the_reckoning_back() {
    let mut flight = airborne(StartupVehicle::C172s);
    fly(&mut flight, 3.0);
    flight.set_jammer(Jammer::Regional);
    fly(&mut flight, 20.0);
    let live = flight.radio.position.clone();
    assert!(flight.scrub_by_seconds(-5.0).expect("scrub"));
    assert!(flight.radio.position != live);
    assert!(flight.scrub_to_live().expect("return"));
    assert_eq!(flight.radio.position, live);
}

struct Sea;

impl RadarSurface for Sea {
    fn patch(&self, _: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        Ok(Some(SurfacePatch {
            height_m: 0.0,
            kind: SurfaceKind::Water,
        }))
    }
}

/// Flies level to the north at 50 m/s for `looks` fixes from the `first` on, with the air
/// moving east at `wind_m_s`.
fn north(fix: &mut PositionFix, first: u32, looks: u32, wind_m_s: f64, emitters: &[Emitter]) {
    let start = Geodetic::from_degrees(39.3, -75.5, 900.0);
    let along = sim_rf::GroundTrack::from_bearing(&start, 0.0);
    for look in first..first + looks {
        let at_s = f64::from(look) / 5.0;
        let here = Geodetic {
            height_m: 900.0,
            ..along.point(50.0 * at_s, 0.0)
        };
        let mut state = VehicleState::level_flight(&here, 0.0, 50.0);
        state.velocity_ecef += LocalFrame::at(&here).ned_to_ecef() * DVec3::Y * wind_m_s;
        let since = FIX_PERIOD.ticks_u128() * u128::from(look);
        let at = SimInstant::START.advanced(TickSpan::from_ticks_u128(since));
        let scene = RfScene {
            air: &GeoidStandardAtmosphere::with_wind(DVec3::Y * wind_m_s),
            surface: &Sea,
            emitters,
            utc: UtcTime::from_unix_seconds(1_780_000_000.0 + at_s),
        };
        fix.advance(&platform(at, &state), &state, scene)
            .expect("radio");
    }
}

#[test]
fn reckoning_strays_by_as_much_as_the_wind_has_changed() {
    let jammer = Emitter {
        antenna: sim_rf::Antenna::Aloft(Geodetic::from_degrees(39.4, -75.5, 900.0)),
        band: sim_rf::Band {
            center_hz: 1_575.42e6,
            width_hz: 20.0e6,
        },
        radiated_dbm: 60.0,
    };
    let mut fix = PositionFix::new(Fallback::Reckoning);
    north(&mut fix, 0, 50, 8.0, &[]);
    assert_eq!(fix.basis(), PositionBasis::Satellites);
    // In the same wind the last fix is as good as a new one.
    north(&mut fix, 50, 50, 8.0, &[jammer]);
    assert_eq!(fix.basis(), PositionBasis::DeadReckoning);
    let same = fix.drift.expect("no fix").offset_m;
    assert!(same.length() < 0.2, "{same}");
    // Ten seconds with 3 m/s more of it from the west carry the aircraft 30 m east unnoticed.
    north(&mut fix, 100, 51, 11.0, &[jammer]);
    let strayed = fix.drift.expect("no fix").offset_m;
    assert!((strayed.y + 30.0).abs() < 1.0, "{strayed}");
    assert!(strayed.x.abs() < 1.0, "{strayed}");
}
