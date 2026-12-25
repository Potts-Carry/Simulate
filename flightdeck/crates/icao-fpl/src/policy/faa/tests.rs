use super::FaaFssPolicy;
use crate::error::{ValidationField, ValidationIssue};
use crate::icao::{AerodromeLocation, CruisingLevel, DurationHm, Item7AircraftId};
use crate::plan::IcaoFlightPlan;
use crate::plan::test_records::{T0, ifr_draft};
use crate::policy::FilingPolicy;
use crate::vehicle::{AircraftTypeDesignator, ComNavEquipment, Dinghies};

fn issues_after(edit: impl FnOnce(&mut IcaoFlightPlan)) -> Vec<ValidationIssue> {
    let mut plan = ifr_draft().plan;
    edit(&mut plan);
    FaaFssPolicy::default().validate(&plan, T0)
}

/// The one message shown at `field` after `edit`.
fn message_at(field: ValidationField, edit: impl FnOnce(&mut IcaoFlightPlan)) -> String {
    let at_field: Vec<_> = issues_after(edit)
        .into_iter()
        .filter(|issue| issue.field == field)
        .collect();
    assert_eq!(at_field.len(), 1, "{field:?}: {at_field:?}");
    at_field[0].message.clone()
}

fn clear(plan: &mut IcaoFlightPlan) {
    plan.aircraft_id = Item7AircraftId::Registration(String::new());
    plan.aircraft_type = AircraftTypeDesignator::Icao(String::new());
    plan.equipment_10a = ComNavEquipment {
        entries: Vec::new(),
    };
    plan.departure = None;
    plan.departure_schedule.departure_utc_unix = None;
    plan.route_raw = String::new();
    plan.destination = None;
    plan.total_eet = None;
    plan.supplementary.fuel_endurance = None;
    plan.supplementary.persons_on_board = String::new();
    plan.supplementary.color_and_markings = String::new();
    plan.supplementary.sar.color_and_markings = String::new();
    plan.pilot_data.full_name = String::new();
    plan.pilot_data.phone = String::new();
    plan.pilot_data.home_base = String::new();
}

fn misspell(plan: &mut IcaoFlightPlan) {
    plan.aircraft_id = Item7AircraftId::Registration("N".to_owned());
    plan.aircraft_type = AircraftTypeDesignator::Icao("172".to_owned());
    plan.aircraft_count = 0;
    plan.route_raw = "MERIT//".to_owned();
    plan.departure = Some(AerodromeLocation::Zzzz);
    plan.destination = Some(AerodromeLocation::Zzzz);
    plan.field18.dest = Some("near the lake".to_owned());
    plan.total_eet = Some(DurationHm { total_minutes: 0 });
    plan.supplementary.fuel_endurance = Some(DurationHm { total_minutes: 0 });
    plan.supplementary.persons_on_board = "2+1".to_owned();
    plan.supplementary.color_and_markings = "WHITE/BLUE".to_owned();
    plan.supplementary.supplemental_remarks = Some("CALL #2".to_owned());
    plan.supplementary.sar.dinghies = Some(Dinghies {
        count: 0,
        capacity: 0,
        covered: true,
        color: String::new(),
    });
}

#[test]
fn an_empty_field_says_what_to_do() {
    for (field, expected) in [
        (ValidationField::AircraftId, "Enter the tail number."),
        (ValidationField::AircraftType, "Enter the aircraft type."),
        (ValidationField::Departure, "Enter the departure airport."),
        (ValidationField::DepartureTime, "Set the departure time."),
        (
            ValidationField::Route,
            "Enter the route, or DCT to fly direct.",
        ),
        (ValidationField::Destination, "Enter the destination."),
        (ValidationField::TotalEet, "Enter the time en route."),
        (
            ValidationField::FuelEndurance,
            "Enter how long the fuel lasts.",
        ),
        (
            ValidationField::PersonsOnBoard,
            "Enter the number of people on board.",
        ),
        (
            ValidationField::AircraftColor,
            "Enter the colors of the aircraft.",
        ),
        (ValidationField::PilotName, "Enter the name of the pilot."),
        (
            ValidationField::PilotPhone,
            "Enter the phone number of the pilot.",
        ),
        (
            ValidationField::PilotHomeBase,
            "Enter the home base of the aircraft.",
        ),
    ] {
        assert_eq!(message_at(field, clear), expected);
    }
}

