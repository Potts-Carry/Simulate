//! Standby / preview slot and alternate-route action reducer for [`super::FlightPlanFormState`].

use crate::icao::{AerodromeLocation, CruisingLevel, CruisingSpeed, DurationHm};
use crate::plan::{AlternateRoutePlan, FlightPlanRecord, StandbyPlanSlot};
use crate::viewmodel::plan_form::actions::FlightPlanFormAction;

pub(super) fn apply_standby_action(
    record: &mut FlightPlanRecord,
    action: FlightPlanFormAction,
    now_unix: i64,
) {
    match action {
        FlightPlanFormAction::StageStandby {
            plan,
            source,
            label,
            note,
        } => {
            *record = record.stage_standby_plan(*plan, source, label, note, now_unix);
        }
        FlightPlanFormAction::DuplicateActiveToStandby { label } => {
            *record = record.duplicate_active_to_standby(
                label.unwrap_or_else(|| "Standby Draft".to_owned()),
                now_unix,
            );
        }
        FlightPlanFormAction::PromoteStandbyToActive => {
            *record = record.promote_standby_to_active(now_unix);
        }
        FlightPlanFormAction::SwapActiveAndStandby => {
            *record = record.swap_active_and_standby(now_unix);
        }
        FlightPlanFormAction::DiscardStandby => {
            *record = record.discard_standby(now_unix);
        }
        FlightPlanFormAction::SetAlternate1Route { value } => {
            set_alternate_route_text(
                &mut record.alternate_1_route,
                record.plan.alternate_1.as_ref(),
                &value,
            );
        }
        FlightPlanFormAction::SetAlternate2Route { value } => {
            set_alternate_route_text(
                &mut record.alternate_2_route,
                record.plan.alternate_2.as_ref(),
                &value,
            );
        }
        FlightPlanFormAction::DivertToAlternate { slot, from_ppos } => {
            *record = record.divert_to_alternate_from(slot, from_ppos.as_deref(), now_unix);
        }
        edit => {
            if let Some(slot) = record.standby.as_mut() {
                apply_standby_field_edit(slot, edit, now_unix);
            }
        }
    }
}

fn apply_standby_field_edit(
    slot: &mut StandbyPlanSlot,
    action: FlightPlanFormAction,
    now_unix: i64,
) {
    match action {
        FlightPlanFormAction::SetStandbyDeparture { value } => {
            slot.plan.departure = parse_optional_loc(&value);
            slot.updated_at_unix = now_unix;
        }
        FlightPlanFormAction::SetStandbyDestination { value } => {
            slot.plan.destination = parse_optional_loc(&value);
            slot.updated_at_unix = now_unix;
        }
        FlightPlanFormAction::SetStandbyRoute { value } => {
            slot.plan.route_raw = value.to_ascii_uppercase();
            slot.updated_at_unix = now_unix;
        }
        FlightPlanFormAction::SetStandbyCruisingSpeed { value } => {
            if let Ok(sp) = CruisingSpeed::parse(&value) {
                slot.plan.cruising_speed = sp;
                slot.updated_at_unix = now_unix;
            }
        }
        FlightPlanFormAction::SetStandbyCruisingLevel { value } => {
            if let Ok(lvl) = CruisingLevel::parse(&value) {
                slot.plan.cruising_level = lvl;
                slot.updated_at_unix = now_unix;
            }
        }
        FlightPlanFormAction::SetStandbyTotalEet { hhmm } => {
            slot.plan.total_eet = DurationHm::parse_hhmm(&hhmm);
            slot.updated_at_unix = now_unix;
        }
        _ => {}
    }
}

fn set_alternate_route_text(
    route_slot: &mut Option<AlternateRoutePlan>,
    fallback_dest: Option<&AerodromeLocation>,
    raw_value: &str,
) {
    let route_raw = raw_value.trim().to_ascii_uppercase();
    if let Some(existing) = route_slot.as_mut() {
        existing.route_raw = route_raw;
    } else if let Some(destination) = fallback_dest {
        *route_slot = Some(AlternateRoutePlan {
            destination: destination.clone(),
            route_raw,
            cruising_level: None,
            cruising_speed: None,
        });
    }
}

fn parse_optional_loc(raw: &str) -> Option<AerodromeLocation> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        AerodromeLocation::parse(trimmed).ok()
    }
}
