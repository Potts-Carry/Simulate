use super::*;
use flightdeck_ownship::planet::PlanetaryReference;
use flightdeck_planning::assessment::{Severity, Subject};
use flightdeck_planning::cruising::FlightRules;

/// 2026-12-23 14:00Z.
const NOW: i64 = 1_798_034_400;

mod charted;

fn plan() -> PlanInput {
    serde_json::from_str(&format!(
        r#"{{"fixes":[
            {{"ident":"KEWR","latitudeDeg":40.6925,"longitudeDeg":-74.1687}},
            {{"ident":"N51","latitudeDeg":40.5829,"longitudeDeg":-74.7366}}],
        "departureElevationFt":17,"destinationElevationFt":195,"cruiseAltitudeFt":2500,
        "ceilingFt":12000,"departureUnix":{NOW},"nowUnix":{NOW},"rules":"vfr",
        "cruiseTasKt":120,"cruiseBurnGph":9,"corridorWidthNm":8}}"#
    ))
    .unwrap()
}

fn session() -> FlightDeckSession {
    FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96()).unwrap()
}

/// A 5 NM restriction around the middle of the route, in effect from 15:30Z to 17:30Z.
fn restriction() -> String {
    serde_json::json!({
        "as_of_utc": "2026-12-23T14:00:00Z", "cursor_utc": "2026-12-23T14:00:00Z",
        "delta": false, "stale": false, "cache_age_s": 0, "source": "faa_nms",
        "sources": ["faa_nms"], "coverage": "complete", "upstream_status": "ok",
        "items": [{
            "nms_id": "NMS_ID_70001", "notam_id": "FDC 6/7001", "canonical_key": "fdc:6/7001",
            "accountability": "ZNY", "location": "ZNY", "classification": "FDC",
            "keyword": "TFR", "severity": "warning",
            "effective_start_utc": "2026-12-23T15:30:00Z",
            "effective_end_utc": "2026-12-23T17:30:00Z",
            "text": "VIP MOVEMENT",
            "geometry": {
                "type": "Point", "coordinates": [-74.45, 40.64], "circle_m": 9260.0
            },
            "lower_ft": 0, "upper_ft": 18000,
            "world_notice": { "tfr": {
                "id": "FDC 6/7001", "kind": "vip",
                "lateral": { "circle": {
                    "latitude_deg": 40.64, "longitude_deg": -74.45, "radius_m": 9260.0
                } },
                "vertical": { "floor": "surface", "ceiling": { "flight_level": 180 } },
                "valid": { "from_unix_s": NOW + 5_400, "until_unix_s": NOW + 12_600 },
                "cancelled": false
            } },
            "last_updated_utc": "2026-12-23T14:00:00Z"
        }],
        "tombstones": []
    })
    .to_string()
}

#[test]
fn a_plan_is_evaluated_without_any_download() {
    let evaluation = session().planning_snapshot().evaluate(&plan()).unwrap();
    assert!((evaluation.log.distance_nm - 26.7).abs() < 0.5);
    assert!(evaluation.profile.airspace.airspaces.is_empty());
    assert!(!evaluation.profile.airspace.airspace_charted);
}

#[test]
fn weather_handed_over_reaches_the_evaluation() {
    let mut session = session();
    let metar = br#"[{"icaoId":"KEWR","obsTime":1798034000,"lat":40.683,"lon":-74.169,"temp":3,
        "dewp":-4,"wdir":310,"wspd":14,"visib":"10+","altim":1019.0,
        "rawOb":"METAR KEWR 231353Z 31014KT 10SM BKN040","clouds":[{"cover":"BKN","base":4000}]}]"#;
    let read = session
        .ingest_planning(PlanningProduct::Observations, metar)
        .unwrap();
    assert_eq!(read, 1);
    let evaluation = session.planning_snapshot().evaluate(&plan()).unwrap();
    assert_eq!(evaluation.departure.observed.unwrap().station, "KEWR");
    assert!(
        session
            .ingest_planning(PlanningProduct::WindsAloft, b"<html>")
            .is_err()
    );
}

/// The session is needed all the time, for the screen and for position reports. A plan is evaluated
/// beside it, on another thread, against what was there when the evaluation began.
#[test]
fn a_plan_is_evaluated_beside_the_session() {
    let mut session = session();
    let before = session.planning_snapshot();
    session
        .ingest_nms_json("faa_nms", "ZNY", &restriction(), None, NOW)
        .unwrap();
    let after = session.planning_snapshot();
    let is_restricted = |snapshot: PlanningSnapshot| {
        let input = PlanInput {
            departure_unix: NOW + 7_200,
            ..plan()
        };
        std::thread::spawn(move || {
            let evaluation = snapshot.evaluate(&input).unwrap();
            evaluation.findings.iter().any(|finding| {
                finding.subject == Subject::Airspace && finding.severity == Severity::Stop
            })
        })
    };
    let (before, after) = (is_restricted(before), is_restricted(after));
    drop(session);
    assert!(!before.join().unwrap());
    assert!(after.join().unwrap());
}

#[test]
fn a_restriction_is_judged_at_the_time_of_passage() {
    let mut session = session();
    session
        .ingest_nms_json("faa_nms", "ZNY", &restriction(), None, NOW)
        .unwrap();
    let severity = |departure_unix: i64| {
        let input = PlanInput {
            departure_unix,
            ..plan()
        };
        let evaluation = session.planning_snapshot().evaluate(&input).unwrap();
        evaluation
            .findings
            .iter()
            .find(|finding| finding.subject == Subject::Airspace)
            .map(|finding| finding.severity)
    };
    assert_ne!(severity(NOW), Some(Severity::Stop));
    assert_eq!(severity(NOW + 7_200), Some(Severity::Stop));
    assert_ne!(severity(NOW + 14_400), Some(Severity::Stop));
}

#[test]
fn a_restriction_over_a_spot_is_graded_by_the_time() {
    let severity = |payload: &str| {
        let mut session = session();
        session
            .ingest_nms_json("faa_nms", "ZNY", payload, None, NOW)
            .unwrap();
        session
            .spot_airspace(NOW + 7_200, (40.62, -74.45), FlightRules::Vfr)
            .map(|airspace| airspace.severity)
    };
    let two_hours_old = restriction();
    let fresh = two_hours_old.replace("2026-12-23T14:00:00Z", "2026-12-23T16:00:00Z");
    assert_eq!(severity(&fresh), Some(Severity::Stop));
    // It may have been changed or cancelled since.
    assert_eq!(severity(&two_hours_old), Some(Severity::Caution));
}

#[test]
fn a_spot_beside_every_restriction_has_nothing_to_act_on() {
    let mut session = session();
    session
        .ingest_nms_json("faa_nms", "ZNY", &restriction(), None, NOW)
        .unwrap();
    let spot = session.spot_airspace(NOW, (41.5, -74.45), FlightRules::Vfr);
    assert_eq!(spot, None);
}
