//! An accepted clearance reaches the standby slot, and only that slot.

use super::load_into_standby;
use crate::clearance::test_clearances::{
    IN_WINDOW, accepted_desk, as_filed, offered_desk, received, replanned, rerouted,
};
use crate::clearance::{ClearanceError, ClearanceEvent, ClearanceLimit, SidAssignment};
use crate::icao::{CruisingLevel, Item7AircraftId};
use crate::lifecycle::FilingState;
use crate::plan::StandbySlotSource;
use crate::plan::test_records::{ifr_filed, v29};

#[test]
fn the_cleared_route_is_staged_and_the_active_plan_is_untouched() {
    let record = ifr_filed();
    let mut clearance = rerouted(1, "KDOV ENO V29 DQO V157 ARD KPNE");
    clearance.expect_altitude = Some(crate::clearance::ExpectAltitude {
        altitude_ft: 8000,
        minutes_after_departure: 10,
    });
    let loaded = load_into_standby(&accepted_desk(clearance), &record, IN_WINDOW).unwrap();

    assert_eq!(loaded.plan, record.plan);
    assert_eq!(loaded.filing, record.filing);
    let slot = loaded.standby.unwrap();
    assert_eq!(slot.source, StandbySlotSource::AtcAmendment);
    assert_eq!(slot.label, "ATC Clearance");
    assert_eq!(slot.plan.route_raw, "ENO V29 DQO V157 ARD");
    assert_eq!(
        slot.plan.cruising_level,
        CruisingLevel::AltitudeHundredsFt(80)
    );
    assert_eq!(
        slot.note.as_deref(),
        Some("Revision 1 · Maintain 3,000 ft · Departure 132.425 · Squawk 4271")
    );
}

#[test]
fn swapping_the_cleared_route_in_does_not_flag_the_clearance() {
    let mut clearance = rerouted(1, "ENO V29 DQO V157 ARD");
    clearance.sid = Some(SidAssignment {
        name: "PORTT4".to_owned(),
        transition: Some("ENO".to_owned()),
    });
    let desk = accepted_desk(clearance);
    let swapped = load_into_standby(&desk, &ifr_filed(), IN_WINDOW)
        .unwrap()
        .swap_active_and_standby(IN_WINDOW);
    assert_eq!(swapped.plan.route_raw, "PORTT4 ENO V29 DQO V157 ARD");
    let FilingState::Filed(meta) = &swapped.filing else {
        panic!("the record stays filed");
    };
    assert_eq!(meta.last_synced_snapshot.route_raw, "ENO V29 DQO");
    let desk = desk.after(replanned(&swapped), IN_WINDOW).unwrap();
    assert!(desk.plan_changes().is_empty());
}

#[test]
fn an_accepted_route_stays_as_it_was_read_without_airway_data() {
    let mut clearance = as_filed(1);
    clearance.sid = Some(SidAssignment {
        name: "PORTT4".to_owned(),
        transition: Some("BLARE".to_owned()),
    });
    let desk = offered_desk()
        .apply(received(clearance), IN_WINDOW, &v29)
        .unwrap()
        .after(ClearanceEvent::Acknowledged { revision: 1 }, IN_WINDOW)
        .unwrap();
    let swapped = load_into_standby(&desk, &ifr_filed(), IN_WINDOW)
        .unwrap()
        .swap_active_and_standby(IN_WINDOW);
    assert_eq!(swapped.plan.route_raw, "PORTT4 BLARE V29 DQO");
    let desk = desk.after(replanned(&swapped), IN_WINDOW).unwrap();
    assert!(desk.plan_changes().is_empty());
}

#[test]
fn a_full_route_can_end_as_filed_and_names_the_words_not_read() {
    let clearance = rerouted(1, "SBY V1 BLARE THEN AS FILED. HOLD EAST OF DQO");
    let desk = offered_desk()
        .apply(received(clearance), IN_WINDOW, &v29)
        .unwrap()
        .after(ClearanceEvent::Acknowledged { revision: 1 }, IN_WINDOW)
        .unwrap();
    let slot = load_into_standby(&desk, &ifr_filed(), IN_WINDOW)
        .unwrap()
        .standby
        .unwrap();
    assert_eq!(slot.plan.route_raw, "SBY V1 BLARE V29 DQO");
    assert!(slot.note.unwrap().ends_with("Not read: HOLD EAST OF DQO"));
}

