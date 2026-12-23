use super::*;
use crate::assessment::{Severity, Subject};

const GFS: &[u8] = include_bytes!("../../fixtures/gfs_0p25_2026122300_f012_nyc.grib2");
const METAR: &[u8] = include_bytes!("../../fixtures/metar.json");
const TAF: &[u8] = include_bytes!("../../fixtures/taf.json");
const GAIRMET: &[u8] = include_bytes!("../../fixtures/gairmet.json");
/// 2026-12-23 09:15Z.
const NOW: i64 = 1_798_017_300;
/// 12:20Z, 07:20 in New Jersey, just after sunrise.
const DEPARTURE: i64 = 1_798_028_400;

fn fix(ident: &str, latitude_deg: f64, longitude_deg: f64) -> RouteFix {
    RouteFix {
        ident: ident.to_owned(),
        latitude_deg,
        longitude_deg,
    }
}

fn uncharted() -> CorridorAirspace {
    CorridorAirspace::default()
}

fn newark_to_solberg() -> PlanInput {
    PlanInput {
        fixes: vec![
            fix("KEWR", 40.6925, -74.1687),
            fix("N51", 40.5829, -74.7366),
        ],
        departure_elevation_ft: 17.0,
        destination_elevation_ft: 195.0,
        cruise_altitude_ft: 2_500.0,
        ceiling_ft: 12_000.0,
        departure_unix: DEPARTURE,
        now_unix: NOW,
        rules: FlightRules::Vfr,
        cruise_tas_kt: 120.0,
        cruise_burn_gph: 9.0,
        fuel_on_board_gal: Some(40.0),
        alternate: None,
        corridor_width_nm: 8.0,
        terrain: (0..=27)
            .map(|nm| TerrainSample {
                distance_nm: f64::from(nm),
                elevation_ft: 200.0,
                corridor_ft: 400.0,
            })
            .collect(),
    }
}

fn loaded() -> PlanningDesk {
    let mut desk = PlanningDesk::default();
    desk.ingest_aloft(GFS).unwrap();
    assert_eq!(desk.ingest_observations(METAR).unwrap(), 3);
    assert_eq!(desk.ingest_forecasts(TAF).unwrap(), 1);
    assert!(desk.ingest_gairmets(GAIRMET).unwrap() >= 3);
    desk.ingest_sigmets(b"[]").unwrap();
    desk
}

fn finding(evaluation: &Evaluation, subject: Subject) -> &Finding {
    evaluation
        .findings
        .iter()
        .find(|f| f.subject == subject)
        .unwrap_or_else(|| panic!("no {subject:?} in {:#?}", evaluation.findings))
}

#[test]
fn a_whole_plan_is_evaluated_from_live_products() {
    let evaluation = loaded()
        .evaluate(&newark_to_solberg(), |_, _| uncharted())
        .unwrap();
    assert_eq!(
        evaluation.departure.observed.as_ref().unwrap().station,
        "KEWR"
    );
    assert_eq!(
        evaluation.destination.observed.as_ref().unwrap().station,
        "KMMU"
    );
    assert_eq!(
        finding(&evaluation, Subject::Fuel).severity,
        Severity::Clear
    );
    assert_eq!(
        finding(&evaluation, Subject::Terrain).severity,
        Severity::Clear
    );
    assert_eq!(
        finding(&evaluation, Subject::Daylight).title,
        "Lands in daylight"
    );
    assert!(!evaluation.profile.air.is_empty());
    assert!(!evaluation.profile.freezing_level.is_empty());
    // Wind shear below 2,000 ft over New Jersey is met in the climb.
    assert_eq!(
        finding(&evaluation, Subject::Advisory).title,
        "Low-level wind shear"
    );
}

#[test]
fn an_empty_desk_says_what_is_missing_instead_of_all_clear() {
    let mut input = newark_to_solberg();
    input.fuel_on_board_gal = None;
    input.terrain.clear();
    let evaluation = PlanningDesk::default()
        .evaluate(&input, |_, _| uncharted())
        .unwrap();
    for subject in [
        Subject::Fuel,
        Subject::DepartureWeather,
        Subject::DestinationWeather,
        Subject::Terrain,
        Subject::Winds,
        Subject::Advisory,
    ] {
        assert_eq!(
            finding(&evaluation, subject).severity,
            Severity::Caution,
            "{subject:?}"
        );
    }
}

#[test]
fn findings_are_ordered_by_seriousness() {
    let mut input = newark_to_solberg();
    input.fuel_on_board_gal = Some(5.0);
    let evaluation = loaded().evaluate(&input, |_, _| uncharted()).unwrap();
    assert_eq!(evaluation.findings[0].subject, Subject::Fuel);
    assert_eq!(evaluation.findings[0].severity, Severity::Stop);
    assert!(evaluation.findings.is_sorted_by_key(|f| f.severity));
}

#[test]
fn the_reserve_is_forty_five_minutes_when_the_flight_touches_the_night() {
    let mut input = newark_to_solberg();
    let day = loaded().evaluate(&input, |_, _| uncharted()).unwrap();
    assert_eq!(day.log.fuel.reserve_min, 30.0);
    // 11:20Z is 06:20 local, before civil twilight begins at 06:47.
    input.departure_unix -= 3_600;
    let night = loaded().evaluate(&input, |_, _| uncharted()).unwrap();
    assert_eq!(night.log.fuel.reserve_min, 45.0);
    input.rules = FlightRules::Ifr;
    let ifr = loaded().evaluate(&input, |_, _| uncharted()).unwrap();
    assert_eq!(ifr.log.fuel.reserve_citation, "14 CFR 91.167");
}