#[test]
fn a_callsign_is_asked_for_by_its_name() {
    let callsign = |callsign: &str| Item7AircraftId::Callsign {
        callsign: callsign.to_owned(),
        registration: Some("N918SK".to_owned()),
    };
    let empty = message_at(ValidationField::AircraftId, |plan| {
        plan.aircraft_id = callsign("")
    });
    let short = message_at(ValidationField::AircraftId, |plan| {
        plan.aircraft_id = callsign("S")
    });

    assert_eq!(empty, "Enter the callsign.");
    assert_eq!(short, "The callsign must have 2 to 7 letters and digits.");
}

#[test]
fn wrong_content_gets_the_rule_instead() {
    assert_eq!(
        message_at(ValidationField::AircraftId, misspell),
        "The tail number must have 2 to 7 letters and digits."
    );
    assert_eq!(
        message_at(ValidationField::Field18Dep, misspell),
        "Say in DEP/ where the departure is, because ZZZZ does not name a place."
    );
    assert!(message_at(ValidationField::Route, misspell).starts_with("'MERIT//' is not a fix"));
}

#[test]
fn no_message_quotes_the_paper_form() {
    let shown: Vec<_> = issues_after(clear)
        .into_iter()
        .chain(issues_after(misspell))
        .collect();
    assert!(
        shown.len() > 20,
        "too few problems to be a check: {shown:?}"
    );
    for issue in shown {
        for jargon in ["Item ", "Field ", "alphanumeric", "HHMM", "aerodrome"] {
            assert!(
                !issue.message.contains(jargon),
                "{jargon}: {}",
                issue.message
            );
        }
    }
}

/// The problem with `level` as the cruising level and as a level in the route, which must agree.
fn level_message(level: &str) -> Option<String> {
    let cruise = issues_after(|plan| plan.cruising_level = CruisingLevel::parse(level).unwrap());
    let route = issues_after(|plan| plan.route_raw = format!("ENO/N0140{level} V29 DQO"));
    let at = |issues: Vec<ValidationIssue>, field| {
        let messages: Vec<_> = issues
            .into_iter()
            .filter(|issue| issue.field == field)
            .map(|issue| issue.message)
            .collect();
        assert!(messages.len() <= 1, "{messages:?}");
        messages.into_iter().next()
    };
    let cruise = at(cruise, ValidationField::CruisingLevel);
    let route = at(route, ValidationField::Route);
    assert_eq!(
        route,
        cruise
            .as_ref()
            .map(|message| format!("ENO/N0140{level}: {message}"))
    );
    cruise
}

#[test]
fn flight_levels_start_at_18000_ft_when_filing_in_the_united_states() {
    for level in ["A001", "A179", "F180", "F600", "M0085", "S1130", "VFR"] {
        assert_eq!(level_message(level), None, "{level}");
    }
    assert!(level_message("F085").is_some_and(|m| m.contains("A085 instead of F085")));
    assert!(level_message("F179").is_some_and(|m| m.contains("A179 instead of F179")));
    assert!(level_message("A180").is_some_and(|m| m.contains("F180 instead of A180")));
}

#[test]
fn both_levels_of_a_cruise_climb_are_checked() {
    let route = |route: &str| {
        let route = route.to_owned();
        message_at(ValidationField::Route, |plan| plan.route_raw = route)
    };
    assert!(route("C/ENO/N0140F085F230 DQO").contains("A085"));
    assert!(route("C/ENO/N0140A170A190 DQO").contains("F190"));
}

#[test]
fn a_training_route_is_filed_between_two_points() {
    let issues = |route: &str| {
        let route = route.to_owned();
        issues_after(|plan| plan.route_raw = route)
            .into_iter()
            .filter(|issue| issue.code == "mtr_missing_entry_or_exit")
            .count()
    };
    for route in ["IR80", "VR1055", "SR38", "AR206H"] {
        assert_eq!(issues(&format!("SBJ {route} MXE")), 0, "{route}");
        for open in [
            route.to_owned(),
            format!("SBJ {route}"),
            format!("{route} SBJ"),
        ] {
            assert_eq!(issues(&open), 1, "{open}");
        }
    }
}

#[test]
fn a_route_that_is_cut_off_is_not_filed() {
    let message = message_at(ValidationField::Route, |plan| {
        plan.route_raw = "ENO V29 DQO T".to_owned();
    });
    assert!(message.contains("to the destination"), "{message}");
}
