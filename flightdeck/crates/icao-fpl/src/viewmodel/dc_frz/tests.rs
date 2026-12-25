use crate::icao::{AerodromeLocation, CruisingLevel, FlightRules};
use crate::identity::AuthSessionGate;
use crate::plan::FlightPlanRecord;
use crate::plan::test_records::{T0, ifr_draft, ifr_filed};
use crate::policy::DcFrzRoute;
use crate::viewmodel::{
    ActionCapability, DcFrzFilingView, DcFrzStep, DcFrzUnitView, FlightPlanFormAction,
    FlightPlanFormState,
};

fn signed_in(record: &FlightPlanRecord) -> AuthSessionGate {
    AuthSessionGate::Authenticated {
        user_id: record.owner_user_id.clone(),
        expires_at_unix: None,
    }
}

fn into_college_park(edit: impl FnOnce(&mut FlightPlanRecord)) -> FlightPlanFormState {
    let mut record = ifr_draft();
    record.plan.destination = Some(AerodromeLocation::parse("KCGS").unwrap());
    edit(&mut record);
    let gate = signed_in(&record);
    FlightPlanFormState::new(record, gate, T0)
}

fn view(state: &FlightPlanFormState) -> &DcFrzFilingView {
    state.dc_frz.as_ref().unwrap()
}

fn unit(state: &FlightPlanFormState) -> &DcFrzUnitView {
    view(state).unit.as_ref().unwrap()
}

fn capability<'a>(state: &'a FlightPlanFormState, action: &str) -> &'a ActionCapability {
    state
        .capabilities
        .iter()
        .find(|c| c.action == action)
        .unwrap()
}

fn enabled(state: &FlightPlanFormState, action: &str) -> (bool, Option<String>) {
    let capability = capability(state, action);
    (capability.enabled, capability.disabled_reason.clone())
}

#[test]
fn a_flight_elsewhere_shows_nothing() {
    let record = ifr_draft();
    let gate = signed_in(&record);
    let state = FlightPlanFormState::new(record, gate, T0);
    assert_eq!(state.dc_frz, None);
    assert_eq!(enabled(&state, "file"), (true, None));
}

#[test]
fn a_flight_into_the_zone_is_filed_by_phone() {
    let state = into_college_park(|_| {});
    let (can_file, reason) = enabled(&state, "file");
    assert!(!can_file);
    assert!(reason.unwrap().contains("703-771-3476"));
    assert!(state.issues.is_empty(), "{:?}", state.issues);

    // Signing in would not help, so the refusal comes before it.
    let signed_out = FlightPlanFormState::new(state.record.clone(), AuthSessionGate::SignedOut, T0);
    for state in [&state, &signed_out] {
        let file = capability(state, "file");
        assert!(file.refused);
        assert!(
            file.disabled_reason
                .as_ref()
                .unwrap()
                .contains("Washington Center")
        );
    }
    assert!(!capability(&state, "brief").refused);

    let unit = unit(&state);
    assert_eq!(unit.call.number, "703-771-3476");
    assert_eq!(unit.call.url, "tel:+17037713476");
    assert_eq!(unit.clearance.number, "866-599-3874");
    assert_eq!(unit.step, DcFrzStep::NotStarted);
    assert_eq!(view(&state).headline, None);
    assert!(
        unit.checklist
            .iter()
            .any(|line| line.starts_with("College Park"))
    );
}

#[test]
fn a_route_across_the_zone_gets_no_number_to_call() {
    let record = ifr_draft();
    let gate = signed_in(&record);
    let route = DcFrzRoute {
        crossing_nm_from_end: Some(30),
        ..DcFrzRoute::default()
    };
    let state = FlightPlanFormState::for_route(record, gate, route, T0);
    assert_eq!(view(&state).unit, None);
    assert!(view(&state).detail.contains("Route around it"));
    assert!(!enabled(&state, "file").0);
}

#[test]
fn the_mail_holds_the_message_and_the_date_and_nothing_of_item_19() {
    let state = into_college_park(|_| {});
    let mail = &unit(&state).mail;
    assert_eq!(mail.to, "frz@faa.gov");
    assert_eq!(mail.subject, "IFR ICAO FRZ flight plan");
    assert!(mail.body.starts_with("(FPL-N918SK-I"), "{}", mail.body);
    assert!(mail.body.contains("-KCGS0045"), "{}", mail.body);
    assert!(mail.body.contains("DOF/261211"), "{}", mail.body);
    assert_eq!(mail.blocked_reason, None);
    for private in ["Jane", "5550100", "PIN", "E/0430", "P/2", "WHITE"] {
        assert!(!mail.body.contains(private), "{private}: {}", mail.body);
    }
    // The text is the same whenever it is made, or it would look like a changed plan.
    let gate = signed_in(&state.record);
    let days_before = FlightPlanFormState::new(state.record.clone(), gate, T0 - 5 * 86_400);
    assert_eq!(unit(&days_before).mail.body, mail.body);
}

