//! The clearance screen model: text, buttons, refusals, and its JSON form.

use serde_json::json;

use super::{ClearanceDeskState, VOICE_FALLBACK};
use crate::clearance::test_clearances::{
    IN_WINDOW, as_filed, offered, received, replanned, rerouted,
};
use crate::clearance::{
    ClearanceAvailability, ClearanceEvent, ClearancePhase, FrequencyKhz, RequestWindowPolicy,
    VoiceContact,
};
use crate::plan::no_airways;
use crate::plan::test_records::{DEPARTURE, T0, ifr_draft, ifr_filed};

fn opened() -> ClearanceDeskState {
    ClearanceDeskState::new(&ifr_filed(), RequestWindowPolicy::default(), T0)
}

fn after(events: impl IntoIterator<Item = ClearanceEvent>) -> ClearanceDeskState {
    events.into_iter().fold(opened(), |state, event| {
        let next = state.reduce(event, IN_WINDOW, &no_airways);
        assert_eq!(next.rejection, None);
        next
    })
}

#[test]
fn buttons_follow_the_phase() {
    let enabled = |s: &ClearanceDeskState| {
        [&s.request, &s.acknowledge, &s.load_standby].map(|button| button.enabled)
    };
    let state = after([offered()]);
    assert_eq!(enabled(&state), [true, false, false]);
    let state = state.reduce(ClearanceEvent::Requested, IN_WINDOW, &no_airways);
    assert_eq!(enabled(&state), [false, false, false]);
    let state = state.reduce(received(as_filed(1)), IN_WINDOW, &no_airways);
    assert_eq!(enabled(&state), [false, true, false]);
    let state = state.reduce(
        ClearanceEvent::Acknowledged { revision: 1 },
        IN_WINDOW,
        &no_airways,
    );
    assert_eq!(enabled(&state), [false, false, true]);
    let state = state.reduce(received(as_filed(2)), IN_WINDOW, &no_airways);
    assert_eq!(enabled(&state), [false, true, false]);
    for button in [&state.request, &state.load_standby] {
        assert!(button.disabled_reason.is_some());
    }
}

#[test]
fn a_draft_is_told_to_file_before_asking_for_a_clearance() {
    let draft = ClearanceDeskState::new(&ifr_draft(), RequestWindowPolicy::default(), T0).reduce(
        offered(),
        IN_WINDOW,
        &no_airways,
    );
    assert_eq!(draft.headline, "Flight plan not filed");
    assert!(!draft.request.enabled);
    let why = draft.request.disabled_reason.clone().unwrap();
    assert!(why.contains("File the flight plan first"));

    // A caller that ignores the disabled button gets the same answer.
    let refused = draft
        .clone()
        .reduce(ClearanceEvent::Requested, IN_WINDOW, &no_airways);
    assert_eq!(refused.desk, draft.desk);
    assert!(refused.rejection.unwrap().message.contains(&why));

    let filed = draft.reduce(replanned(&ifr_filed()), IN_WINDOW, &no_airways);
    assert!(filed.request.enabled);
}

#[test]
fn a_refused_event_is_explained_and_leaves_the_desk_alone() {
    let state = after([offered(), received(as_filed(2))]);
    let mut wrong = as_filed(3);
    wrong.callsign = "N981SK".to_owned();
    let refused = state
        .clone()
        .reduce(received(wrong), IN_WINDOW, &no_airways);
    assert_eq!(refused.desk, state.desk);
    assert_eq!(refused.phase, state.phase);
    let rejection = refused.rejection.clone().unwrap();
    assert_eq!(rejection.code, "callsignMismatch");
    assert!(rejection.message.contains("N981SK"));

    // Background events must not wipe the reason off the screen.
    let later = refused
        .reduce(ClearanceEvent::Tick, IN_WINDOW + 1, &no_airways)
        .reduce(offered(), IN_WINDOW + 2, &no_airways);
    assert_eq!(later.rejection, Some(rejection));
    let accepted = later.reduce(
        ClearanceEvent::Acknowledged { revision: 2 },
        IN_WINDOW + 3,
        &no_airways,
    );
    assert_eq!(accepted.rejection, None);
}

