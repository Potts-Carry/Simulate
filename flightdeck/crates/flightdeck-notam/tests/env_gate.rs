//! Tests for compile-time staging/production gate, endpoint/RP ID policy, and test NOTAM filtering.

use flightdeck_notam::{
    BuildEnv, EndpointPolicyError, FAA_NMS, NotamCoordinator, active_build_env, is_staging_build,
    is_test_or_regression_notam, validate_endpoint_url_for_env, validate_rp_id_for_env,
};
use flightdeck_store::{CacheStore, CacheWriteBatch};
use serde_json::json;

const NOW_S: i64 = 1_797_670_140;

fn notam_item(id: &str, notam_id: &str, class: &str, text: &str) -> serde_json::Value {
    json!({
        "nms_id": id,
        "notam_id": notam_id,
        "accountability": "FDC",
        "location": "KORH",
        "classification": class,
        "keyword": "TFR",
        "severity": "warning",
        "effective_start_utc": "2026-12-19T08:00:00Z",
        "effective_end_utc": "2038-12-19T14:00:00Z",
        "text": text,
        "last_updated_utc": "2026-12-19T08:50:00Z"
    })
}

fn test_notam_envelope() -> String {
    json!({
        "as_of_utc": "2026-12-19T08:50:00Z",
        "cursor_utc": "2026-12-19T08:50:00Z",
        "delta": false,
        "stale": false,
        "cache_age_s": 0,
        "source": "faa_nms",
        "sources": ["faa_nms"],
        "coverage": "complete",
        "upstream_status": "ok",
        "items": [
            notam_item("test-1", "FDC 6/7006", "FDC", "MA..AIRSPACE FQT TFR002 EMAIL ZBW@REGRESSION.COM SFC-FL180"),
            notam_item("test-2", "FDC 6/9968", "FDC", "FQT TFR001 100NM EITHER SIDE OF KORH"),
            notam_item("test-3", "FDC 6/7107", "FDC", "REGRESSION 2 8 0 121212S1515155E"),
            notam_item("real-1", "!EWR 12/001", "DOM", "EWR NAV GPS TESTING 1500Z-2100Z"),
            notam_item("real-2", "!EWR 12/002", "DOM", "EWR NAV ILS TEST RWY 04R"),
        ]
    })
    .to_string()
}

#[test]
fn endpoint_and_rp_id_policy_enforces_production_isolation() {
    assert_eq!(
        validate_endpoint_url_for_env(BuildEnv::Production, "https://api.sokoly.systems"),
        Ok(())
    );
    assert_eq!(
        validate_endpoint_url_for_env(BuildEnv::Production, "https://auth.sokoly.systems/auth/v1/"),
        Ok(())
    );
    assert_eq!(
        validate_rp_id_for_env(BuildEnv::Production, "sokoly.systems"),
        Ok(())
    );

    for bad in [
        "https://api-test.sokoly.systems",
        "https://auth-staging.sokoly.systems/auth/v1/",
        "https://ffspelabs.leidos.com/ws",
        "https://api-staging.cgifederal-aim.com/nmsapi",
        "https://staging.sokoly.systems",
        "https://foo-test.sokoly.systems",
    ] {
        assert_eq!(
            validate_endpoint_url_for_env(BuildEnv::Production, bad),
            Err(EndpointPolicyError::StagingHostInProduction),
            "expected rejection for {bad}"
        );
    }

    assert_eq!(
        validate_endpoint_url_for_env(BuildEnv::Production, "http://api.sokoly.systems"),
        Err(EndpointPolicyError::InsecureScheme)
    );
    assert_eq!(
        validate_endpoint_url_for_env(BuildEnv::Production, "https://localhost:8443"),
        Err(EndpointPolicyError::LocalOrLoopbackHost)
    );
    assert_eq!(
        validate_endpoint_url_for_env(BuildEnv::Production, "https://127.0.0.1"),
        Err(EndpointPolicyError::LocalOrLoopbackHost)
    );
    assert_eq!(
        validate_endpoint_url_for_env(BuildEnv::Production, "https://ipad.local"),
        Err(EndpointPolicyError::LocalOrLoopbackHost)
    );

    assert_eq!(
        validate_rp_id_for_env(BuildEnv::Production, "auth-staging.sokoly.systems"),
        Err(EndpointPolicyError::StagingHostInProduction)
    );
    assert_eq!(
        validate_rp_id_for_env(BuildEnv::Production, "localhost"),
        Err(EndpointPolicyError::LocalOrLoopbackHost)
    );

    assert_eq!(
        validate_endpoint_url_for_env(BuildEnv::Staging, "https://api-test.sokoly.systems"),
        Ok(())
    );
    assert_eq!(
        validate_endpoint_url_for_env(BuildEnv::Staging, "http://127.0.0.1:8404"),
        Ok(())
    );
    assert_eq!(
        validate_endpoint_url_for_env(BuildEnv::Staging, "http://api-test.sokoly.systems"),
        Err(EndpointPolicyError::InsecureScheme)
    );
}

