#![allow(missing_docs)]

use flightdeck_core::{FlightDeckSession, PlanetaryReference};
use tempfile::TempDir;

type R = Result<(), Box<dyn std::error::Error>>;

const T0: i64 = 1_765_000_000;

fn sample_metar_json(obs_time: i64) -> String {
    format!(
        r#"[{{
            "icaoId": "KEWR",
            "obsTime": {obs_time},
            "lat": 40.6925,
            "lon": -74.1687,
            "temp": 14.0,
            "dewp": 6.0,
            "wdir": 270,
            "wspd": 12,
            "visib": "10+",
            "fltCat": "VFR",
            "rawOb": "KEWR 061051Z 27012KT 10SM FEW040 14/06 A3012"
        }}]"#
    )
}

#[test]
fn airmass_persists_in_cache_store_preserves_timestamp_and_prunes_after_ttl() -> R {
    let dir = TempDir::new()?;
    let db_path = dir.path().join("flightdeck-cache.redb");
    let metar_bytes = sample_metar_json(T0 - 120).into_bytes();

    {
        let mut s1 = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
        s1.open_cache_store(&db_path, T0, 1_000)?;
        let count = s1.ingest_awc_json("metar", &metar_bytes, T0, 1_000)?;
        assert_eq!(count, 1);
    }

    // Reopen 60s later: weather restores immediately with original ingestion timestamp `T0`.
    {
        let mut s2 = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
        s2.open_cache_store(&db_path, T0 + 60, 61_000)?;
        let sum: serde_json::Value = serde_json::from_str(&s2.airmass_summary_json())?;
        assert!(sum["product_count"].as_u64().unwrap_or(0) >= 1);
        assert_eq!(sum["last_updated_utc_s"].as_i64(), Some(T0));
        let stations = s2.airmass_stations_geojson(T0 + 60);
        assert!(stations.contains("KEWR"));
    }

    // Reopen past 90m METAR stale threshold (`5_400s`), still retained until 6h TTL.
    {
        let mut s3 = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
        s3.open_cache_store(&db_path, T0 + 5_600, 5_601_000)?;
        let stations = s3.airmass_stations_geojson(T0 + 5_600);
        assert!(stations.contains("KEWR"));
        assert!(stations.contains(r#""stale":true"#));
    }

    // Reopen past 6h TTL: expired cached weather row is evicted cleanly.
    {
        let mut s4 = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
        s4.open_cache_store(&db_path, T0 + 6 * 3600 + 10, 21_611_000)?;
        let sum: serde_json::Value = serde_json::from_str(&s4.airmass_summary_json())?;
        assert_eq!(sum["product_count"].as_u64(), Some(0));
    }

    Ok(())
}

/// Records as aviationweather.gov sends them.
const SIGMETS: &[u8] = include_bytes!("../../flightdeck-planning/fixtures/airsigmet.json");
const GAIRMETS: &[u8] = include_bytes!("../../flightdeck-planning/fixtures/gairmet.json");
/// 2026-12-23 11:00Z, inside the G-AIRMET snapshot valid at 12:00Z.
const DURING_SNAPSHOT: i64 = 1_798_023_600;
/// 2026-12-23 10:00Z, inside the SIGMETs.
const DURING_SIGMETS: i64 = 1_798_018_000;

fn advisory_labels(
    session: &FlightDeckSession,
    now: i64,
) -> Result<Vec<String>, serde_json::Error> {
    let drawn: serde_json::Value =
        serde_json::from_str(&session.airmass_advisories_geojson(now, 8.0, false, true, false))?;
    Ok(drawn
        .get("features")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|feature| feature.pointer("/properties/label")?.as_str())
        .map(str::to_owned)
        .collect())
}

#[test]
fn advisories_reach_the_map_as_the_service_sends_them() -> R {
    let mut session = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    assert_eq!(
        session.ingest_awc_json("sigmet", SIGMETS, DURING_SIGMETS, 1_000)?,
        2
    );
    let mut labels = advisory_labels(&session, DURING_SIGMETS)?;
    labels.sort();
    assert_eq!(labels, ["CONV SIGMET 14E", "CONV SIGMET 46C"]);

    let mut session = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    session.ingest_awc_json("airmet", GAIRMETS, DURING_SNAPSHOT, 1_000)?;
    let mut labels = advisory_labels(&session, DURING_SNAPSHOT)?;
    labels.sort();
    // The freezing level contour in the same response is not a hazard.
    assert_eq!(
        labels,
        [
            "G-AIRMET Icing 6C",
            "G-AIRMET Low-level wind shear 3W",
            "G-AIRMET Mountain obscuration 1E",
            "G-AIRMET Turbulence 2W",
        ]
    );
    Ok(())
}

#[test]
fn a_snapshot_for_another_time_stays_off_the_map() -> R {
    let mut session = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    let earlier = DURING_SNAPSHOT - 3 * 3_600;
    assert_eq!(
        session.ingest_awc_json("airmet", GAIRMETS, earlier, 1_000)?,
        0
    );
    Ok(())
}

#[test]
fn areas_with_the_same_tag_are_all_drawn() -> R {
    let mut twice: Vec<serde_json::Value> = serde_json::from_slice(GAIRMETS)?;
    twice.extend(twice.clone());
    let mut session = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    session.ingest_awc_json(
        "airmet",
        &serde_json::to_vec(&twice)?,
        DURING_SNAPSHOT,
        1_000,
    )?;
    let labels = advisory_labels(&session, DURING_SNAPSHOT)?;
    assert_eq!(labels.len(), 8);
    assert!(labels.contains(&"G-AIRMET Icing 6C (2)".to_owned()));
    Ok(())
}

#[test]
fn advisories_restored_from_the_cache_survive_the_next_download() -> R {
    // What a device that has been on for five days reports as its monotonic clock.
    const UPTIME_MS: u64 = 5 * 24 * 3_600_000;
    let dir = TempDir::new()?;
    let db_path = dir.path().join("flightdeck-cache.redb");
    let mut first = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    first.open_cache_store(&db_path, DURING_SNAPSHOT, UPTIME_MS)?;
    first.ingest_awc_json("airmet", GAIRMETS, DURING_SNAPSHOT, UPTIME_MS)?;
    drop(first);

    let later = DURING_SNAPSHOT + 300;
    let later_ms = UPTIME_MS + 300_000;
    let mut second = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    second.open_cache_store(&db_path, later, later_ms)?;
    assert_eq!(advisory_labels(&second, later)?.len(), 4);
    let metars = sample_metar_json(later - 120);
    second.ingest_awc_json("metar", metars.as_bytes(), later + 1, later_ms + 1_000)?;
    assert_eq!(advisory_labels(&second, later + 1)?.len(), 4);
    second.ingest_awc_json("airmet", GAIRMETS, later + 2, later_ms + 2_000)?;
    assert_eq!(advisory_labels(&second, later + 2)?.len(), 4);
    Ok(())
}

#[test]
fn every_cached_product_is_restored_whatever_was_received_first() -> R {
    let dir = TempDir::new()?;
    let db_path = dir.path().join("flightdeck-cache.redb");
    let mut first = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    first.open_cache_store(&db_path, DURING_SNAPSHOT, 1_000)?;
    let metars = sample_metar_json(DURING_SNAPSHOT - 120);
    first.ingest_awc_json("metar", metars.as_bytes(), DURING_SNAPSHOT, 1_000)?;
    first.ingest_awc_json("airmet", GAIRMETS, DURING_SNAPSHOT + 60, 61_000)?;
    drop(first);

    let later = DURING_SNAPSHOT + 120;
    let mut second = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    second.open_cache_store(&db_path, later, 121_000)?;
    assert_eq!(advisory_labels(&second, later)?.len(), 4);
    assert!(second.airmass_stations_geojson(later).contains("KEWR"));
    Ok(())
}
