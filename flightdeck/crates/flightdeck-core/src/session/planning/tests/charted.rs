//! Plans checked against the airspace that ships with the app, where a build has put it.

use std::path::Path;

use flightdeck_planning::airspace::AirspaceArea;
use flightdeck_planning::corridor::Side;
use flightdeck_planning::navlog::RouteFix;

use super::*;

const N51: (f64, f64) = (40.5829, -74.7366);
const KEWR: (f64, f64) = (40.6925, -74.1687);
const KLGA: (f64, f64) = (40.7772, -73.8726);
const KJFK: (f64, f64) = (40.6398, -73.7789);

/// `None` where the pack has not been built.
fn charted_session() -> Option<FlightDeckSession> {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../target/ipad-bundle-resources/airspace.pmtiles");
    let session = session();
    session
        .set_airspace_pmtiles_path(pack.to_str())
        .then_some(session)
}

fn between(from: (f64, f64), to: (f64, f64)) -> PlanInput {
    let fix = |ident: &str, at: (f64, f64)| RouteFix {
        ident: ident.to_owned(),
        latitude_deg: at.0,
        longitude_deg: at.1,
    };
    PlanInput {
        fixes: vec![fix("FROM", from), fix("TO", to)],
        ..plan()
    }
}

fn p_75(session: &FlightDeckSession, plan: &PlanInput) -> Option<AirspaceArea> {
    let evaluation = session.planning_snapshot().evaluate(plan).unwrap();
    evaluation
        .profile
        .airspace
        .airspaces
        .into_iter()
        .find(|area| area.name.starts_with("P-75"))
}

#[test]
fn a_prohibited_area_is_shown_over_and_beside_the_route() {
    let Some(session) = charted_session() else {
        return;
    };
    let over = p_75(&session, &between(KEWR, KLGA)).unwrap();
    assert_eq!(over.abeam, None, "{over:?}");
    assert!(!over.shape.on_path.is_empty());

    // Well outside an 8 NM corridor, and still no place to drift into.
    let beside = p_75(&session, &between(N51, KJFK)).unwrap();
    let abeam = beside.abeam.unwrap();
    assert_eq!(abeam.side, Side::Left);
    assert!((6.5..=8.0).contains(&abeam.distance_nm), "{abeam:?}");
    assert!(beside.entered.is_none());

    assert_eq!(p_75(&session, &between(N51, (40.2, -75.0))), None);
}

#[test]
fn only_restrictions_are_reported_from_outside_the_corridor() {
    let Some(session) = charted_session() else {
        return;
    };
    let evaluation = session
        .planning_snapshot()
        .evaluate(&between(N51, KJFK))
        .unwrap();
    for area in &evaluation.profile.airspace.airspaces {
        let Some(abeam) = area.abeam else { continue };
        assert!(
            abeam.distance_nm <= 4.0 || matches!(area.class_code.as_str(), "P" | "TFR"),
            "{} is {} NM away",
            area.name,
            abeam.distance_nm
        );
    }
}

#[test]
fn every_shelf_has_the_limits_of_the_airspace_sheet() {
    let Some(session) = charted_session() else {
        return;
    };
    let mut compared = 0_u32;
    for plan in [between(N51, KJFK), between(KEWR, KLGA), between(KEWR, N51)] {
        let evaluation = session.planning_snapshot().evaluate(&plan).unwrap();
        for area in &evaluation.profile.airspace.airspaces {
            for shelf in &area.shelves {
                let sheet: serde_json::Value = serde_json::from_str(
                    &session.airspaces_at_point_json(shelf.latitude_deg, shelf.longitude_deg),
                )
                .unwrap();
                let same = sheet.as_array().unwrap().iter().any(|hit| {
                    hit["airspace_key"] == area.airspace_key.as_str()
                        && hit["altitude_summary"] == shelf.altitude_summary.as_str()
                });
                assert!(same, "{} {}: {sheet}", area.name, shelf.altitude_summary);
                compared += 1;
            }
        }
    }
    assert!(compared > 10, "{compared}");
}

#[test]
fn one_airspace_is_one_entry() {
    let Some(session) = charted_session() else {
        return;
    };
    let evaluation = session
        .planning_snapshot()
        .evaluate(&between(N51, KJFK))
        .unwrap();
    let bravo: Vec<_> = evaluation
        .profile
        .airspace
        .airspaces
        .iter()
        .filter(|area| area.class_code == "B")
        .collect();
    assert_eq!(bravo.len(), 1, "{bravo:?}");
    assert!(bravo[0].shelves.len() > 2);
    assert_eq!(bravo[0].shape.on_path.len(), 1);
}

#[test]
fn the_airspace_of_a_place_does_not_wait_for_an_evaluation() {
    let Some(session) = charted_session() else {
        return;
    };
    let snapshot = session.planning_snapshot();
    let index = snapshot.airspace.as_ref().unwrap();
    let _in_use = index.lock().unwrap();
    assert_ne!(session.airspaces_at_point_json(KEWR.0, KEWR.1), "[]");
    assert!(session.planning_snapshot().airspace.is_some());
    assert!(session.set_airspace_pmtiles_path(None));
}

#[test]
fn a_spot_in_open_country_has_no_airspace_to_act_on() {
    let Some(session) = charted_session() else {
        return;
    };
    let at = |place: (f64, f64)| session.spot_airspace(NOW, place, FlightRules::Vfr);
    // Center sectors lie over it, as over every place.
    assert_ne!(session.airspaces_at_point_json(39.0, -116.3), "[]");
    assert_eq!(at((39.0, -116.3)), None);
    let bravo = at(KEWR).unwrap();
    assert_eq!(
        (bravo.name.as_str(), bravo.severity),
        ("NEW YORK CLASS B", Severity::Note)
    );
    assert_eq!(at((37.2, -116.2)).unwrap().severity, Severity::Caution);
}
