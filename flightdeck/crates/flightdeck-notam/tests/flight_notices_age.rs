//! How old the NOTAMs of one planned flight are, whatever else was fetched meanwhile.

use flightdeck_notam::{
    FAA_NMS, HARD_EVICT_STALE_S, NotamCoordinator, NoticeFlight, SyncAction, SyncContext,
};

const START: i64 = 1_797_670_140;
const HOUR: i64 = 3600;

fn flight(airports: &[&str]) -> NoticeFlight {
    NoticeFlight {
        route_waypoints: vec![[40.69, -74.17], [42.36, -71.01]],
        key_airports: airports.iter().map(|&code| code.to_owned()).collect(),
    }
}

/// Asks for what the planner wants for `flight`, and confirms the scopes that `answers` takes.
fn sync(
    notices: &mut NotamCoordinator,
    flight: &NoticeFlight,
    now: i64,
    answers: impl Fn(&str) -> bool,
) {
    notices.update_context(SyncContext {
        route_waypoints: flight.route_waypoints.clone(),
        key_airports: flight.key_airports.clone(),
        authenticated: true,
        online: true,
        tfr_enabled: true,
        notams_enabled: true,
        ..SyncContext::default()
    });
    for action in notices.plan_sync(now) {
        let scope = match action {
            SyncAction::FetchNmsLayers { scope_key, .. }
            | SyncAction::FetchNmsFacility { scope_key, .. }
            | SyncAction::FetchNmsCorridor { scope_key, .. }
            | SyncAction::FetchNmsPoint { scope_key, .. } => scope_key,
            SyncAction::FetchGraphicTfrIndex | SyncAction::FetchGraphicTfrDetails { .. } => {
                continue;
            }
        };
        if answers(&scope) {
            notices.ingest_nms_not_modified(FAA_NMS, &scope, None, None, now);
        }
    }
}

#[test]
fn a_flight_is_as_old_as_the_part_that_was_confirmed_longest_ago() {
    let mut notices = NotamCoordinator::new();
    let planned = flight(&["KEWR", "KBOS", "KPVD"]);
    assert_eq!(notices.flight_notices_as_of(&planned, START), None);

    sync(&mut notices, &planned, START, |_| true);
    assert_eq!(notices.flight_notices_as_of(&planned, START), Some(START));

    let later = START + HOUR;
    sync(&mut notices, &planned, later, |scope| {
        scope != "facility:KPVD"
    });
    assert_eq!(
        notices.flight_notices_as_of(&planned, later),
        Some(START),
        "the alternate was not confirmed again"
    );
}

#[test]
fn another_airport_or_another_route_has_none_until_it_was_asked_for() {
    let mut notices = NotamCoordinator::new();
    let planned = flight(&["KEWR", "KBOS"]);
    sync(&mut notices, &planned, START, |_| true);

    let with_alternate = flight(&["KEWR", "KBOS", "KPVD"]);
    assert_eq!(notices.flight_notices_as_of(&with_alternate, START), None);

    let mut other_way = planned.clone();
    other_way.route_waypoints.insert(1, [41.66, -72.5]);
    assert_eq!(notices.flight_notices_as_of(&other_way, START), None);

    let nowhere = NoticeFlight::default();
    assert_eq!(notices.flight_notices_as_of(&nowhere, START), None);
}

#[test]
fn an_airport_counts_under_either_of_its_names() {
    let mut notices = NotamCoordinator::new();
    sync(&mut notices, &flight(&["EWR", "KBOS"]), START, |_| true);
    assert_eq!(
        notices.flight_notices_as_of(&flight(&["KEWR", "BOS"]), START),
        Some(START)
    );
}

#[test]
fn notams_that_are_deleted_by_now_have_no_age() {
    let mut notices = NotamCoordinator::new();
    let planned = flight(&["KEWR", "KBOS"]);
    sync(&mut notices, &planned, START, |_| true);
    let last = START + HARD_EVICT_STALE_S;
    assert_eq!(notices.flight_notices_as_of(&planned, last), Some(START));
    assert_eq!(notices.flight_notices_as_of(&planned, last + 1), None);
}
