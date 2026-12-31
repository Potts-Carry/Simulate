//! Keep aircraft pressure, GPS height, and cabin observations separate.
use flightdeck_core::{
    DeviceGnssSample, OwnshipSensorFusion, OwnshipState, PlanetaryReference, TelemetryGroup,
    TelemetrySourceMode, build_aircraft_state,
};
use indicate_instrument_state::AltitudeClass;
use world_core::DecimalYear;

fn fix() -> OwnshipState {
    let mut own = OwnshipState {
        latitude_deg: Some(0.),
        longitude_deg: Some(0.),
        gnss_valid: true,
        ..Default::default()
    };
    own.clock.mark(TelemetryGroup::Position, 1000);
    own.set_geometric_altitude(Some(1000.), 1000);
    own
}

fn sample(fusion: &mut OwnshipSensorFusion, altitude: f64, time: u64) {
    fusion.ingest_device_gnss(
        DeviceGnssSample {
            latitude_deg: 0.,
            longitude_deg: 0.,
            gnss_altitude_m: altitude,
            pressure_altitude_ft: Some(6000.),
            vertical_speed_fpm: Some(-1500.),
            ground_speed_kt: None,
            ground_track_true_deg: None,
        },
        DecimalYear(2026.),
        &PlanetaryReference::earth_wgs84_egm96(),
        time,
    );
}

fn resolve(fusion: &mut OwnshipSensorFusion, own: &OwnshipState, time: u64) -> OwnshipState {
    fusion.resolve_ownship(
        own,
        TelemetrySourceMode::ConnextLive,
        DecimalYear(2026.),
        &PlanetaryReference::earth_wgs84_egm96(),
        time,
    )
}

#[test]
fn cabin_does_not_feed_external_or_device_fallback() {
    let mut fusion = OwnshipSensorFusion::new();
    fusion.set_allow_device_gnss_fallback(true);
    sample(&mut fusion, 500., 1000);
    let ext = resolve(&mut fusion, &fix(), 1000);
    assert_eq!(
        (ext.pressure_altitude_ft, ext.vertical_speed_fpm),
        (None, None)
    );
    let dev = resolve(&mut fusion, &OwnshipState::default(), 1000);
    assert_eq!(
        (dev.pressure_altitude_ft, dev.vertical_speed_fpm),
        (None, None)
    );
    sample(&mut fusion, 503.048, 2000);
    let dev = resolve(&mut fusion, &OwnshipState::default(), 2000);
    assert!((dev.vertical_speed_fpm.unwrap_or_default() - 600.).abs() < 1.);
}

#[test]
fn vsi_uses_only_successive_gps_samples() {
    let planet = PlanetaryReference::earth_wgs84_egm96();
    let mut fusion = OwnshipSensorFusion::new();
    let mut own = fix();
    own.pressure_altitude_ft = Some(4000.);
    own.clock.mark(TelemetryGroup::PressureAltitude, 1000);
    fusion.observe_external_kinematics(&own, &planet, 1000);
    sample(&mut fusion, 500., 1400);
    fusion.observe_external_kinematics(&own, &planet, 1900);
    own.set_geometric_altitude(Some(1003.048), 2000);
    fusion.observe_external_kinematics(&own, &planet, 2000);
    let out = resolve(&mut fusion, &own, 2000);
    assert!((out.vertical_speed_fpm.unwrap_or_default() - 600.).abs() < 1.);
}

#[test]
fn tape_switches_with_hysteresis_and_position_keeps_gps() -> Result<(), &'static str> {
    use AltitudeClass::{GeometricMsl, Pressure};
    let planet = PlanetaryReference::earth_wgs84_egm96();
    let mut fusion = OwnshipSensorFusion::new();
    let mut own = fix();
    for (ft, class) in [
        (17999., GeometricMsl),
        (18000., Pressure),
        (17950., Pressure),
        (17850., Pressure),
        (17799., GeometricMsl),
    ] {
        own.pressure_altitude_ft = Some(ft);
        own.clock.mark(TelemetryGroup::PressureAltitude, 1000);
        let out = resolve(&mut fusion, &own, 1000);
        let state = build_aircraft_state(&out, 1000, &planet, false);
        assert_eq!(state.altitude.reference_class, class);
        assert_eq!(
            state.kinematics.data.ok_or("kinematics")?.pos_ned_m.last(),
            Some(&-1000.)
        );
    }
    Ok(())
}

#[test]
fn pressure_only_is_std_without_geometric_position() {
    let mut own = fix();
    own.pressure_altitude_ft = Some(3500.);
    own.gnss_altitude_m = None;
    let state = build_aircraft_state(&own, 1000, &PlanetaryReference::earth_wgs84_egm96(), false);
    assert_eq!(state.altitude.reference_class, AltitudeClass::Pressure);
    assert!(!state.valid.position);
    assert_eq!(own.camera_height_m(), None);
}

#[test]
fn traffic_needs_a_pressure_pair_for_a_relative_tag() -> Result<(), Box<dyn std::error::Error>> {
    use flightdeck_core::{Gdl90ParticipantReport, TrafficCoordinator};
    let mut traffic = TrafficCoordinator::new()?;
    let mut own = fix();
    own.ground_vector_valid = true;
    own.ground_speed_kt = Some(110.);
    own.ground_track_true_deg = Some(90.);
    own.pressure_altitude_ft = Some(4000.);
    let target = Gdl90ParticipantReport {
        namespace: world::surveillance::AddressNamespace::Icao,
        address: 0xAB_CDEF,
        latitude_deg: 0.01,
        longitude_deg: 0.02,
        pressure_altitude_ft: Some(4500),
        track_or_heading_deg: Some(90.),
        horizontal_speed_kt: Some(110.),
        vertical_speed_fpm: None,
        airborne: true,
        nic: 10,
        nac_p: 10,
        emitter_category: None,
        callsign: None,
        traffic_alert: false,
    };
    traffic.ingest_gdl90_target(&target, 1000)?;
    let planet = PlanetaryReference::earth_wgs84_egm96();
    let (paired, _) = traffic.snapshot(&own, &[], None, &planet, None, 1000);
    assert_eq!(paired.first().ok_or("traffic")?.altitude_tag, "+05");
    own.pressure_altitude_ft = None;
    let (unpaired, _) = traffic.snapshot(&own, &[], None, &planet, None, 1010);
    assert_eq!(unpaired.first().ok_or("traffic")?.altitude_tag, "045");
    Ok(())
}

#[test]
fn device_only_turn_still_drives_kinematic_bank() {
    let mut fusion = OwnshipSensorFusion::new();
    let planet = PlanetaryReference::earth_wgs84_egm96();
    for (time, track) in [(1000, 0.), (2000, 8.)] {
        fusion.ingest_device_gnss(
            DeviceGnssSample {
                latitude_deg: 0.,
                longitude_deg: 0.,
                gnss_altitude_m: 1000.,
                pressure_altitude_ft: None,
                vertical_speed_fpm: None,
                ground_speed_kt: Some(120.),
                ground_track_true_deg: Some(track),
            },
            DecimalYear(2026.),
            &planet,
            time,
        );
    }
    let dev = resolve(&mut fusion, &OwnshipState::default(), 2000);
    assert!(dev.roll_deg.is_some_and(|angle| angle > 5.));
}
