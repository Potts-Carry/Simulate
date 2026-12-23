//! Unit tests for unfiled local diff tracking, airborne/ground diversions,
//! ATC amendment clipboard parsing, and fuel reserve warnings.

use crate::error::{ValidationField, ValidationSeverity};
use crate::icao::{AerodromeLocation, CruisingLevel, CruisingSpeed, DurationHm, FlightRules};
use crate::identity::{AuthSessionGate, PilotContact, PilotProfile, UserId};
use crate::lifecycle::{ArtccCutoffGroup, FiledPlanMeta, FilingState, FilingStatus};
use crate::plan::standby::parse_atc_amendment_clipboard;
use crate::plan::{AlternateRoutePlan, FlightPlanRecord, PlanId, PlanSlotId, StandbySlotSource};
use crate::vehicle::{
    AircraftTypeDesignator, AvionicsEquipment, Field18Defaults, SurvivalAndAppearance, UserVehicle,
    VehicleId, VehicleIdentity, VehiclePerformance, WakeTurbulenceCategory,
};
use crate::viewmodel::{FlightPlanFormAction, FlightPlanFormState, FlightPlanListView};

const NOW: i64 = 1_700_000_000;

fn sample_record() -> FlightPlanRecord {
    let user_id = UserId::new("u-1").unwrap();
    let vehicle = UserVehicle {
        id: VehicleId::new("v-1").unwrap(),
        owner_user_id: user_id.clone(),
        display_name: "Skyhawk".to_owned(),
        is_default: true,
        identity: VehicleIdentity {
            registration: "N172SP".to_owned(),
            default_callsign: None,
            aircraft_type: AircraftTypeDesignator::Icao("C172".to_owned()),
            wake_turbulence: WakeTurbulenceCategory::Light,
            icao24_hex: Some("A1B2C3".to_owned()),
            home_base: Some("KDOV".to_owned()),
        },
        avionics: AvionicsEquipment::default(),
        field18_defaults: Field18Defaults::default(),
        sar: SurvivalAndAppearance::default(),
        performance: VehiclePerformance::default(),
    };
    let mut pilot = PilotProfile::new(user_id.clone());
    pilot.contact = PilotContact {
        full_name: "Jane Pilot".to_owned(),
        phone: "555-0100".to_owned(),
        home_base: "KDOV".to_owned(),
        home_base_phone: None,
    };
    let mut rec =
        FlightPlanRecord::new_draft(PlanId::new("p-1").unwrap(), user_id, &vehicle, &pilot, NOW);
    rec.plan.flight_rules = FlightRules::Ifr;
    rec.plan.departure = Some(AerodromeLocation::parse("KDOV").unwrap());
    rec.plan.destination = Some(AerodromeLocation::parse("KBOS").unwrap());
    rec.plan.route_raw = "DCT SBJ V3".to_owned();
    rec.plan.cruising_speed = CruisingSpeed::Knots(120);
    rec.plan.cruising_level = CruisingLevel::AltitudeHundredsFt(70);
    rec.plan.total_eet = Some(DurationHm { total_minutes: 120 });
    rec.plan.supplementary.fuel_endurance = Some(DurationHm { total_minutes: 240 });
    rec.plan.departure_schedule.departure_utc_unix = Some(NOW + 7_200);
    rec
}

fn mark_filed(rec: &mut FlightPlanRecord) {
    rec.filing = FilingState::Filed(FiledPlanMeta {
        provider_plan_id: "FS21-1".to_owned(),
        status: FilingStatus::Proposed,
        filed_rules: rec.plan.flight_rules,
        artcc_group: ArtccCutoffGroup::Standard,
        atc_controlled: false,
        beacon_code: None,
        actual_departure_utc: None,
        close_arrival_location: None,
        sar_active: false,
        filed_at_unix: NOW,
        sent_to_atc_at_unix: None,
        server_version: 1,
        version_stamp: None,
        last_synced_snapshot: Box::new(rec.plan.clone()),
        active_alerts: Vec::new(),
        last_coded_messages: Vec::new(),
    });
}

fn authed_gate() -> AuthSessionGate {
    AuthSessionGate::Authenticated {
        user_id: UserId::new("u-1").unwrap(),
        expires_at_unix: Some(NOW + 3600),
    }
}

