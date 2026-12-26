use super::{ImportedAlternates, ImportedFlight};
use crate::exchange::parse_route_text_or_url;
use crate::icao::{AerodromeLocation, CruisingLevel, CruisingSpeed};
use crate::identity::AuthSessionGate;
use crate::plan::AlternateRoutePlan;
use crate::plan::test_records::{T0, ifr_draft};
use crate::viewmodel::plan_form::FlightPlanFormState;

fn place(name: &str) -> AerodromeLocation {
    AerodromeLocation::parse(name).unwrap()
}

fn alternates(names: &[&str]) -> ImportedFlight {
    ImportedFlight {
        alternates: Some(ImportedAlternates {
            places: names.iter().map(|name| place(name)).collect(),
            ..ImportedAlternates::default()
        }),
        ..ImportedFlight::default()
    }
}

#[test]
fn a_route_without_a_message_leaves_the_alternates_as_planned() {
    let mut record = ifr_draft();
    record.plan.alternate_1 = Some(place("KILG"));
    let before = record.clone();
    let flight = ImportedFlight {
        cruising_speed: CruisingSpeed::parse("M082").ok(),
        cruising_level: CruisingLevel::parse("F350").ok(),
        ..ImportedFlight::default()
    };
    flight.apply_to(&mut record);
    assert_eq!(record.plan.cruising_speed.to_icao(), "M082");
    assert_eq!(record.plan.cruising_level.to_icao(), "F350");
    assert_eq!(record.plan.alternate_1, before.plan.alternate_1);
    assert_eq!(flight.note(), "Cruise M082 F350.");

    let speed_only = ImportedFlight {
        cruising_speed: CruisingSpeed::parse("N0115").ok(),
        ..ImportedFlight::default()
    };
    speed_only.apply_to(&mut record);
    assert_eq!(record.plan.cruising_speed.to_icao(), "N0115");
    assert_eq!(record.plan.cruising_level.to_icao(), "F350");

    let mut record = before.clone();
    ImportedFlight::default().apply_to(&mut record);
    assert_eq!(record, before);
    assert_eq!(ImportedFlight::default().note(), "");
}

#[test]
fn the_alternates_of_a_message_replace_the_planned_ones() {
    let mut record = ifr_draft();
    let planned = |name: &str| AlternateRoutePlan {
        route_raw: "DQO".to_owned(),
        ..AlternateRoutePlan::direct_to(place(name))
    };
    record.plan.alternate_1 = Some(place("KILG"));
    record.alternate_1_route = Some(planned("KILG"));
    record.plan.alternate_2 = Some(place("KACY"));
    record.alternate_2_route = Some(planned("KACY"));

    alternates(&["KILG", "KTTN"]).apply_to(&mut record);
    assert_eq!(record.alternate_1_route, Some(planned("KILG")));
    assert_eq!(record.plan.alternate_2, Some(place("KTTN")));
    let direct = AlternateRoutePlan::direct_to(place("KTTN"));
    assert_eq!(record.alternate_2_route, Some(direct));

    let none = alternates(&[]);
    none.apply_to(&mut record);
    assert_eq!(
        (&record.plan.alternate_1, &record.plan.alternate_2),
        (&None, &None)
    );
    assert_eq!(
        (record.alternate_1_route, record.alternate_2_route),
        (None, None)
    );
    assert_eq!(none.note(), "No alternate.");
}

#[test]
fn the_form_takes_over_what_a_pasted_message_says() {
    let message =
        "(FPL-N1-VG-C172/L-S/C-KEWR1200-K0230A055 SBJ-KDOV0045 KILG ZZZZ-ALTN/MILL FIELD)";
    let read = parse_route_text_or_url(message).unwrap();
    let action = serde_json::json!({ "action": "takeImportedFlight", "flight": read.flight });
    let record = ifr_draft();
    let gate = AuthSessionGate::Authenticated {
        user_id: record.owner_user_id.clone(),
        expires_at_unix: Some(T0 + 86_400),
    };
    let form = FlightPlanFormState::new(record, gate, T0);
    let plan = form
        .reduce(serde_json::from_value(action).unwrap(), T0)
        .record
        .plan;
    assert_eq!(plan.cruising_speed.to_icao(), "K0230");
    assert_eq!(plan.cruising_level.to_icao(), "A055");
    assert_eq!(plan.alternate_1, Some(place("KILG")));
    assert_eq!(plan.alternate_2, Some(AerodromeLocation::Zzzz));
    assert_eq!(plan.field18.altn.as_deref(), Some("MILL FIELD"));
}