#[test]
fn a_voice_alternative_is_shown_in_every_phase() {
    assert_eq!(opened().voice.instruction, VOICE_FALLBACK);
    let voice = |frequency_khz, phone: Option<&str>| {
        after([ClearanceEvent::AvailabilityChanged {
            departure: "KDOV".to_owned(),
            availability: ClearanceAvailability::NotOffered {
                voice: Some(VoiceContact {
                    facility: Some("Dover Approach".to_owned()),
                    frequency_khz,
                    phone: phone.map(str::to_owned),
                }),
            },
        }])
        .voice
        .instruction
    };
    let khz = Some(FrequencyKhz::new(132_425).unwrap());
    let phone = Some("302-555-0100");
    assert_eq!(
        voice(khz, phone),
        "Contact Dover Approach on 132.425, or call 302-555-0100."
    );
    assert_eq!(voice(khz, None), "Contact Dover Approach on 132.425.");
    assert_eq!(voice(None, phone), "Call Dover Approach at 302-555-0100.");
    assert_eq!(voice(None, None), "Contact Dover Approach.");
}

#[test]
fn a_plan_change_is_named_in_the_warning() {
    let state = after([offered(), received(as_filed(1))]);
    assert_eq!(state.plan_change_warning, None);
    let mut record = ifr_filed();
    record.plan.route_raw = "SBY V1 CYN".to_owned();
    record.plan.departure_schedule.departure_utc_unix = Some(DEPARTURE + 600);
    let flagged = state.reduce(replanned(&record), IN_WINDOW, &no_airways);
    assert_eq!(
        flagged.plan_change_warning.as_deref(),
        Some(
            "The flight plan has changed since this clearance: route, departure time. \
             Confirm the clearance with ATC."
        )
    );
    assert!(flagged.clearance.is_some());
    assert!(flagged.request.enabled);
}

#[test]
fn state_and_events_keep_their_json_form() {
    let events = json!([
        { "event": "availabilityChanged", "departure": "KDOV",
          "availability": { "kind": "offered", "voice": { "phone": "302-555-0100" } } },
        { "event": "requested" },
        { "event": "requestFailed", "reason": "No answer.", "retryable": true },
        { "event": "clearanceReceived",
          "clearance": serde_json::to_value(as_filed(1)).unwrap() },
        { "event": "acknowledged", "revision": 1 },
        { "event": "clearanceReceived",
          "clearance": serde_json::to_value(rerouted(2, "ENO V16 DQO")).unwrap() },
        { "event": "tick" },
    ]);
    let events: Vec<ClearanceEvent> = serde_json::from_value(events).unwrap();
    let state = after(events);
    let value = serde_json::to_value(&state).unwrap();
    assert_eq!(
        value["phase"],
        json!({ "kind": "superseded", "previousRevision": 1 })
    );
    assert_eq!(value["headline"], "Clearance changed");
    assert_eq!(value["clearance"]["squawk"], "4271");
    assert_eq!(value["clearance"]["departureFrequencyKhz"], 132_425);
    assert_eq!(
        value["revisionDiff"]["route"],
        json!([
            { "text": "ENO", "change": "unchanged" },
            { "text": "V29", "change": "removed" },
            { "text": "V16", "change": "added" },
            { "text": "DQO", "change": "unchanged" },
        ])
    );
    assert_eq!(value["filedComparison"]["isAsFiled"], false);
    assert_eq!(
        value["loadStandby"]["disabledReason"],
        "Accept the clearance before loading its route."
    );
    assert_eq!(value["voice"]["phone"], "302-555-0100");
    let restored: ClearanceDeskState = serde_json::from_value(value).unwrap();
    assert_eq!(restored, state);
}

#[test]
fn an_accepted_clearance_past_its_limit_is_not_called_unused() {
    let mut clearance = as_filed(1);
    clearance.release.void_time_unix = Some(DEPARTURE);
    let state = after([
        offered(),
        received(clearance),
        ClearanceEvent::Acknowledged { revision: 1 },
    ])
    .reduce(ClearanceEvent::Tick, DEPARTURE + 60, &no_airways);
    assert!(matches!(state.phase, ClearancePhase::Expired { .. }));
    assert_eq!(state.detail.as_deref(), Some("Void if not off by 15:30Z."));
    assert!(state.clearance.is_some());
    assert!(!state.load_standby.enabled);
}