#[test]
fn as_filed_restores_the_filed_route_with_the_assigned_procedure() {
    let mut record = ifr_filed();
    let filed = |record: &mut crate::plan::FlightPlanRecord, route: &str| {
        record.plan.route_raw = route.to_owned();
        if let FilingState::Filed(meta) = &mut record.filing {
            meta.last_synced_snapshot.route_raw = route.to_owned();
        }
    };
    filed(&mut record, "SKORR4 ENO V29 DQO");
    let mut clearance = as_filed(1);
    clearance.sid = Some(SidAssignment {
        name: "PORTT4".to_owned(),
        transition: None,
    });
    let desk = offered_desk()
        .after(replanned(&record), IN_WINDOW)
        .unwrap()
        .after(received(clearance), IN_WINDOW)
        .unwrap()
        .after(ClearanceEvent::Acknowledged { revision: 1 }, IN_WINDOW)
        .unwrap();
    let slot = load_into_standby(&desk, &record, IN_WINDOW)
        .unwrap()
        .standby
        .unwrap();
    assert_eq!(slot.plan.route_raw, "PORTT4 ENO V29 DQO");
}

#[test]
fn an_initial_altitude_never_becomes_the_planned_level() {
    let mut clearance = as_filed(1);
    clearance.expect_altitude = None;
    let slot = load_into_standby(&accepted_desk(clearance), &ifr_filed(), IN_WINDOW)
        .unwrap()
        .standby
        .unwrap();
    assert_eq!(
        slot.plan.cruising_level,
        CruisingLevel::AltitudeHundredsFt(60)
    );
}

#[test]
fn only_an_accepted_current_clearance_for_this_flight_is_loaded() {
    let record = ifr_filed();
    assert_eq!(
        load_into_standby(&offered_desk(), &record, IN_WINDOW),
        Err(ClearanceError::NotAcknowledged)
    );
    let unread = offered_desk()
        .after(received(as_filed(1)), IN_WINDOW)
        .unwrap();
    assert_eq!(
        load_into_standby(&unread, &record, IN_WINDOW),
        Err(ClearanceError::NotAcknowledged)
    );
    let mut voided = as_filed(1);
    voided.release.void_time_unix = Some(IN_WINDOW);
    assert_eq!(
        load_into_standby(&accepted_desk(voided), &record, IN_WINDOW + 1),
        Err(ClearanceError::Expired)
    );
    let mut other = record;
    other.plan.aircraft_id = Item7AircraftId::Registration("N172SP".to_owned());
    assert!(matches!(
        load_into_standby(&accepted_desk(as_filed(1)), &other, IN_WINDOW),
        Err(ClearanceError::CallsignMismatch { .. })
    ));
}

#[test]
fn a_limit_changes_the_destination_only_when_it_is_an_airport() {
    let destination_for = |limit: ClearanceLimit| {
        let mut clearance = as_filed(1);
        clearance.clearance_limit = limit;
        load_into_standby(&accepted_desk(clearance), &ifr_filed(), IN_WINDOW)
            .map(|r| r.standby.unwrap())
    };
    let ident = |s: &str| s.to_owned();
    let airport = destination_for(ClearanceLimit::Airport {
        ident: ident("KTTN"),
    })
    .unwrap();
    assert_eq!(airport.plan.destination.unwrap().as_str(), "KTTN");
    let fix = destination_for(ClearanceLimit::Fix {
        ident: ident("DQO"),
    })
    .unwrap();
    assert_eq!(fix.plan.destination.unwrap().as_str(), "KPNE");
    assert!(fix.note.unwrap().contains("Cleared only to DQO"));
    assert_eq!(
        destination_for(ClearanceLimit::Airport {
            ident: ident("NOT AN AIRPORT")
        }),
        Err(ClearanceError::UnusableLimit(ident("NOT AN AIRPORT")))
    );
}

#[test]
fn a_simulated_clearance_is_labelled_in_the_slot() {
    let mut clearance = as_filed(1);
    clearance.is_simulated = true;
    let slot = load_into_standby(&accepted_desk(clearance), &ifr_filed(), IN_WINDOW)
        .unwrap()
        .standby
        .unwrap();
    assert_eq!(slot.label, "SIMULATED Clearance");
    assert!(
        slot.note
            .unwrap()
            .starts_with("SIMULATED, not issued by ATC")
    );
}