#[test]
fn an_unfinished_message_is_not_mailed() {
    let missing_time = into_college_park(|record| record.plan.total_eet = None);
    assert_eq!(
        unit(&missing_time).mail.blocked_reason.as_deref(),
        Some("Enter the time en route.")
    );
    // The unit gets no Item 19, so nothing of it holds the mail up.
    let no_fuel = into_college_park(|record| {
        record.plan.supplementary.fuel_endurance = None;
        record.plan.pilot_data.home_base = String::new();
    });
    assert!(!no_fuel.issues.is_empty());
    assert_eq!(unit(&no_fuel).mail.blocked_reason, None);
}

#[test]
fn text_of_the_plan_cannot_change_the_mail() {
    let state = into_college_park(|record| {
        record.plan.field18.rmk = Some("A&cc=other@example.com?subject=B%0D%0Abcc:C#D\nE".into());
    });
    let url = &unit(&state).mail.url;
    let (address, fields) = url.split_once('?').unwrap();
    assert_eq!(address, "mailto:frz@faa.gov");
    let fields: Vec<_> = fields.split('&').collect();
    assert_eq!(fields.len(), 2, "{url}");
    assert!(fields[0].starts_with("subject=") && fields[1].starts_with("body="));
    for character in ['?', '#', '@', ':', ' ', '\n', '\r'] {
        assert!(!fields[1].contains(character), "{character:?} in {url}");
    }
    assert!(fields[1].contains("%0D%0A-"), "{url}");
    assert!(fields[1].contains("%250D%250A"), "{url}");
}

#[test]
fn only_the_pilot_says_that_the_unit_has_the_plan() {
    let sent = into_college_park(|_| {}).reduce(FlightPlanFormAction::MarkDcFrzTextSent, T0);
    assert_eq!(unit(&sent).step, DcFrzStep::Prepared);
    assert_eq!(unit(&sent).step_at_unix, Some(T0));
    assert_eq!(view(&sent).headline, None);

    let confirmed = sent.reduce(FlightPlanFormAction::ConfirmDcFrzCall, T0 + 600);
    assert_eq!(unit(&confirmed).step, DcFrzStep::Confirmed);
    assert_eq!(unit(&confirmed).step_at_unix, Some(T0 + 600));
    let headline = view(&confirmed).headline.clone().unwrap();
    assert_eq!(headline.title, "With Washington Center");
    assert_eq!(confirmed.record.filing.remote_status(), None);
    assert!(!enabled(&confirmed, "file").0);

    let changed = confirmed.reduce(
        FlightPlanFormAction::SetRoute {
            value: "ENO DCT".to_owned(),
        },
        T0 + 700,
    );
    assert_eq!(unit(&changed).step, DcFrzStep::Changed);
    assert_eq!(
        view(&changed).headline.clone().unwrap().title,
        "Changed since your call"
    );
    let cleared = changed.reduce(FlightPlanFormAction::ClearDcFrzCall, T0 + 800);
    assert_eq!(unit(&cleared).step, DcFrzStep::NotStarted);
}

#[test]
fn nothing_on_the_page_calls_the_plan_filed() {
    let confirmed =
        into_college_park(|_| {}).reduce(FlightPlanFormAction::ConfirmDcFrzCall, T0 + 600);
    let shown = view(&confirmed);
    let headline = shown.headline.clone().unwrap();
    for text in [headline.title, headline.detail, shown.title.clone()] {
        assert!(!text.contains("Filed") && !text.contains("filed"), "{text}");
    }
}

#[test]
fn a_plan_with_flight_service_keeps_its_state_and_cannot_be_amended_into_the_zone() {
    let mut record = ifr_filed();
    record.plan.destination = Some(AerodromeLocation::parse("KCGS").unwrap());
    let gate = signed_in(&record);
    let state = FlightPlanFormState::new(record, gate, T0)
        .reduce(FlightPlanFormAction::ConfirmDcFrzCall, T0);
    assert_eq!(view(&state).headline, None);
    assert!(capability(&state, "amend").refused);
    // The plan that Flight Service has can still be taken back.
    assert!(enabled(&state, "cancel").0);
}

#[test]
fn a_vfr_plan_without_an_altitude_is_told_so() {
    let state = into_college_park(|record| {
        record.plan.flight_rules = FlightRules::Vfr;
        record.plan.cruising_level = CruisingLevel::Vfr;
    });
    let unit = unit(&state);
    assert_eq!(unit.mail.subject, "VFR ICAO FRZ flight plan");
    assert!(unit.checklist.iter().any(|line| line.contains("VFR 030")));
    assert!(unit.checklist.iter().any(|line| line.contains("SFRA gate")));
}
