//! Which edits count as not yet sent to Flight Service.

use crate::icao::DurationHm;
use crate::lifecycle::{FilingAction, FilingState, apply_lifecycle_action};
use crate::plan::test_records::{DEPARTURE, ifr_draft, ifr_filed};
use crate::plan::{FlightPlanRecord, IcaoFlightPlan};
use crate::policy::FaaFssPolicy;
use crate::vehicle::{ComNavCode, Dinghies, EquipmentToggle, WakeTurbulenceCategory};

fn unsent_after(edit: impl FnOnce(&mut IcaoFlightPlan)) -> Vec<String> {
    let mut record = ifr_filed();
    assert!(!record.has_unfiled_local_changes());
    edit(&mut record.plan);
    assert_eq!(
        record.has_unfiled_local_changes(),
        !record.filed_diff_summary().is_empty()
    );
    record.filed_diff_summary()
}

#[test]
fn every_edit_an_amendment_sends_is_named() {
    type Edit = fn(&mut IcaoFlightPlan);
    let edits: [(Edit, &str); 11] = [
        (
            |p| p.departure_schedule.departure_utc_unix = Some(DEPARTURE + 1800),
            "Departure time: 12/11 1530Z → 12/11 1600Z",
        ),
        (
            |p| p.wake_turbulence = WakeTurbulenceCategory::Medium,
            "Aircraft type: C182/L → C182/M",
        ),
        (|p| p.aircraft_count = 2, "Aircraft type: C182/L → 2C182/L"),
        (
            |p| p.supplementary.fuel_endurance = Some(DurationHm::from_hm(5, 0)),
            "Fuel endurance: 0430 → 0500",
        ),
        (
            |p| p.supplementary.persons_on_board = "3".to_owned(),
            "Persons on board: 2 → 3",
        ),
        (
            |p| p.supplementary.supplemental_remarks = Some("DOG ON BOARD".to_owned()),
            "Remarks for Flight Service: — → DOG ON BOARD",
        ),
        (
            |p| p.supplementary.sar.emergency_radios.elba = true,
            "Survival equipment: — → R/E",
        ),
        (
            |p| {
                p.supplementary.sar.dinghies = Some(Dinghies {
                    count: 1,
                    capacity: 4,
                    covered: true,
                    color: "ORANGE".to_owned(),
                });
            },
            "Survival equipment: — → D/1 4 covered ORANGE",
        ),
        (|p| p.pilot_data.phone = "5550199".to_owned(), "Pilot: "),
        (
            |p| p.route_raw = "ENO V16 DQO".to_owned(),
            "Route: ENO V29 DQO → ENO V16 DQO",
        ),
        (
            |p| p.field18.rmk = Some("FUEL STOP".to_owned()),
            "Other information: ",
        ),
    ];
    for (edit, line) in edits {
        let lines = unsent_after(edit);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].starts_with(line),
            "{lines:?} should start with {line}"
        );
    }
}

#[test]
fn a_draft_has_nothing_unsent() {
    let mut draft = ifr_draft();
    draft.plan.route_raw = "DCT".to_owned();
    assert!(!draft.has_unfiled_local_changes());
}

#[test]
fn what_a_transmission_leaves_out_is_no_change() {
    assert_eq!(
        unsent_after(|p| {
            p.equipment_10a
                .entries
                .push(EquipmentToggle::inoperative(ComNavCode::H));
            p.departure_schedule.departure_utc_unix = Some(DEPARTURE + 20);
            p.departure_schedule.tz_label = "America/New_York".to_owned();
            p.route_raw = " ENO V29 DQO ".to_owned();
        }),
        Vec::<String>::new()
    );
}

#[test]
fn the_actual_departure_time_sent_on_activation_is_no_change() {
    let mut record: FlightPlanRecord = ifr_filed();
    record.plan.flight_rules = crate::icao::FlightRules::Vfr;
    if let FilingState::Filed(meta) = &mut record.filing {
        meta.filed_rules = crate::icao::FlightRules::Vfr;
    }
    let activate = FilingAction::Activate {
        departure_utc_unix: DEPARTURE + 600,
    };
    let active =
        apply_lifecycle_action(&record, activate, &FaaFssPolicy::default(), DEPARTURE).unwrap();
    assert_eq!(active.filed_diff_summary(), Vec::<String>::new());
}
