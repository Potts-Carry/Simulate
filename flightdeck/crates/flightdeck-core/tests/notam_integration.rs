//! Integration tests verifying `NotamCoordinator` drives 3D SVS alerts & cache persistence in `FlightDeckSession`.

use std::error::Error;

use flightdeck_core::gdl90::{Gdl90ParticipantReport, encode_participant_frame};
use flightdeck_core::{AirspaceAlertLevel, FlightDeckSession, PlanetaryReference};
use world::surveillance::AddressNamespace;

fn cape_tfr_envelope_json() -> String {
    serde_json::json!({
        "as_of_utc": "2026-12-19T08:50:00Z",
        "cursor_utc": "2026-12-19T08:50:00Z",
        "delta": false,
        "stale": false,
        "cache_age_s": 0,
        "source": "faa_nms",
        "sources": ["faa_nms"],
        "coverage": "complete",
        "upstream_status": "ok",
        "items": [{
            "nms_id": "NMS_ID_63491",
            "notam_id": "FDC 6/3491",
            "canonical_key": "fdc:6/3491",
            "accountability": "ZMA",
            "location": "ZMA",
            "classification": "FDC",
            "keyword": "TFR",
            "severity": "warning",
            "effective_start_utc": "2026-12-19T08:49:00Z",
            "effective_end_utc": "2026-12-19T12:16:00Z",
            "text": "SPACE OPERATIONS",
            "world_notice": {
                "tfr": {
                    "id": "FDC 6/3491",
                    "kind": "space_operations",
                    "lateral": {
                        "circle": {
                            "latitude_deg": 28.60,
                            "longitude_deg": -80.58,
                            "radius_m": 9260.0
                        }
                    },
                    "vertical": {
                        "floor": "surface",
                        "ceiling": { "flight_level": 180 }
                    },
                    "valid": { "from_unix_s": 1797670140, "until_unix_s": 1797682560 },
                    "cancelled": false
                }
            },
            "last_updated_utc": "2026-12-19T08:50:00Z"
        }],
        "tombstones": []
    })
    .to_string()
}

fn cape_tombstone_envelope_json() -> String {
    serde_json::json!({
        "as_of_utc": "2026-12-19T08:55:00Z",
        "cursor_utc": "2026-12-19T08:55:00Z",
        "delta": true,
        "stale": false,
        "cache_age_s": 0,
        "source": "faa_nms",
        "sources": ["faa_nms"],
        "coverage": "complete",
        "upstream_status": "ok",
        "items": [],
        "tombstones": [{
            "notam": {
                "nms_id": "NMS_ID_63491",
                "notam_id": "FDC 6/3491",
                "canonical_key": "fdc:6/3491",
                "accountability": "ZMA",
                "location": "ZMA",
                "classification": "FDC",
                "keyword": "TFR",
                "severity": "warning",
                "effective_start_utc": "2026-12-19T08:49:00Z",
                "cancelled": true,
                "last_updated_utc": "2026-12-19T08:55:00Z"
            },
            "cancelled_at_utc": "2026-12-19T08:55:00Z",
            "replaced_by": null
        }]
    })
    .to_string()
}

#[test]
fn live_nms_tfr_drives_3d_svs_penetration_and_tombstone_clears_it() -> Result<(), Box<dyn Error>> {
    let mut session = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    assert!(session.airspace().volumes().is_empty());

    let own = Gdl90ParticipantReport {
        namespace: AddressNamespace::Icao,
        address: 0xAA_1234,
        latitude_deg: 28.60,
        longitude_deg: -80.58,
        pressure_altitude_ft: Some(3_000),
        track_or_heading_deg: Some(90.0),
        horizontal_speed_kt: Some(120.0),
        vertical_speed_fpm: Some(0.0),
        airborne: true,
        nic: 9,
        nac_p: 9,
        emitter_category: None,
        callsign: Some("N123AB".to_owned()),
        traffic_alert: false,
    };
    session.ingest_gdl90_bytes(&encode_participant_frame(0x0A, &own), 1_000);
    assert_eq!(
        session.render_frame(1_050)?.airspace_alert.level,
        AirspaceAlertLevel::Clear
    );

    let now_s: i64 = 1_797_670_200;
    session.ingest_nms_json("faa_nms", "layers", &cape_tfr_envelope_json(), None, now_s)?;
    assert_eq!(
        session.render_frame(1_100)?.airspace_alert.level,
        AirspaceAlertLevel::RestrictedOrTfrPenetration
    );

    session.ingest_nms_json(
        "faa_nms",
        "layers",
        &cape_tombstone_envelope_json(),
        None,
        now_s + 300,
    )?;
    assert_eq!(
        session.render_frame(1_200)?.airspace_alert.level,
        AirspaceAlertLevel::Clear
    );
    Ok(())
}