#[test]
fn unfiled_local_changes_and_filed_diff_summary() {
    let mut rec = sample_record();
    assert!(!rec.has_unfiled_local_changes());
    assert!(rec.filed_diff_summary().is_empty());

    let draft_form = FlightPlanFormState::new(rec.clone(), authed_gate(), NOW);
    assert!(!draft_form.has_unfiled_local_changes);
    assert!(draft_form.filed_diff_summary.is_empty());

    mark_filed(&mut rec);
    let synced_form = FlightPlanFormState::new(rec.clone(), authed_gate(), NOW);
    assert!(!synced_form.has_unfiled_local_changes);
    assert!(synced_form.filed_diff_summary.is_empty());
    let synced_list = FlightPlanListView::from_records(std::slice::from_ref(&rec), NOW);
    assert!(!synced_list.items[0].has_unfiled_local_changes);

    let edited = synced_form
        .reduce(
            FlightPlanFormAction::SetRoute {
                value: "DCT MXE Q75".to_owned(),
            },
            NOW + 10,
        )
        .reduce(
            FlightPlanFormAction::SetCruisingLevel {
                value: "F180".to_owned(),
            },
            NOW + 11,
        );
    assert!(edited.has_unfiled_local_changes);
    assert!(
        edited
            .filed_diff_summary
            .iter()
            .any(|d| d == "Route: DCT SBJ V3 → DCT MXE Q75")
    );
    assert!(
        edited
            .filed_diff_summary
            .iter()
            .any(|d| d == "Level: A070 → F180")
    );

    let edited_list = FlightPlanListView::from_records(std::slice::from_ref(&edited.record), NOW);
    assert!(edited_list.items[0].has_unfiled_local_changes);

    let mut form_val = serde_json::to_value(&edited).unwrap();
    let obj = form_val.as_object_mut().unwrap();
    obj.remove("hasUnfiledLocalChanges");
    obj.remove("filedDiffSummary");
    let decoded_form: FlightPlanFormState = serde_json::from_value(form_val).unwrap();
    assert!(!decoded_form.has_unfiled_local_changes);
    assert!(decoded_form.filed_diff_summary.is_empty());
}

#[test]
fn divert_to_alternate_ppos_vs_ground_destination_and_serde() {
    let mut rec = sample_record();
    rec.alternate_1_route = Some(AlternateRoutePlan {
        destination: AerodromeLocation::parse("KMHT").unwrap(),
        route_raw: "DCT ENE".to_owned(),
        cruising_level: None,
        cruising_speed: None,
    });

    // Ground diversion (default None): Departure MUST be original Destination, NOT original Departure.
    let ground = rec.divert_to_alternate(PlanSlotId::Alternate1, NOW + 5);
    let g_slot = ground.standby.as_ref().unwrap();
    assert_eq!(g_slot.label, "Divert Dest → KMHT");
    assert_eq!(g_slot.note, None);
    assert_eq!(
        g_slot
            .plan
            .departure
            .as_ref()
            .map(AerodromeLocation::as_str),
        Some("KBOS")
    );
    assert_eq!(
        g_slot
            .plan
            .destination
            .as_ref()
            .map(AerodromeLocation::as_str),
        Some("KMHT")
    );
    assert_eq!(g_slot.source, StandbySlotSource::PilotDraft);

    // Airborne diversion with valid ICAO coordinate.
    let form = FlightPlanFormState::new(rec.clone(), authed_gate(), NOW);
    let airborne_json = serde_json::json!({
        "action": "divertToAlternate",
        "slot": "alternate1",
        "from_ppos": "4130N07115W"
    });
    let airborne_action: FlightPlanFormAction = serde_json::from_value(airborne_json).unwrap();
    let airborne = form.reduce(airborne_action, NOW + 10);
    let a_slot = airborne.record.standby.as_ref().unwrap();
    assert_eq!(a_slot.label, "Divert PPOS → KMHT");
    assert_eq!(
        a_slot.note.as_deref(),
        Some("Airborne diversion from present position")
    );
    assert_eq!(
        a_slot
            .plan
            .departure
            .as_ref()
            .map(AerodromeLocation::as_str),
        Some("4130N07115W")
    );

    // Backwards-compatible serde without `from_ppos` defaults to None (ground).
    let legacy_json = serde_json::json!({
        "action": "divertToAlternate",
        "slot": "alternate1"
    });
    let legacy_action: FlightPlanFormAction = serde_json::from_value(legacy_json).unwrap();
    let legacy_div =
        FlightPlanFormState::new(rec.clone(), authed_gate(), NOW).reduce(legacy_action, NOW + 15);
    assert_eq!(
        legacy_div.record.standby.as_ref().unwrap().label,
        "Divert Dest → KMHT"
    );

    // Invalid PPOS coordinate leaves departure as None.
    let bad_ppos = rec.divert_to_alternate_from(PlanSlotId::Alternate1, Some("NOT_A_COORD"), NOW);
    let b_slot = bad_ppos.standby.as_ref().unwrap();
    assert_eq!(b_slot.label, "Divert PPOS → KMHT");
    assert!(b_slot.plan.departure.is_none());
}

