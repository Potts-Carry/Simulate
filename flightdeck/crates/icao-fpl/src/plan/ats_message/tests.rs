//! ICAO `FPL` message text checked against messages written out by hand from Doc 4444 field rules.

use super::MISSING_ELEMENT;
use crate::error::ValidationField;
use crate::icao::{AerodromeLocation, DurationHm, FlightRules, FlightType};
use crate::plan::test_records::{T0, ifr_draft};
use crate::vehicle::{
    AircraftTypeDesignator, Dinghies, EmergencyRadios, LifeJackets, SurvivalEquipment,
    WakeTurbulenceCategory,
};

#[test]
fn complete_vfr_plan_matches_the_hand_written_message() {
    let mut plan = ifr_draft().plan;
    plan.flight_rules = FlightRules::Vfr;
    plan.flight_type = Some(FlightType::G);
    plan.route_raw = "dct eno  v29 dqo dct".to_owned();
    plan.alternate_1 = Some(AerodromeLocation::parse("KILG").unwrap());
    plan.alternate_2 = Some(AerodromeLocation::parse("KTTN").unwrap());
    plan.field18.rmk = Some("TRAINING FLIGHT".to_owned());

    let message = plan.to_ats_message(T0);

    assert_eq!(
        message.text,
        "(FPL-N918SK-VG\n\
         -C182/L-SDFGR/LB1\n\
         -KDOV1530\n\
         -N0140A060 DCT ENO V29 DQO DCT\n\
         -KPNE0045 KILG KTTN\n\
         -PBN/B2C2D2 RMK/TRAINING FLIGHT)"
    );
    assert_eq!(
        message.supplementary,
        "E/0430 P/2 A/WHITE:BLUE C/JANE PILOT:5550100"
    );
    assert!(message.missing.is_empty());
}

#[test]
fn item_15_says_which_legs_are_direct() {
    let mut plan = ifr_draft().plan;
    plan.route_raw = "ENO V29 BLARE MXE".to_owned();
    let text = plan.to_ats_message(T0).text;
    assert!(
        text.contains("\n-N0140A060 ENO V29 BLARE DCT MXE\n"),
        "{text}"
    );
}

#[test]
fn field_8_reports_rule_changes_inside_the_route() {
    let mut plan = ifr_draft().plan;
    let first_line = |p: &crate::plan::IcaoFlightPlan| {
        p.to_ats_message(T0).text.lines().next().unwrap().to_owned()
    };
    assert_eq!(first_line(&plan), "(FPL-N918SK-I");
    plan.route_raw = "ENO VFR DQO".to_owned();
    assert_eq!(first_line(&plan), "(FPL-N918SK-Y");
    plan.flight_rules = FlightRules::Vfr;
    plan.route_raw = "ENO IFR DQO".to_owned();
    assert_eq!(first_line(&plan), "(FPL-N918SK-Z");
}

#[test]
fn formation_count_precedes_the_type_and_empty_field_18_is_zero() {
    let mut plan = ifr_draft().plan;
    plan.aircraft_count = 3;
    plan.aircraft_type = AircraftTypeDesignator::Icao("F16".to_owned());
    plan.wake_turbulence = WakeTurbulenceCategory::Medium;
    plan.field18.pbn.clear();
    let text = plan.to_ats_message(T0).text;
    assert!(text.contains("\n-3F16/M-"), "{text}");
    assert!(text.ends_with("\n-0)"), "{text}");
}

#[test]
fn item_19_lists_every_carried_item_in_icao_order() {
    let mut plan = ifr_draft().plan;
    let sup = &mut plan.supplementary;
    sup.fuel_endurance = Some(DurationHm::from_hm(7, 45));
    sup.persons_on_board = "6".to_owned();
    sup.color_and_markings = "YELLOW RED TAIL".to_owned();
    sup.supplemental_remarks = Some("RAFT IN AFT BAY".to_owned());
    sup.pilot_in_command = Some("SMITH".to_owned());
    sup.sar.emergency_radios = EmergencyRadios {
        vhf: true,
        uhf: false,
        elba: true,
    };
    sup.sar.survival_equipment = SurvivalEquipment {
        maritime: true,
        ..SurvivalEquipment::default()
    };
    sup.sar.jackets = LifeJackets {
        light: true,
        ..LifeJackets::default()
    };
    sup.sar.dinghies = Some(Dinghies {
        count: 2,
        capacity: 8,
        covered: true,
        color: "Yellow".to_owned(),
    });
    assert_eq!(
        plan.to_ats_message(T0).supplementary,
        "E/0745 P/6 R/VE S/M J/L D/2 8 C YELLOW A/YELLOW RED TAIL N/RAFT IN AFT BAY C/SMITH"
    );
}

#[test]
fn an_incomplete_plan_marks_and_lists_every_gap() {
    let mut plan = ifr_draft().plan;
    plan.departure = None;
    plan.departure_schedule.departure_utc_unix = None;
    plan.destination = None;
    plan.total_eet = None;
    plan.route_raw = "  ".to_owned();
    plan.supplementary.fuel_endurance = None;
    let message = plan.to_ats_message(T0);
    assert_eq!(
        message.text,
        format!(
            "(FPL-N918SK-I\n-C182/L-SDFGR/LB1\n-{m}{m}\n-N0140A060 {m}\n-{m}{m}\n-PBN/B2C2D2)",
            m = MISSING_ELEMENT
        )
    );
    assert_eq!(
        message.missing,
        [
            ValidationField::Departure,
            ValidationField::DepartureTime,
            ValidationField::Route,
            ValidationField::Destination,
            ValidationField::TotalEet,
            ValidationField::FuelEndurance,
        ]
    );
}

#[test]
fn a_route_that_does_not_parse_is_shown_as_entered() {
    let mut plan = ifr_draft().plan;
    plan.route_raw = "ENO v29 b@d".to_owned();
    let text = plan.to_ats_message(T0).text;
    assert!(text.contains("-N0140A060 ENO V29 B@D\n"), "{text}");
}
