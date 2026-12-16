//! Regression tests for Kalaeloa PHJR NOTAM A0752/26 declared distances, zero vs unknown,
//! wingspan limits, and NOTAM-order invariance.

use flightdeck_briefing::{
    BriefingAirportInfo, BriefingAttentionItem, BriefingGeoLookup, BriefingHazardCategory,
    BriefingRunwayAdequacy, BriefingRunwaySegment, BriefingSeverity, NgbParseContext,
    RunwayEndAdequacy, RunwayOperationRequirements, assess_airport_runway_adequacy,
    assess_airport_runway_adequacy_with_requirements, build_prompt_bundle_with_runways,
    parse_attention_items, project_items,
};
use serde_json::json;

struct KalaeloaSingleLookup;

impl BriefingGeoLookup for KalaeloaSingleLookup {
    fn lookup_airport(&self, code: &str) -> Option<BriefingAirportInfo> {
        let up = code.to_ascii_uppercase();
        if !matches!(up.as_str(), "PHJR" | "JRF") {
            return None;
        }
        Some(BriefingAirportInfo {
            code: "PHJR".to_owned(),
            name: "Kalaeloa (John Rodgers Field)".to_owned(),
            latitude_deg: 21.3073,
            longitude_deg: -158.0703,
            elevation_m: 9.1,
            towered: true,
            runways: vec!["11/29".to_owned()],
            runway_segments: vec![BriefingRunwaySegment {
                end_a: "11".to_owned(),
                lon_a: -158.081,
                lat_a: 21.311,
                end_b: "29".to_owned(),
                lon_b: -158.059,
                lat_b: 21.303,
                // 8,365 ft physical length
                length_m: 8_365.0 / 3.280_84,
            }],
        })
    }

    fn lookup_point(&self, ident: &str) -> Option<(f64, f64)> {
        self.lookup_airport(ident)
            .map(|a| (a.latitude_deg, a.longitude_deg))
    }
}

struct KalaeloaFullLookup;

impl BriefingGeoLookup for KalaeloaFullLookup {
    fn lookup_airport(&self, code: &str) -> Option<BriefingAirportInfo> {
        let mut base = KalaeloaSingleLookup.lookup_airport(code)?;
        base.runways = vec!["04R/22L".to_owned(), "11/29".to_owned()];
        base.runway_segments.insert(
            0,
            BriefingRunwaySegment {
                end_a: "04R".to_owned(),
                lon_a: -158.074,
                lat_a: 21.300,
                end_b: "22L".to_owned(),
                lon_b: -158.060,
                lat_b: 21.314,
                length_m: 8_000.0 / 3.280_84,
            },
        );
        Some(base)
    }

    fn lookup_point(&self, ident: &str) -> Option<(f64, f64)> {
        self.lookup_airport(ident)
            .map(|a| (a.latitude_deg, a.longitude_deg))
    }
}

struct UnknownLengthLookup;

impl BriefingGeoLookup for UnknownLengthLookup {
    fn lookup_airport(&self, code: &str) -> Option<BriefingAirportInfo> {
        let mut base = KalaeloaSingleLookup.lookup_airport(code)?;
        if let Some(seg) = base.runway_segments.first_mut() {
            seg.length_m = 0.0;
        }
        Some(base)
    }

    fn lookup_point(&self, ident: &str) -> Option<(f64, f64)> {
        self.lookup_airport(ident)
            .map(|a| (a.latitude_deg, a.longitude_deg))
    }
}

fn notam_a0752_26() -> BriefingAttentionItem {
    BriefingAttentionItem {
        id: "JRF A0752/26".to_owned(),
        category: BriefingHazardCategory::ClosedUnsafeNotam,
        severity: BriefingSeverity::Warning,
        code: "PHJR".to_owned(),
        title: "JRF A0752/26".to_owned(),
        summary: "RWY 11/29 E 1090FT CLSD, RWY 11 TORA 4910 LDA 3910, RWY 29 TORA 3910 LDA 0".to_owned(),
        encoded_text: "!JRF A0752/26 PHJR RWY 11/29 E 1090FT CLSD DECLARED DIST: RWY 11 TORA 4910FT TODA 4910FT ASDA 4910FT LDA 3910FT. RWY 29 TORA 3910FT TODA 3910FT ASDA 3910FT LDA 0FT.".to_owned(),
        plain_text: String::new(),
        flight_category: None,
        latitude_deg: Some(21.3073),
        longitude_deg: Some(-158.0703),
        geometry: None,
        altitude_label: None,
        notam_keyword: Some("RWY".to_owned()),
        sections: vec!["ddntm".to_owned()],
        altitude: None,
        passing: None,
        effective: None,
    }
}