#[test]
fn an_ifr_plan_needs_an_alternate_when_the_forecast_is_low_near_the_arrival() {
    let mut input = newark_to_solberg();
    input.rules = FlightRules::Ifr;
    // The forecast is BKN040 and then BKN030 around 13Z.
    let good = loaded().evaluate(&input, |_, _| uncharted()).unwrap();
    assert!(
        good.findings
            .iter()
            .all(|f| f.subject != Subject::Alternate)
    );
    // BKN015 from 24 December 00Z, and the hour before the arrival counts too.
    input.departure_unix = NOW + 14 * 3_600;
    let low = loaded().evaluate(&input, |_, _| uncharted()).unwrap();
    assert_eq!(finding(&low, Subject::Alternate).severity, Severity::Stop);
    input.alternate = Some(fix("KABE", 40.6521, -75.4408));
    let planned = loaded().evaluate(&input, |_, _| uncharted()).unwrap();
    assert!(
        planned
            .findings
            .iter()
            .all(|f| f.subject != Subject::Alternate)
    );
    assert!(planned.log.fuel.alternate_gal.unwrap() > 0.0);
}

#[test]
fn altitude_options_follow_the_rules_and_stop_at_the_highest_one_reached() {
    let mut input = newark_to_solberg();
    input.fixes.push(fix("KABE", 40.6521, -75.4408));
    let evaluation = loaded().evaluate(&input, |_, _| uncharted()).unwrap();
    let altitudes: Vec<f64> = evaluation.altitudes.iter().map(|o| o.altitude_ft).collect();
    // Westbound VFR.
    assert!(altitudes.contains(&4_500.0), "{altitudes:?}");
    assert!(!altitudes.contains(&5_500.0), "{altitudes:?}");
    assert!(evaluation.altitudes.iter().all(|option| option.reached));
}

#[test]
fn an_older_report_does_not_replace_a_newer_one() {
    let mut desk = loaded();
    let stale = br#"[{"icaoId":"KEWR","obsTime":1798000000,"lat":40.68,"lon":-74.17,
        "rawOb":"METAR KEWR OLD","visib":0.25,"clouds":[{"cover":"OVC","base":100}]}]"#;
    desk.ingest_observations(stale).unwrap();
    let evaluation = desk
        .evaluate(&newark_to_solberg(), |_, _| uncharted())
        .unwrap();
    let observed = evaluation.departure.observed.unwrap();
    assert!(observed.raw.contains("230851Z"), "{}", observed.raw);
}

#[test]
fn a_snapshot_replaces_only_the_same_valid_time() {
    let mut desk = loaded();
    let held = desk.gairmets.clone();
    desk.ingest_gairmets(GAIRMET).unwrap();
    assert_eq!(desk.gairmets, held);
    let earlier = br#"[{"tag":"1S","hazard":"IFR","geom":"AREA","product":"SIERRA",
        "validTime":"2026-12-23T09:00:00.000Z",
        "coords":[{"lat":"40","lon":"-75"},{"lat":"41","lon":"-75"},{"lat":"41","lon":"-74"}]}]"#;
    desk.ingest_gairmets(earlier).unwrap();
    assert_eq!(desk.gairmets.len(), 2);
}

#[test]
fn bad_bytes_leave_what_was_held() {
    let mut desk = loaded();
    let before = desk.clone();
    assert!(desk.ingest_aloft(b"<html>").is_err());
    assert!(desk.ingest_sigmets(b"<html>").is_err());
    assert!(desk.ingest_gairmets(b"<html>").is_err());
    assert_eq!(desk, before);
}

#[test]
fn a_flight_without_a_snapshot_for_its_time_is_not_called_free_of_advisories() {
    let advisory = |hours_later: i64| {
        let mut input = newark_to_solberg();
        input.departure_unix += hours_later * 3_600;
        let evaluation = loaded().evaluate(&input, |_, _| uncharted()).unwrap();
        let finding = finding(&evaluation, Subject::Advisory).clone();
        (evaluation.advisory_coverage, finding.severity)
    };
    // Issued, but only the noon snapshot was received.
    assert_eq!(
        advisory(6),
        (AdvisoryCoverage::MissingGairmets, Severity::Caution)
    );
    assert_eq!(
        advisory(24),
        (AdvisoryCoverage::NotIssuedYet, Severity::Note)
    );
}

#[test]
fn an_older_issue_does_not_replace_a_newer_one_for_the_same_time() {
    let snapshot = |issued: i64, tag: &str| {
        format!(
            r#"[{{"tag":"{tag}","issueTime":{issued},"validTime":"2026-12-23T15:00:00.000Z",
            "hazard":"LLWS","geom":"AREA","product":"TANGO","base":null,"top":null,
            "coords":[{{"lat":"39","lon":"-74"}},{{"lat":"41","lon":"-74"}},{{"lat":"41","lon":"-75"}}]}}]"#
        )
    };
    let mut desk = PlanningDesk::default();
    desk.ingest_gairmets(snapshot(1_798_037_100, "3W").as_bytes())
        .unwrap();
    desk.ingest_gairmets(snapshot(1_798_015_500, "1W").as_bytes())
        .unwrap();
    let held = desk.gairmets.values().next().unwrap();
    assert_eq!(held.advisories[0].name, "G-AIRMET Tango 3W");
}
