//! Integration tests for ICAO Doc 4444 Item 15 speed/route expansion and per-plan standby slot.

use icao_fpl::icao::{
    AerodromeLocation, CruisingLevel, CruisingSpeed, DurationHm, FlightRules, RouteField,
    RouteRuleIndicator, RouteToken,
};
use icao_fpl::identity::{AuthSessionGate, PilotContact, PilotProfile, UserId};
use icao_fpl::lifecycle::{ArtccCutoffGroup, FiledPlanMeta, FilingState, FilingStatus};
use icao_fpl::plan::{
    AlternateRoutePlan, FlightPlanRecord, PlanId, PlanNavExtensions, PlanSlotId, ProcedureIntent,
    StandbySlotSource, WaypointNavOverride,
};
use icao_fpl::protocol::leidos_fields::to_leidos_fields;
use icao_fpl::vehicle::{
    AircraftTypeDesignator, AvionicsEquipment, Field18Defaults, SurvivalAndAppearance, UserVehicle,
    VehicleId, VehicleIdentity, VehiclePerformance, WakeTurbulenceCategory,
};
use icao_fpl::viewmodel::{FlightPlanFormAction, FlightPlanFormState, FlightPlanListView};

const NOW: i64 = 1_700_000_000;

fn sample_record() -> Result<FlightPlanRecord, String> {
    let user_id = UserId::new("u-1")?;
    let vehicle = UserVehicle {
        id: VehicleId::new("v-1")?,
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
    let mut rec = FlightPlanRecord::new_draft(PlanId::new("p-1")?, user_id, &vehicle, &pilot, NOW);
    rec.plan.flight_rules = FlightRules::Ifr;
    rec.plan.departure = Some(AerodromeLocation::parse("KDOV").map_err(|e| e.to_string())?);
    rec.plan.destination = Some(AerodromeLocation::parse("KBOS").map_err(|e| e.to_string())?);
    rec.plan.route_raw = "DCT SBJ V3".to_owned();
    rec.plan.cruising_speed = CruisingSpeed::Knots(120);
    rec.plan.cruising_level = CruisingLevel::AltitudeHundredsFt(70);
    rec.plan.total_eet = Some(DurationHm { total_minutes: 135 });
    rec.plan.departure_schedule.departure_utc_unix = Some(NOW + 7_200);
    Ok(rec)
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

#[test]
fn cruising_speed_kilometers_per_hour_and_leidos_wire() {
    let sp = CruisingSpeed::parse("K0450").unwrap();
    assert_eq!(sp, CruisingSpeed::KilometersPerHour(450));
    assert_eq!(sp.to_icao(), "K0450");
    assert_eq!(sp.approx_knots(), 243);
    assert!(CruisingSpeed::parse("K0000").is_err());
    assert!(CruisingSpeed::parse("K450").is_err());
    assert_eq!(CruisingSpeed::parse("K0001").unwrap().to_icao(), "K0001");
    assert_eq!(CruisingSpeed::parse("K9999").unwrap().to_icao(), "K9999");

    let mut rec = sample_record().unwrap();
    rec.plan.cruising_speed = sp;
    let fields = to_leidos_fields(&rec.plan, NOW);
    assert_eq!(fields["speedKnots"], "243");
    assert!(!fields.contains_key("speedMach"));
}

#[test]
fn expanded_route_tokens_frd_crossing_dms_and_speed_level() {
    let frd = RouteToken::parse("JFK180020").unwrap();
    assert_eq!(frd, RouteToken::Frd("JFK180020".to_owned()));
    assert!(frd.is_fix_or_point());

    let dms = RouteToken::parse("403823N0734644W").unwrap();
    assert_eq!(
        dms,
        RouteToken::LatLonDms {
            raw: "403823N0734644W".to_owned()
        }
    );
    assert!(dms.is_fix_or_point());
    assert!(RouteToken::parse("913823N0734644W").is_err());

    let cross_slash = RouteToken::parse("JFK180/DPK270").unwrap();
    assert_eq!(
        cross_slash,
        RouteToken::CrossingRadials {
            fix1: "JFK".to_owned(),
            radial1: 180,
            fix2: "DPK".to_owned(),
            radial2: 270,
            separator: '/',
        }
    );
    assert_eq!(cross_slash.to_icao(), "JFK180/DPK270");
    assert!(cross_slash.is_fix_or_point());

    let cross_star = RouteToken::parse("JFK180*DPK270").unwrap();
    assert_eq!(cross_star.to_icao(), "JFK180*DPK270");

    let cross_m = RouteToken::parse("JFK180/MVY270").unwrap();
    assert!(matches!(cross_m, RouteToken::CrossingRadials { .. }));

    let sl_cross = RouteToken::parse("JFK180/DPK270/N0120A070").unwrap();
    assert!(matches!(sl_cross, RouteToken::SpeedLevelChange { .. }));
    assert_eq!(sl_cross.to_icao(), "JFK180/DPK270/N0120A070");
    assert_eq!(sl_cross.point_only_for_navlog(), "JFK180/DPK270");

    let sl_k = RouteToken::parse("JFK180*DPK270/K0450S1010").unwrap();
    assert_eq!(sl_k.to_icao(), "JFK180*DPK270/K0450S1010");
    assert_eq!(sl_k.point_only_for_navlog(), "JFK180*DPK270");

    let sl_frd = RouteToken::parse("JFK180020/N0120A070").unwrap();
    assert_eq!(sl_frd.point_only_for_navlog(), "JFK180020");

    let sl_dms = RouteToken::parse("403823N0734644W/M082F350").unwrap();
    assert_eq!(sl_dms.point_only_for_navlog(), "403823N0734644W");

    assert!(RouteToken::parse("MSN/K0450").is_err());
}

#[test]
fn cruise_climb_rule_indicators_stay_and_global_airways() {
    let cc_bounded = RouteToken::parse("C/48N050W/M082F290F350").unwrap();
    assert!(cc_bounded.is_fix_or_point());
    assert_eq!(cc_bounded.to_icao(), "C/48N050W/M082F290F350");
    assert_eq!(cc_bounded.point_only_for_navlog(), "48N050W");

    let cc_plus = RouteToken::parse("C/JFK180020/N0250F180PLUS").unwrap();
    assert_eq!(cc_plus.to_icao(), "C/JFK180020/N0250F180PLUS");
    assert_eq!(cc_plus.point_only_for_navlog(), "JFK180020");

    let cc_cross = RouteToken::parse("C/JFK180/DPK270/N0250F180F240").unwrap();
    assert_eq!(cc_cross.point_only_for_navlog(), "JFK180/DPK270");

    for (raw, expected) in [
        ("VFR", RouteRuleIndicator::Vfr),
        ("IFR", RouteRuleIndicator::Ifr),
        ("GAT", RouteRuleIndicator::Gat),
        ("OAT", RouteRuleIndicator::Oat),
        ("IFPSTART", RouteRuleIndicator::IfpStart),
        ("IFPSTOP", RouteRuleIndicator::IfpStop),
    ] {
        let tok = RouteToken::parse(raw).unwrap();
        assert_eq!(tok, RouteToken::FlightRuleChange(expected));
        assert!(!tok.is_fix_or_point());
        let json = serde_json::to_string(&expected).unwrap();
        assert_eq!(
            serde_json::from_str::<RouteRuleIndicator>(&json).unwrap(),
            expected
        );
    }

    let stay = RouteToken::parse("STAY1/0030").unwrap();
    assert_eq!(
        stay,
        RouteToken::Stay {
            index: 1,
            duration_hhmm: "0030".to_owned(),
        }
    );
    assert!(!stay.is_fix_or_point());
    assert!(RouteToken::parse("STAY0/0030").is_err());
    assert!(RouteToken::parse("STAY1/0000").is_err());
    assert!(RouteToken::parse("STAY1/2400").is_err());

    let route = RouteField::parse(
        "SBJ STAY1/0030 VFR DCT KDOV IFR UL612 C/48N050W/M082F290F350 GAT OAT IFPSTART IFPSTOP",
    )
    .unwrap();
    assert_eq!(route.for_navlog_or_briefing(), "SBJ DCT KDOV UL612 48N050W");

    for awy in [
        "V3", "J80", "Q75", "T218", "TK10", "UL612", "UM860", "UA1", "B330", "L9", "M770", "Y24",
        "Z10", "NATA", "TRK1", "TRKA1", "N480",
    ] {
        assert_eq!(
            RouteToken::parse(awy).unwrap(),
            RouteToken::Airway(awy.to_owned()),
            "expected airway for {awy}"
        );
    }
    for ident in ["N51", "N07", "K70", "K51"] {
        assert_eq!(
            RouteToken::parse(ident).unwrap(),
            RouteToken::Identifier(ident.to_owned()),
            "expected identifier for {ident}"
        );
    }
    assert_eq!(
        RouteToken::parse("SR40").unwrap(),
        RouteToken::Mtr("SR40".to_owned())
    );
}

fn staged_draft_form() -> Result<FlightPlanFormState, String> {
    use FlightPlanFormAction as A;
    let auth = AuthSessionGate::Authenticated {
        user_id: UserId::new("u-1")?,
        expires_at_unix: Some(NOW + 3600),
    };
    let mut state = FlightPlanFormState::new(sample_record()?, auth, NOW);
    let actions = [
        A::DuplicateActiveToStandby {
            label: Some("Alt Route".into()),
        },
        A::SetStandbyRoute {
            value: "dct mxE q75".into(),
        },
        A::SetStandbyCruisingLevel {
            value: "F180".into(),
        },
        A::SetStandbyCruisingSpeed {
            value: "K0450".into(),
        },
        A::SetStandbyTotalEet {
            hhmm: "0230".into(),
        },
        A::SetStandbyDeparture {
            value: "KILG".into(),
        },
        A::SetStandbyDestination {
            value: "KPVD".into(),
        },
    ];
    for (idx, action) in actions.into_iter().enumerate() {
        state = state.reduce(action, NOW + 10 + i64::try_from(idx).unwrap_or(0));
    }
    Ok(state)
}

#[test]
fn standby_slot_draft_edit_diff_swap_and_discard() {
    let state = staged_draft_form().unwrap();
    assert!(state.has_standby);
    assert_eq!(state.record.plan.route_raw, "DCT SBJ V3");
    let lines = state.standby_diff_summary.join("\n");
    for label in ["Route: ", "Departure: ", "Destination: ", "Level: "] {
        assert!(lines.contains(label), "{label}");
    }
    assert!(lines.contains("Speed: ") && lines.contains("Time en route: "));

    let list = FlightPlanListView::from_records(std::slice::from_ref(&state.record), NOW + 16);
    assert!(list.items[0].has_standby);
    assert_eq!(list.items[0].standby_label.as_deref(), Some("Alt Route"));
    assert!(!list.items[0].standby_is_atc_amendment);

    let swapped = state.reduce(FlightPlanFormAction::SwapActiveAndStandby, NOW + 20);
    assert_eq!(swapped.record.plan.route_raw, "DCT MXE Q75");
    let slot = swapped.record.standby.as_ref().unwrap();
    assert_eq!(slot.source, StandbySlotSource::PilotDraft);
    assert_eq!(slot.label, "Previous Active");
    assert_eq!(slot.plan.route_raw, "DCT SBJ V3");

    let discarded = swapped.reduce(FlightPlanFormAction::DiscardStandby, NOW + 30);
    assert!(!discarded.has_standby);
    assert!(discarded.standby_diff_summary.is_empty());
}

#[test]
fn a_plan_is_titled_by_the_ends_it_has() {
    let title = |record: &FlightPlanRecord| {
        FlightPlanListView::from_records(std::slice::from_ref(record), NOW).items[0]
            .route_title
            .clone()
    };
    let mut record = sample_record().unwrap();
    record.plan.departure = Some(AerodromeLocation::parse("KEWR").unwrap());
    record.plan.destination = Some(AerodromeLocation::parse("KABE").unwrap());
    assert_eq!(title(&record), "KEWR → KABE");
    record.plan.destination = None;
    assert_eq!(title(&record), "From KEWR");
    record.plan.departure = None;
    assert_eq!(title(&record), "No route yet");
}

#[test]
fn standby_external_amendment_c18_lock_and_serde_backcompat() {
    let mut filed = sample_record().unwrap();
    mark_filed(&mut filed);
    let mut remote = filed.plan.clone();
    remote.flight_rules = FlightRules::Vfr;
    remote.route_raw = "DCT ENO V16".to_owned();
    remote.alternate_1 = Some(AerodromeLocation::parse("KPHL").unwrap());
    remote.alternate_2 = Some(AerodromeLocation::parse("KMHT").unwrap());
    remote.field18.rmk = Some("WX DEV".to_owned());

    let unchanged = filed.stage_external_amendment_in_standby(
        filed.plan.clone(),
        None,
        "No-op",
        None,
        NOW + 40,
    );
    assert!(unchanged.standby.is_none());

    let staged = filed.stage_external_amendment_in_standby(
        remote,
        None,
        "ATC Re-route",
        Some("Cleared via ENO".to_owned()),
        NOW + 50,
    );
    assert_eq!(staged.plan.route_raw, "DCT SBJ V3");
    assert_eq!(
        staged.standby.as_ref().unwrap().source,
        StandbySlotSource::AtcAmendment
    );
    let diffs = staged.standby_diff_summary();
    for prefix in [
        "Route:",
        "Alternate 1:",
        "Alternate 2:",
        "Other information:",
    ] {
        assert!(diffs.iter().any(|d| d.starts_with(prefix)));
    }
    if let FilingState::Filed(meta) = &staged.filing {
        assert_eq!(meta.last_synced_snapshot.route_raw, "DCT ENO V16");
    } else {
        panic!("expected filed state");
    }

    let list_atc = FlightPlanListView::from_records(std::slice::from_ref(&staged), NOW + 50);
    assert!(list_atc.items[0].standby_is_atc_amendment);

    let swapped_filed = staged.swap_active_and_standby(NOW + 55);
    assert_eq!(swapped_filed.plan.flight_rules, FlightRules::Ifr);
    assert_eq!(swapped_filed.plan.route_raw, "DCT ENO V16");

    let promoted = staged.promote_standby_to_active(NOW + 60);
    assert_eq!(promoted.plan.flight_rules, FlightRules::Ifr);
    assert_eq!(promoted.plan.route_raw, "DCT ENO V16");
    assert!(promoted.standby.is_none());

    let mut val = serde_json::to_value(&filed).unwrap();
    val.as_object_mut().unwrap().remove("standby");
    let decoded: FlightPlanRecord = serde_json::from_value(val).unwrap();
    assert!(decoded.standby.is_none());
}

#[test]
fn route_spec_for_slot_and_divert_to_alternate() {
    let mut rec = sample_record().unwrap();
    assert!(rec.route_spec_for_slot(PlanSlotId::Standby).is_none());
    assert!(rec.route_spec_for_slot(PlanSlotId::Alternate1).is_none());

    let active_spec = rec.route_spec_for_slot(PlanSlotId::Active).unwrap();
    assert_eq!(active_spec.route_raw, "DCT SBJ V3");
    assert_eq!(
        active_spec
            .destination
            .as_ref()
            .map(AerodromeLocation::as_str),
        Some("KBOS")
    );

    // Fallback DCT when only plan.alternate_1 is populated.
    rec.plan.alternate_1 = Some(AerodromeLocation::parse("KMHT").unwrap());
    let alt1_fallback = rec.route_spec_for_slot(PlanSlotId::Alternate1).unwrap();
    assert_eq!(alt1_fallback.departure, rec.plan.destination);
    assert_eq!(alt1_fallback.route_raw, "DCT");
    assert_eq!(alt1_fallback.cruising_speed, rec.plan.cruising_speed);
    assert_eq!(alt1_fallback.cruising_level, rec.plan.cruising_level);

    // Explicit alternate_2_route overrides speed/level/route_raw.
    rec.alternate_2_route = Some(AlternateRoutePlan {
        destination: AerodromeLocation::parse("KPVD").unwrap(),
        route_raw: "DCT PUT V16".to_owned(),
        cruising_level: Some(CruisingLevel::AltitudeHundredsFt(50)),
        cruising_speed: Some(CruisingSpeed::Knots(105)),
    });
    let alt2 = rec.route_spec_for_slot(PlanSlotId::Alternate2).unwrap();
    assert_eq!(alt2.route_raw, "DCT PUT V16");
    assert_eq!(alt2.cruising_level, CruisingLevel::AltitudeHundredsFt(50));
    assert_eq!(alt2.cruising_speed, CruisingSpeed::Knots(105));

    // divert_to_alternate never overwrites active plan and ignores Active/Standby.
    assert_eq!(rec.divert_to_alternate(PlanSlotId::Active, NOW + 5), rec);
    let diverted = rec.divert_to_alternate(PlanSlotId::Alternate2, NOW + 10);
    assert_eq!(diverted.plan.destination, rec.plan.destination);
    assert_eq!(diverted.plan.route_raw, "DCT SBJ V3");
    let slot = diverted.standby.as_ref().unwrap();
    assert_eq!(slot.source, StandbySlotSource::PilotDraft);
    assert_eq!(slot.label, "Divert Dest → KPVD");
    assert_eq!(slot.note, None);
    assert_eq!(slot.plan.departure, rec.plan.destination);
    assert_eq!(slot.plan.destination.as_ref().unwrap().as_str(), "KPVD");
    assert_eq!(slot.plan.route_raw, "DCT PUT V16");
    assert_eq!(
        slot.plan.cruising_level,
        CruisingLevel::AltitudeHundredsFt(50)
    );
    assert_eq!(slot.plan.cruising_speed, CruisingSpeed::Knots(105));
    let standby_spec = diverted.route_spec_for_slot(PlanSlotId::Standby).unwrap();
    assert_eq!(standby_spec.route_raw, "DCT PUT V16");
}

fn sample_nav_extensions() -> PlanNavExtensions {
    PlanNavExtensions {
        destination_runway: Some("22L".to_owned()),
        sid: Some(ProcedureIntent {
            airport_ident: "KDOV".to_owned(),
            procedure_ident: "DOV1".to_owned(),
            runway_transition: Some("RW01".to_owned()),
            enroute_transition: Some("ENO".to_owned()),
            is_vectors_to_final: false,
            include_missed_approach: false,
        }),
        star: None,
        approach: None,
        waypoint_overrides: vec![WaypointNavOverride {
            ident: "SBJ".to_owned(),
            altitude_constraint_raw: Some("AT 5000".to_owned()),
            fly_over: true,
            turn_direction: Some("R".to_owned()),
        }],
    }
}

#[test]
fn alternate_form_actions_nav_extensions_and_legacy_serde() {
    use FlightPlanFormAction as A;
    let mut rec = sample_record().unwrap();
    rec.nav_extensions = sample_nav_extensions();
    let auth = AuthSessionGate::Authenticated {
        user_id: UserId::new("u-1").unwrap(),
        expires_at_unix: Some(NOW + 3600),
    };
    let mut state = FlightPlanFormState::new(rec.clone(), auth, NOW);
    for (i, a) in [
        A::SetAlternate1 {
            value: "KMHT".into(),
        },
        A::SetAlternate1Route {
            value: "dct bos".into(),
        },
        A::SetAlternate2 {
            value: "KPVD".into(),
        },
        A::DivertToAlternate {
            slot: PlanSlotId::Alternate1,
            from_ppos: None,
        },
    ]
    .into_iter()
    .enumerate()
    {
        state = state.reduce(a, NOW + 1 + i64::try_from(i).unwrap_or(0));
    }
    assert_eq!(
        state
            .record
            .alternate_1_route
            .as_ref()
            .map(|r| r.route_raw.as_str()),
        Some("DCT BOS")
    );
    assert_eq!(
        state.record.standby.as_ref().unwrap().label,
        "Divert Dest → KMHT"
    );
    let cleared = state.reduce(
        A::SetAlternate1 {
            value: String::new(),
        },
        NOW + 5,
    );
    assert!(cleared.record.alternate_1_route.is_none());
    let mut legacy = serde_json::to_value(&rec).unwrap();
    for key in ["alternate_1_route", "alternate_2_route", "nav_extensions"] {
        legacy.as_object_mut().unwrap().remove(key);
    }
    let decoded: FlightPlanRecord = serde_json::from_value(legacy).unwrap();
    assert!(decoded.alternate_1_route.is_none() && decoded.alternate_2_route.is_none());
    assert_eq!(decoded.nav_extensions, PlanNavExtensions::default());
}