fn make_rwy_notam(id: &str, encoded: &str) -> BriefingAttentionItem {
    BriefingAttentionItem {
        id: id.to_owned(),
        category: BriefingHazardCategory::Notam,
        severity: BriefingSeverity::Caution,
        code: "PHJR".to_owned(),
        title: id.to_owned(),
        summary: encoded.to_owned(),
        encoded_text: encoded.to_owned(),
        plain_text: String::new(),
        flight_category: None,
        latitude_deg: Some(21.3073),
        longitude_deg: Some(-158.0703),
        geometry: None,
        altitude_label: None,
        notam_keyword: Some("RWY".to_owned()),
        sections: vec!["ntmarr".to_owned()],
        altitude: None,
        passing: None,
        effective: None,
    }
}

fn find_end<'a>(adeq: &'a BriefingRunwayAdequacy, end_name: &str) -> Option<&'a RunwayEndAdequacy> {
    adeq.runway_ends.iter().find(|e| e.end == end_name)
}

#[test]
fn kalaeloa_a0752_26_applies_declared_distances_per_end_and_op_and_updates_open_max_badge() {
    let ngb = json!({
        "ddntm": {
            "closedUnsafeNotam": [{
                "location": "JRF",
                "notamRecord": [{
                    "notamLocation": "PHJR",
                    "notamNumber": "A0752/26",
                    "notamKeyword": "RWY_NOTAM_KEYWORD",
                    "encodedText": notam_a0752_26().encoded_text,
                    "plainText": "Kalaeloa RWY 11/29 East 1090 ft closed with reduced declared distances."
                }]
            }]
        }
    });
    let ctx = NgbParseContext {
        key_airports: vec!["PHJR".to_owned()],
        flight_rules: None,
    };
    let items = parse_attention_items(&ngb, &ctx);
    let Some(adeq) =
        assess_airport_runway_adequacy("PHJR", &items, &KalaeloaSingleLookup, Some(6_000))
    else {
        panic!("missing PHJR adequacy");
    };

    // Must NOT report 7,275 ft or mark the entire airport closed (RWY 11 & RWY 29 TO remain usable).
    assert_eq!(adeq.open_runway_count, 1);
    assert_eq!(adeq.closed_runway_count, 0);
    assert_eq!(adeq.longest_open_runway_ft, 4_910);
    assert_eq!(adeq.longest_takeoff_ft, Some(4_910));
    assert_eq!(adeq.longest_landing_ft, Some(3_910));
    assert_eq!(adeq.meets_required_length, Some(false));
    assert_eq!(adeq.meets_takeoff_length, Some(false));
    assert_eq!(adeq.meets_landing_length, Some(false));

    let Some(end_11) = find_end(&adeq, "11") else {
        panic!("missing 11");
    };
    assert_eq!(end_11.effective_takeoff_ft, Some(4_910));
    assert_eq!(end_11.effective_landing_ft, Some(3_910));
    assert_eq!(end_11.meets_takeoff, Some(false));
    assert_eq!(end_11.meets_landing, Some(false));

    let Some(end_29) = find_end(&adeq, "29") else {
        panic!("missing 29");
    };
    assert_eq!(end_29.effective_takeoff_ft, Some(3_910));
    assert_eq!(end_29.effective_landing_ft, Some(0));
    assert_eq!(end_29.meets_takeoff, Some(false));
    assert_eq!(end_29.meets_landing, Some(false));

    let projected = project_items(
        &items,
        &[],
        &["PHJR".to_owned()],
        None,
        &KalaeloaSingleLookup,
    );
    let bundle = build_prompt_bundle_with_runways(
        "phjr-test",
        "PHJR",
        &projected,
        &["PHJR".to_owned()],
        Some(6_000),
        &KalaeloaSingleLookup,
        16,
    );
    let rwy_badges_ok = bundle
        .fallback_tour
        .stops
        .iter()
        .find(|s| s.id.starts_with("rwy-"))
        .is_some_and(|s| {
            s.factual_badges
                .contains(&"OPEN MAX TO 4910 / LDG 3910 FT".to_owned())
        });
    assert!(rwy_badges_ok, "stops: {:?}", bundle.fallback_tour.stops);
}

#[test]
fn kalaeloa_multi_runway_does_not_treat_11_29_as_second_8000ft_runway() {
    let items = vec![notam_a0752_26()];
    let Some(adeq) =
        assess_airport_runway_adequacy("PHJR", &items, &KalaeloaFullLookup, Some(6_000))
    else {
        panic!("missing PHJR full adequacy");
    };

    assert_eq!(adeq.open_runway_count, 2);
    assert_eq!(adeq.longest_open_runway_ft, 8_000);
    let Some(r11) = find_end(&adeq, "11") else {
        panic!("missing 11");
    };
    let Some(r29) = find_end(&adeq, "29") else {
        panic!("missing 29");
    };
    assert_eq!(r11.effective_takeoff_ft, Some(4_910));
    assert_eq!(r11.effective_landing_ft, Some(3_910));
    assert_eq!(r29.effective_takeoff_ft, Some(3_910));
    assert_eq!(r29.effective_landing_ft, Some(0));
    assert_eq!(r11.meets_takeoff, Some(false));
    assert_eq!(r11.meets_landing, Some(false));
    assert_eq!(r29.meets_takeoff, Some(false));
    assert_eq!(r29.meets_landing, Some(false));
    assert_eq!(
        find_end(&adeq, "04R").and_then(|e| e.meets_takeoff),
        Some(true)
    );
}

