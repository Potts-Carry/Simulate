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
        s1.open_cache_store(&db_path, T0)?;
        let count = s1.ingest_awc_json("metar", &metar_bytes, T0, 1_000)?;
        assert_eq!(count, 1);
    }

    // Reopen 60s later: weather restores immediately with original ingestion timestamp `T0`.
    {
        let mut s2 = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
        s2.open_cache_store(&db_path, T0 + 60)?;
        let sum: serde_json::Value = serde_json::from_str(&s2.airmass_summary_json())?;
        assert!(sum["product_count"].as_u64().unwrap_or(0) >= 1);
        assert_eq!(sum["last_updated_utc_s"].as_i64(), Some(T0));
        let stations = s2.airmass_stations_geojson(T0 + 60);
        assert!(stations.contains("KEWR"));
    }

    // Reopen past 90m METAR stale threshold (`5_400s`), still retained until 6h TTL.
    {
        let mut s3 = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
        s3.open_cache_store(&db_path, T0 + 5_600)?;
        let stations = s3.airmass_stations_geojson(T0 + 5_600);
        assert!(stations.contains("KEWR"));
        assert!(stations.contains(r#""stale":true"#));
    }

    // Reopen past 6h TTL: expired cached weather row is evicted cleanly.
    {
        let mut s4 = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
        s4.open_cache_store(&db_path, T0 + 6 * 3600 + 10)?;
        let sum: serde_json::Value = serde_json::from_str(&s4.airmass_summary_json())?;
        assert_eq!(sum["product_count"].as_u64(), Some(0));
    }

    Ok(())
}
