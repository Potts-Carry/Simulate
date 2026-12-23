//! The preview must show the bytes the real request would carry, whether or not it may be sent.

use serde_json::Value;

use super::{TransmissionBlockKind, preview_transmission};
use crate::error::ValidationField;
use crate::identity::{AuthSessionGate, UserId};
use crate::plan::test_records::{DEPARTURE, T0, ifr_draft, ifr_filed};
use crate::policy::FaaFssPolicy;
use crate::protocol::{FilingCommand, HttpMethod, prepare_wire_request};

/// A session valid for an hour after [`T0`].
fn signed_in() -> AuthSessionGate {
    AuthSessionGate::Authenticated {
        user_id: UserId::new("u-918").unwrap(),
        expires_at_unix: Some(T0 + 3600),
    }
}

fn every_command_that_can_be_sent() -> Vec<FilingCommand> {
    let filed = Box::new(ifr_filed());
    let mut amended = filed.plan.clone();
    amended.route_raw = "ENO V29 DQO V157 ARD".to_owned();
    let mut vfr = ifr_draft();
    vfr.plan.flight_rules = crate::icao::FlightRules::Vfr;
    let vfr_filed = Box::new(crate::lifecycle::install_filed(
        &vfr,
        "FS21-1".to_owned(),
        None,
        &FaaFssPolicy::default(),
        T0,
    ));
    let mut vfr_active = vfr_filed.clone();
    if let crate::lifecycle::FilingState::Filed(meta) = &mut vfr_active.filing {
        meta.status = crate::lifecycle::FilingStatus::Active;
    }
    vec![
        FilingCommand::File {
            record: Box::new(ifr_draft()),
        },
        FilingCommand::Amend {
            record: vfr_filed.clone(),
            proposed_plan: Box::new(vfr.plan.clone()),
        },
        FilingCommand::Activate {
            record: vfr_filed.clone(),
            departure_utc_unix: DEPARTURE,
        },
        FilingCommand::Cancel { record: vfr_filed },
        FilingCommand::Close {
            record: vfr_active,
            arrival_location: Some("KPNE ramp".to_owned()),
        },
        FilingCommand::Fetch { record: filed },
    ]
}

#[test]
fn a_signed_out_preview_equals_the_signed_in_request() {
    let policy = FaaFssPolicy::default();
    for cmd in every_command_that_can_be_sent() {
        let real = prepare_wire_request(&cmd, &signed_in(), &policy, T0).unwrap();
        let preview = preview_transmission(&cmd, &AuthSessionGate::SignedOut, &policy, T0);

        let shown = preview.request.unwrap();
        assert_eq!(shown.method, real.method);
        assert_eq!(shown.path, real.path);
        let shown_body: Option<Value> = shown
            .body_json
            .as_deref()
            .map(|text| serde_json::from_str(text).unwrap());
        assert_eq!(shown_body, real.body);

        assert!(!preview.would_transmit);
        assert_eq!(preview.blocks.len(), 1);
        assert_eq!(
            preview.blocks[0].kind,
            TransmissionBlockKind::Authentication
        );
    }
}

#[test]
fn would_transmit_agrees_with_the_real_gate() {
    let policy = FaaFssPolicy::default();
    let mut invalid = ifr_draft();
    invalid.plan.destination = None;
    let mut commands = every_command_that_can_be_sent();
    commands.push(FilingCommand::File {
        record: Box::new(invalid),
    });
    commands.push(FilingCommand::File {
        record: Box::new(ifr_filed()),
    });
    commands.push(FilingCommand::Cancel {
        record: Box::new(ifr_draft()),
    });
    for gate in [signed_in(), AuthSessionGate::SignedOut] {
        for cmd in &commands {
            assert_eq!(
                preview_transmission(cmd, &gate, &policy, T0).would_transmit,
                prepare_wire_request(cmd, &gate, &policy, T0).is_ok(),
            );
        }
    }
}

#[test]
fn an_invalid_plan_is_blocked_but_still_shows_what_it_encodes() {
    let mut record = ifr_draft();
    record.plan.destination = None;
    let cmd = FilingCommand::File {
        record: Box::new(record),
    };
    let preview = preview_transmission(
        &cmd,
        &AuthSessionGate::SignedOut,
        &FaaFssPolicy::default(),
        T0,
    );
    let kinds: Vec<_> = preview.blocks.iter().map(|b| b.kind).collect();
    assert_eq!(
        kinds,
        [
            TransmissionBlockKind::Authentication,
            TransmissionBlockKind::Validation
        ]
    );
    assert!(
        preview.blocks[1]
            .issues
            .iter()
            .any(|i| i.field == ValidationField::Destination)
    );
    let body: Value =
        serde_json::from_str(preview.request.unwrap().body_json.as_deref().unwrap()).unwrap();
    assert_eq!(body["icaoFlightPlan"]["departure"], "KDOV");
    assert!(body["icaoFlightPlan"].get("destination").is_none());
    let ats = preview.ats_message.unwrap();
    assert!(ats.text.contains("\n-????0045\n"), "{}", ats.text);
    assert_eq!(ats.missing, [ValidationField::Destination]);
}

#[test]
fn a_draft_cannot_be_addressed_for_cancel() {
    let cmd = FilingCommand::Cancel {
        record: Box::new(ifr_draft()),
    };
    let preview = preview_transmission(&cmd, &signed_in(), &FaaFssPolicy::default(), T0);
    assert!(preview.request.is_none());
    assert!(preview.ats_message.is_none());
    assert_eq!(preview.blocks[0].kind, TransmissionBlockKind::Lifecycle);
}

#[test]
fn headers_are_named_without_values_and_credentials_are_marked() {
    let policy = FaaFssPolicy::default();
    let cmd = FilingCommand::File {
        record: Box::new(ifr_draft()),
    };
    let request = preview_transmission(&cmd, &signed_in(), &policy, T0)
        .request
        .unwrap();
    assert_eq!(request.method, HttpMethod::Post);
    let json = serde_json::to_value(&request.headers).unwrap();
    assert_eq!(
        json,
        serde_json::json!([
            { "name": "Content-Type", "isCredential": false },
            { "name": "X-Leidos-Web-User", "isCredential": true },
            { "name": "Authorization", "isCredential": true },
        ])
    );
}