#[test]
fn parse_atc_amendment_clipboard_formats() {
    let pdc = parse_atc_amendment_clipboard(
        "CLEARED TO KBOS VIA KDOV DCT SBJ V3 PUT KBOS, MAINTAIN FL240.",
        Some("KDOV"),
        Some("KBOS"),
    );
    assert_eq!(pdc.route_raw, "DCT SBJ V3 PUT");
    assert_eq!(pdc.cruising_level, Some(CruisingLevel::FlightLevel(240)));
    assert_eq!(pdc.destination, None);
    assert_eq!(pdc.departure, None);

    let reroute_dest = parse_atc_amendment_clipboard(
        "CLEARED TO KPVD VIA DCT PUT V16 KPVD CLIMB AND MAINTAIN 7,000 FT",
        Some("KDOV"),
        Some("KBOS"),
    );
    assert_eq!(reroute_dest.route_raw, "DCT PUT V16");
    assert_eq!(
        reroute_dest.cruising_level,
        Some(CruisingLevel::AltitudeHundredsFt(70))
    );
    assert_eq!(reroute_dest.destination.as_deref(), Some("KPVD"));

    let amended = parse_atc_amendment_clipboard(
        "AMENDED ROUTE: kdov dct mxe q75 descEnd and maintain 5000 kbos",
        Some("KDOV"),
        Some("KBOS"),
    );
    assert_eq!(amended.route_raw, "DCT MXE Q75");
    assert_eq!(
        amended.cruising_level,
        Some(CruisingLevel::AltitudeHundredsFt(50))
    );

    let prefixed = parse_atc_amendment_clipboard("ROUTE: DCT ENO V16 A070", None, None);
    assert_eq!(prefixed.route_raw, "DCT ENO V16");
    assert_eq!(
        prefixed.cruising_level,
        Some(CruisingLevel::AltitudeHundredsFt(70))
    );

    let reroute = parse_atc_amendment_clipboard("REROUTE: DCT SBJ FL240 V3", None, None);
    assert_eq!(reroute.route_raw, "DCT SBJ V3");
    assert_eq!(
        reroute.cruising_level,
        Some(CruisingLevel::FlightLevel(240))
    );

    // JSON serde uses camelCase field names.
    let val = serde_json::to_value(&reroute_dest).unwrap();
    assert_eq!(val["routeRaw"], "DCT PUT V16");
    assert_eq!(val["destination"], "KPVD");
    assert!(val.get("cruisingLevel").is_some());
}

#[test]
fn fuel_reserve_adequacy_warning_ifr_and_vfr() {
    // IFR exact boundary: 120 + 45 = 165 -> no warning; 164 -> warning (non-blocking).
    let mut rec = sample_record();
    rec.plan.flight_rules = FlightRules::Ifr;
    rec.plan.total_eet = Some(DurationHm { total_minutes: 120 });
    rec.plan.supplementary.fuel_endurance = Some(DurationHm { total_minutes: 165 });
    let ok_ifr = FlightPlanFormState::new(rec.clone(), authed_gate(), NOW);
    assert!(
        !ok_ifr
            .issues
            .iter()
            .any(|i| i.code == "insufficient_fuel_reserve")
    );

    rec.plan.supplementary.fuel_endurance = Some(DurationHm { total_minutes: 164 });
    let low_ifr = FlightPlanFormState::new(rec.clone(), authed_gate(), NOW);
    let warn = low_ifr
        .issues
        .iter()
        .find(|i| i.code == "insufficient_fuel_reserve")
        .unwrap();
    assert_eq!(warn.severity, ValidationSeverity::Warning);
    assert_eq!(warn.field, ValidationField::FuelEndurance);
    assert!(warn.message.contains("45-min IFR reserve"));

    // VFR exact boundary: 120 + 30 = 150 -> no warning; 149 -> warning.
    rec.plan.flight_rules = FlightRules::Vfr;
    rec.plan.supplementary.fuel_endurance = Some(DurationHm { total_minutes: 150 });
    let ok_vfr = FlightPlanFormState::new(rec.clone(), authed_gate(), NOW);
    assert!(
        !ok_vfr
            .issues
            .iter()
            .any(|i| i.code == "insufficient_fuel_reserve")
    );

    rec.plan.supplementary.fuel_endurance = Some(DurationHm { total_minutes: 149 });
    let low_vfr = FlightPlanFormState::new(rec, authed_gate(), NOW);
    let vfr_warn = low_vfr
        .issues
        .iter()
        .find(|i| i.code == "insufficient_fuel_reserve")
        .unwrap();
    assert_eq!(vfr_warn.severity, ValidationSeverity::Warning);
    assert!(vfr_warn.message.contains("30-min VFR reserve"));
}