#[test]
fn test_notam_classifier_is_specific_to_fqt_and_regression_markers() {
    assert!(is_test_or_regression_notam(
        "FDC 6/7006",
        "FQT TFR002 EMAIL ZBW@REGRESSION.COM",
        ""
    ));
    assert!(is_test_or_regression_notam(
        "FDC 6/7107",
        "REGRESSION 2 8 0",
        ""
    ));
    assert!(!is_test_or_regression_notam(
        "!EWR 12/001",
        "GPS TESTING 1500Z-2100Z",
        ""
    ));
    assert!(!is_test_or_regression_notam(
        "!EWR 12/002",
        "ILS TEST RWY 04R",
        ""
    ));
}

#[test]
fn coordinator_ingest_and_cache_restore_gate_fqt_notams_by_build_env()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let db_path = dir.path().join("cache.redb");
    let store = CacheStore::open(&db_path)?;

    let mut coord = NotamCoordinator::new();
    let _ = coord.ingest_nms_json(FAA_NMS, "global", &test_notam_envelope(), None, NOW_S)?;
    let fused = coord.fused_map(NOW_S);

    if is_staging_build() {
        assert_eq!(active_build_env(), BuildEnv::Staging);
        assert_eq!(fused.len(), 5);
    } else {
        assert_eq!(active_build_env(), BuildEnv::Production);
        assert_eq!(fused.len(), 2);
        assert!(
            fused
                .values()
                .all(|n| n.text.contains("GPS TESTING") || n.text.contains("ILS TEST"))
        );
    }

    coord.flush_to_cache(&store)?;

    // Also seed a poisoned FQT entry directly in redb under a fresh key to confirm load_from_cache gates it.
    let poisoned = json!({
        "item": {
            "nms_id": "poisoned-1",
            "canonical_key": "FDC:6/8888",
            "notam_id": "FDC 6/8888",
            "accountability": "FDC",
            "location": "KORH",
            "classification": "FDC",
            "keyword": "TFR",
            "severity": "warning",
            "effective_start_utc": "2026-12-19T08:00:00Z",
            "effective_end_utc": "2038-12-19T14:00:00Z",
            "text": "MA..AIRSPACE FQT TFR009 EMAIL ZBW@REGRESSION.COM",
            "last_updated_utc": "2026-12-19T08:50:00Z"
        },
        "confirmed_utc_s": NOW_S
    });
    let mut batch = CacheWriteBatch::default();
    CacheStore::stage_notam_upsert(
        &mut batch,
        FAA_NMS,
        "FDC:6/8888",
        serde_json::to_vec(&poisoned)?,
    );
    store.apply_batch(&batch)?;

    let reloaded = NotamCoordinator::load_from_cache(&store, NOW_S)?;
    let expected_after_reload = if is_staging_build() {
        fused.len().saturating_add(1)
    } else {
        fused.len()
    };
    assert_eq!(reloaded.fused_map(NOW_S).len(), expected_after_reload);
    Ok(())
}
