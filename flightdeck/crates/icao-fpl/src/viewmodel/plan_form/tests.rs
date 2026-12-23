//! Changing Item 10 through the form.

use super::{FlightPlanFormAction, FlightPlanFormState};
use crate::error::ValidationField;
use crate::identity::AuthSessionGate;
use crate::plan::FlightPlanRecord;
use crate::plan::test_records::{T0, ifr_draft, ifr_filed};
use crate::vehicle::{
    Adsb1090Code, ComNavCode, ComNavEquipment, EquipmentToggle, SurveillanceEquipment,
};

fn form(record: FlightPlanRecord) -> FlightPlanFormState {
    let gate = AuthSessionGate::Authenticated {
        user_id: record.owner_user_id.clone(),
        expires_at_unix: Some(T0 + 86_400),
    };
    FlightPlanFormState::new(record, gate, T0)
}

fn set(
    form: FlightPlanFormState,
    com_nav: ComNavEquipment,
    surveillance: SurveillanceEquipment,
) -> FlightPlanFormState {
    form.reduce(
        FlightPlanFormAction::SetEquipment {
            com_nav,
            surveillance,
        },
        T0,
    )
}

fn com_nav(raw: &str) -> ComNavEquipment {
    ComNavEquipment::parse_strict(raw).unwrap()
}

fn surveillance(raw: &str) -> SurveillanceEquipment {
    SurveillanceEquipment::parse_strict(raw).unwrap()
}

fn equipment_problems(form: &FlightPlanFormState) -> Vec<ValidationField> {
    form.issues
        .iter()
        .map(|issue| issue.field.clone())
        .filter(|field| {
            matches!(
                field,
                ValidationField::Equipment10a | ValidationField::Surveillance10b
            )
        })
        .collect()
}

fn enabled(form: &FlightPlanFormState, action: &str) -> bool {
    form.capabilities
        .iter()
        .any(|button| button.action == action && button.enabled)
}

#[test]
fn new_equipment_replaces_the_old_and_can_be_filed() {
    let before = form(ifr_draft());
    let after = set(before.clone(), com_nav("SGW"), surveillance("S"));
    assert_eq!(after.record.plan.equipment_10a, com_nav("SGW"));
    assert_eq!(after.record.plan.surveillance_10b, surveillance("S"));
    assert_ne!(after.encoded_10a, before.encoded_10a);
    assert_eq!(after.encoded_10b, "S");
    assert_eq!(equipment_problems(&after), []);
    assert!(enabled(&after, "file"));
    assert!(!after.has_unfiled_local_changes);
}

#[test]
fn equipment_that_may_not_be_filed_is_kept_and_reported_on_its_field() {
    let everything_inoperative = ComNavEquipment {
        entries: vec![EquipmentToggle::inoperative(ComNavCode::S)],
    };
    let nil_and_more = ComNavEquipment {
        entries: vec![
            EquipmentToggle::serviceable(ComNavCode::N),
            EquipmentToggle::serviceable(ComNavCode::S),
        ],
    };
    for bad in [everything_inoperative, nil_and_more] {
        let after = set(form(ifr_draft()), bad.clone(), surveillance("S"));
        assert_eq!(after.record.plan.equipment_10a, bad);
        assert_eq!(equipment_problems(&after), [ValidationField::Equipment10a]);
        assert!(!enabled(&after, "file"));
    }

    let ads_b_without_transponder = SurveillanceEquipment {
        transponder: None,
        adsb_1090: Some(EquipmentToggle::serviceable(Adsb1090Code::B1)),
        ..SurveillanceEquipment::nil()
    };
    let after = set(
        form(ifr_draft()),
        com_nav("SG"),
        ads_b_without_transponder.clone(),
    );
    assert_eq!(
        after.record.plan.surveillance_10b,
        ads_b_without_transponder
    );
    assert_eq!(
        equipment_problems(&after),
        [ValidationField::Surveillance10b]
    );
    assert!(!enabled(&after, "file"));
}

#[test]
fn new_equipment_on_a_filed_plan_waits_for_an_amendment() {
    let filed = form(ifr_filed());
    assert!(!filed.has_unfiled_local_changes);
    let after = set(
        filed.clone(),
        filed.record.plan.equipment_10a.clone(),
        surveillance("S"),
    );
    assert!(after.has_unfiled_local_changes);
    assert_eq!(after.filed_diff_summary, ["Surveillance: LB1 → S"]);
    assert!(enabled(&after, "amend"));
}

#[test]
fn the_action_keeps_its_json_form() {
    let action: FlightPlanFormAction = serde_json::from_value(serde_json::json!({
        "action": "setEquipment",
        "com_nav": { "entries": [{ "code": "S", "serviceable": true }] },
        "surveillance": { "transponder": { "code": "S", "serviceable": true } },
    }))
    .unwrap();
    assert_eq!(
        action,
        FlightPlanFormAction::SetEquipment {
            com_nav: com_nav("S"),
            surveillance: surveillance("S"),
        }
    );
}