#[test]
fn distinguishes_explicit_zero_from_unknown_and_overlays_wingspan_restrictions() {
    let zero_only = make_rwy_notam("JRF-LDA0", "!JRF 12/001 PHJR RWY 29 LDA 0FT");
    let Some(unk) =
        assess_airport_runway_adequacy("PHJR", &[zero_only], &UnknownLengthLookup, Some(3_000))
    else {
        panic!("missing PHJR unknown length");
    };
    let Some(end_29_unk) = find_end(&unk, "29") else {
        panic!("missing 29");
    };
    let Some(end_11_unk) = find_end(&unk, "11") else {
        panic!("missing 11");
    };
    assert_eq!(end_29_unk.effective_landing_ft, Some(0));
    assert_eq!(end_29_unk.meets_landing, Some(false));
    assert_eq!(end_11_unk.effective_landing_ft, None);
    assert_eq!(end_11_unk.meets_landing, None);
    assert_eq!(unk.meets_landing_length, None);

    let items = vec![
        notam_a0752_26(),
        make_rwy_notam(
            "JRF-WS79",
            "!JRF 12/002 PHJR RWY 11/29 CLSD TO ACFT WINGSPAN GREATER THAN 79FT",
        ),
    ];

    let Some(unverified) = assess_airport_runway_adequacy_with_requirements(
        "PHJR",
        &items,
        &KalaeloaSingleLookup,
        RunwayOperationRequirements {
            required_takeoff_ft: Some(3_500),
            required_landing_ft: Some(3_500),
            aircraft_wingspan_ft: None,
        },
    ) else {
        panic!("missing unverified wingspan");
    };
    assert_eq!(unverified.open_runway_count, 1);
    assert_eq!(unverified.meets_required_length, None);

    let Some(fits_79) = assess_airport_runway_adequacy_with_requirements(
        "PHJR",
        &items,
        &KalaeloaSingleLookup,
        RunwayOperationRequirements {
            required_takeoff_ft: Some(3_500),
            required_landing_ft: Some(3_500),
            aircraft_wingspan_ft: Some(79),
        },
    ) else {
        panic!("missing 79ft wingspan");
    };
    assert_eq!(fits_79.meets_required_length, Some(true));

    let Some(blocked_95) = assess_airport_runway_adequacy_with_requirements(
        "PHJR",
        &items,
        &KalaeloaSingleLookup,
        RunwayOperationRequirements {
            required_takeoff_ft: Some(3_500),
            required_landing_ft: Some(3_500),
            aircraft_wingspan_ft: Some(95),
        },
    ) else {
        panic!("missing 95ft wingspan");
    };
    assert_eq!(blocked_95.open_runway_count, 0);
    assert_eq!(blocked_95.closed_runway_count, 1);
    assert_eq!(blocked_95.meets_required_length, Some(false));
}

#[test]
fn notam_ordering_does_not_change_runway_adequacy_or_open_max_badge() {
    let a0752 = notam_a0752_26();
    let stricter_partial = make_rwy_notam("JRF-E1500", "!JRF 12/010 PHJR RWY 11/29 E 1500FT CLSD");
    let stricter_lda = make_rwy_notam("JRF-LDA35", "!JRF 12/011 PHJR RWY 11 LDA 3500FT");
    let wingspan = make_rwy_notam(
        "JRF-WS79",
        "!JRF 12/012 PHJR RWY 11/29 WINGSPAN GREATER THAN 79FT PROHIBITED",
    );

    let req = RunwayOperationRequirements {
        required_takeoff_ft: Some(4_500),
        required_landing_ft: Some(3_600),
        aircraft_wingspan_ft: Some(65),
    };

    let order_a = vec![
        a0752.clone(),
        stricter_partial.clone(),
        stricter_lda.clone(),
        wingspan.clone(),
    ];
    let order_b = vec![wingspan, stricter_lda, stricter_partial, a0752];

    let Some(adeq_a) = assess_airport_runway_adequacy_with_requirements(
        "PHJR",
        &order_a,
        &KalaeloaSingleLookup,
        req,
    ) else {
        panic!("missing order A");
    };
    let Some(adeq_b) = assess_airport_runway_adequacy_with_requirements(
        "PHJR",
        &order_b,
        &KalaeloaSingleLookup,
        req,
    ) else {
        panic!("missing order B");
    };
    assert_eq!(adeq_a, adeq_b);
    assert_eq!(adeq_a.longest_takeoff_ft, Some(4_910));
    assert_eq!(adeq_a.longest_landing_ft, Some(3_500));
    assert_eq!(adeq_a.meets_takeoff_length, Some(true));
    assert_eq!(adeq_a.meets_landing_length, Some(false));
    assert_eq!(adeq_a.meets_required_length, Some(false));
}
