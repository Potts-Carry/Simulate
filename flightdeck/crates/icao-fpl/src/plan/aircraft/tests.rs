use crate::icao::{CruisingSpeed, Item7AircraftId};
use crate::identity::{AuthSessionGate, UserId};
use crate::plan::test_records::{T0, ifr_draft, ifr_filed};
use crate::plan::{FlightPlanRecord, StandbySlotSource};
use crate::vehicle::{
    AircraftTypeDesignator, AvionicsEquipment, ComNavEquipment, Field18Defaults,
    SurveillanceEquipment, SurvivalAndAppearance, UserVehicle, VehicleId, VehicleIdentity,
    VehiclePerformance, WakeTurbulenceCategory,
};
use crate::viewmodel::plan_form::{FlightPlanFormAction, FlightPlanFormState};

fn jet() -> UserVehicle {
    UserVehicle {
        id: VehicleId::new("v-jet").unwrap(),
        owner_user_id: UserId::new("u-918").unwrap(),
        display_name: "Jet".to_owned(),
        is_default: false,
        identity: VehicleIdentity {
            registration: "N560XL".to_owned(),
            default_callsign: None,
            aircraft_type: AircraftTypeDesignator::Icao("C56X".to_owned()),
            wake_turbulence: WakeTurbulenceCategory::Medium,
            icao24_hex: Some("a1b2c3".to_owned()),
            home_base: None,
        },
        avionics: AvionicsEquipment {
            com_nav: ComNavEquipment::parse_strict("SDFGRWY").unwrap(),
            surveillance: SurveillanceEquipment::parse_strict("LB1").unwrap(),
        },
        field18_defaults: Field18Defaults {
            pbn: vec!["D2".to_owned()],
            ..Field18Defaults::default()
        },
        sar: SurvivalAndAppearance {
            color_and_markings: "W:R".to_owned(),
            ..SurvivalAndAppearance::default()
        },
        performance: VehiclePerformance {
            cruise_speed: CruisingSpeed::Knots(430),
            ..VehiclePerformance::default()
        },
    }
}

fn after_choosing_the_jet(record: FlightPlanRecord) -> FlightPlanRecord {
    let form = FlightPlanFormState::new(record, AuthSessionGate::default(), T0);
    form.reduce(
        FlightPlanFormAction::UseAircraft {
            vehicle: Box::new(jet()),
        },
        T0,
    )
    .record
}

#[test]
fn another_aircraft_brings_everything_that_is_its_own() {
    let mut draft = ifr_draft();
    draft.plan.field18.opr = Some("SKYLANE CLUB".to_owned());
    let record = after_choosing_the_jet(draft);
    let plan = &record.plan;
    assert_eq!(record.aircraft_id.as_str(), "v-jet");
    assert_eq!(
        plan.aircraft_id,
        Item7AircraftId::Registration("N560XL".to_owned())
    );
    assert_eq!(plan.aircraft_type, jet().identity.aircraft_type);
    assert_eq!(plan.wake_turbulence, WakeTurbulenceCategory::Medium);
    assert_eq!(plan.equipment_10a, jet().avionics.com_nav);
    assert_eq!(plan.cruising_speed, CruisingSpeed::Knots(430));
    assert_eq!(plan.field18.pbn, ["D2"]);
    assert_eq!(plan.field18.code.as_deref(), Some("A1B2C3"));
    assert_eq!(plan.field18.opr, None, "the operator of the other aircraft");
    assert_eq!(plan.supplementary.color_and_markings, "W:R");
}

#[test]
fn the_flight_itself_stays() {
    let mut draft = ifr_draft();
    draft.plan.field18.rmk = Some("STUDENT PILOT".to_owned());
    draft.plan.supplementary.persons_on_board = "2".to_owned();
    let before = draft.plan.clone();
    let plan = after_choosing_the_jet(draft).plan;
    assert_eq!(plan.departure, before.departure);
    assert_eq!(plan.destination, before.destination);
    assert_eq!(plan.route_raw, before.route_raw);
    assert_eq!(plan.departure_schedule, before.departure_schedule);
    assert_eq!(plan.flight_rules, before.flight_rules);
    assert_eq!(plan.cruising_level, before.cruising_level);
    assert_eq!(plan.field18.rmk, before.field18.rmk);
    assert_eq!(plan.pilot_data, before.pilot_data);
    assert_eq!(plan.supplementary.persons_on_board, "2");
    assert_eq!(
        plan.supplementary.pilot_in_command,
        before.supplementary.pilot_in_command
    );
}

#[test]
fn a_plan_in_standby_is_flown_with_the_same_aircraft() {
    let draft = ifr_draft();
    let staged = draft.stage_standby_plan(
        draft.plan.clone(),
        StandbySlotSource::default(),
        "B".to_owned(),
        None,
        T0,
    );
    let standby = after_choosing_the_jet(staged).standby.unwrap();
    assert_eq!(standby.plan.aircraft_type, jet().identity.aircraft_type);
}

#[test]
fn a_filed_plan_keeps_the_aircraft_it_was_filed_for() {
    let filed = ifr_filed();
    let before = filed.clone();
    let after = after_choosing_the_jet(filed);
    assert_eq!(after.aircraft_id, before.aircraft_id);
    assert_eq!(after.plan, before.plan);
}
