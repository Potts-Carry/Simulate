//! Unit tests for ingress duplicate/regression guards and display-layer kinematic smoothing.

use crate::connext::nmea::ConnextTrafficTarget;
use crate::gdl90::Gdl90ParticipantReport;
use crate::traffic::{SOURCE_MASK_PANEL, TrafficCoordinator};
use flightdeck_ownship::planet::PlanetaryReference;
use flightdeck_ownship::telemetry::OwnshipState;
use world::surveillance::{AddressNamespace, DeliveryPath};

fn earth_ownship() -> OwnshipState {
    OwnshipState {
        latitude_deg: Some(40.7000),
        longitude_deg: Some(-74.0200),
        gnss_altitude_m: Some(335.0),
        pressure_altitude_ft: Some(1_100.0),
        gnss_valid: true,
        ..OwnshipState::default()
    }
}

fn connext_target(lat: f64, lon: f64, gs_kt: f64, trk_deg: f64) -> ConnextTrafficTarget {
    ConnextTrafficTarget {
        address_type: 0,
        namespace: AddressNamespace::Icao,
        address: 0xA1B2C3,
        raw_id: 0xA1B2C3,
        callsign: Some("N123AB".to_owned()),
        latitude_deg: lat,
        longitude_deg: lon,
        pressure_altitude_ft: Some(1_100),
        ground_speed_kt: Some(gs_kt),
        vertical_speed_fpm: Some(0),
        track_true_deg: Some(trk_deg),
        airborne: true,
        emitter_category: None,
        traffic_alert: false,
    }
}

fn gdl90_target(lat: f64, lon: f64, gs_kt: f64, trk_deg: f64) -> Gdl90ParticipantReport {
    Gdl90ParticipantReport {
        namespace: AddressNamespace::Icao,
        address: 0xA1B2C3,
        latitude_deg: lat,
        longitude_deg: lon,
        pressure_altitude_ft: Some(1_100),
        track_or_heading_deg: Some(trk_deg),
        horizontal_speed_kt: Some(gs_kt),
        vertical_speed_fpm: Some(0.0),
        airborne: true,
        nic: 8,
        nac_p: 9,
        emitter_category: None,
        callsign: Some("N123AB".to_owned()),
        traffic_alert: false,
    }
}

#[test]
fn repeated_quantized_connext_positions_stay_monotonic() {
    let mut coord = TrafficCoordinator::new().expect("coord");
    let own = earth_ownship();
    let planet = PlanetaryReference::earth_wgs84_egm96();
    let base_lat = 40.7100;
    let base_lon = -74.0200;

    let mut prev_north_m: Option<f32> = None;
    for step in 0..10_u64 {
        let now_ms = 1_000 + step * 100;
        let t = connext_target(base_lat, base_lon, 100.0, 0.0);
        coord
            .ingest_connext_target(&t, DeliveryPath::InstalledAvionics, now_ms)
            .expect("ingest");
        let (list, _) = coord.snapshot(&own, &[], None, &planet, None, now_ms);
        assert_eq!(list.len(), 1);
        let Some(first) = list.first() else {
            panic!("missing target");
        };
        let [_, north_m, _] = first.offset_enu_m;
        if let Some(prev) = prev_north_m {
            assert!(
                north_m >= prev - 1e-4,
                "target snapped backward at step {step}: {prev} -> {north_m}"
            );
        }
        prev_north_m = Some(north_m);
    }
    assert!(
        prev_north_m.unwrap_or(0.0) > 1_100.0 + 30.0,
        "100 kt track must advance steadily over 0.9 s despite repeated quantized fixes"
    );
}

#[test]
fn panel_adsb_beats_delayed_gdl90_without_backward_jump() {
    let mut coord = TrafficCoordinator::new().expect("coord");
    let own = earth_ownship();
    let planet = PlanetaryReference::earth_wgs84_egm96();

    // Panel reports moving north at 120 kt (~61.7 m/s).
    let mut prev_north_m: Option<f32> = None;
    for step in 0..8_u64 {
        let now_ms = 2_000 + step * 250;
        let dt_s = (step * 250) as f64 * 1e-3;
        let panel_lat = 40.7100 + (dt_s * 61.733) / 111_320.0;
        coord
            .ingest_connext_target(
                &connext_target(panel_lat, -74.0200, 120.0, 0.0),
                DeliveryPath::InstalledAvionics,
                now_ms,
            )
            .expect("panel");

        // Stale delayed GDL-90 lags behind by 40 m.
        if step % 2 == 1 {
            let stale_lat = panel_lat - 40.0 / 111_320.0;
            coord
                .ingest_gdl90_target(&gdl90_target(stale_lat, -74.0200, 120.0, 0.0), now_ms)
                .expect("gdl90");
        }

        let (list, _) = coord.snapshot(&own, &[], None, &planet, None, now_ms);
        assert_eq!(list.len(), 1);
        let Some(first) = list.first() else {
            panic!("missing target");
        };
        assert_ne!(first.source_mask & SOURCE_MASK_PANEL, 0);
        let [_, north_m, _] = first.offset_enu_m;
        if let Some(prev) = prev_north_m {
            assert!(
                north_m >= prev - 1e-3,
                "delayed GDL-90 pulled track backward at step {step}: {prev} -> {north_m}"
            );
        }
        prev_north_m = Some(north_m);
    }
}

#[test]
fn jittery_1hz_adsb_smooths_monotonically_at_90hz() {
    let mut coord = TrafficCoordinator::new().expect("coord");
    let own = earth_ownship();
    let planet = PlanetaryReference::earth_wgs84_egm96();

    let mut prev_north_m: Option<f32> = None;
    let mut last_fix_ms = 0_u64;
    let start_ms = 5_000_u64;
    for frame in 0..270_u64 {
        let now_ms = start_ms + frame * 11;
        if frame == 0 || now_ms.saturating_sub(last_fix_ms) >= 1_000 {
            let elapsed_s = (now_ms - start_ms) as f64 * 1e-3;
            let jitter_m = if (frame / 90) % 2 == 0 { 3.5 } else { -3.5 };
            let lat = 40.7100 + (elapsed_s * 51.44 + jitter_m) / 111_320.0;
            coord
                .ingest_gdl90_target(&gdl90_target(lat, -74.0200, 100.0, 0.0), now_ms)
                .expect("adsb");
            last_fix_ms = now_ms;
        }
        let (list, _) = coord.snapshot(&own, &[], None, &planet, None, now_ms);
        assert_eq!(list.len(), 1);
        let Some(first) = list.first() else {
            panic!("missing target");
        };
        let [_, north_m, _] = first.offset_enu_m;
        if let Some(prev) = prev_north_m {
            assert!(
                north_m >= prev - 1e-3,
                "90 Hz display snapped backward at frame {frame}: {prev} -> {north_m}"
            );
        }
        prev_north_m = Some(north_m);
    }
}
