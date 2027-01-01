use super::*;

fn hit(name: &str, class_code: &str, local_type: &str) -> InspectedAirspaceHit {
    InspectedAirspaceHit {
        airspace_key: name.to_owned(),
        ident: name.to_owned(),
        name: name.to_owned(),
        class_code: class_code.to_owned(),
        local_type: local_type.to_owned(),
        lower_ft: 0,
        upper_ft: 5_000,
        lower_datum: "sfc".to_owned(),
        upper_datum: "msl".to_owned(),
        lower_exclusive: false,
        upper_exclusive: false,
        lower_min_agl_ft: None,
        upper_min_agl_ft: None,
        altitude_summary: "Surface to 5,000 ft MSL".to_owned(),
        agency: String::new(),
        hours: String::new(),
        // As the regional overlays come, although they lie over every place.
        is_enroute_blanket: false,
        center_lat: 40.0,
        center_lon: -100.0,
        frequencies: Vec::new(),
        remarks: String::new(),
        cruise_table: None,
        outline_geojson: String::new(),
    }
}

fn severity(hits: &[InspectedAirspaceHit], rules: FlightRules) -> Option<Severity> {
    spot_airspace(hits, rules).map(|airspace| airspace.severity)
}

#[test]
fn airspace_over_every_place_is_nothing_to_act_on() {
    let everywhere = [
        hit("SALT LAKE CITY ARTCC", "ARTCC", "ARTCC_LOW"),
        hit("NEW YORK OCEANIC FIR", "FIR", "FIR_UNLIMITED"),
        hit("CONTIGUOUS U.S. ADIZ", "ADIZ", "ADIZ"),
        hit("BERLIN CLASS E5", "E", "CLASS_E5"),
        hit("CLASS A", "A", "CLASS_A"),
    ];
    for rules in [FlightRules::Vfr, FlightRules::Ifr] {
        assert_eq!(spot_airspace(&everywhere, rules), None);
    }
}

#[test]
fn only_airspace_that_calls_for_a_decision_is_a_caution() {
    for (class_code, local_type, vfr, ifr) in [
        ("MOA", "MOA", Some(Severity::Note), Some(Severity::Note)),
        ("B", "CLASS_B", Some(Severity::Note), None),
        ("D", "CLASS_D", Some(Severity::Note), None),
        (
            "R",
            "RESTRICTED",
            Some(Severity::Caution),
            Some(Severity::Caution),
        ),
        (
            "P",
            "PROHIBITED",
            Some(Severity::Stop),
            Some(Severity::Stop),
        ),
        ("TFR", "ACTIVE", Some(Severity::Stop), Some(Severity::Stop)),
        (
            "TFR",
            "SCHEDULED",
            Some(Severity::Caution),
            Some(Severity::Caution),
        ),
    ] {
        let found = [hit("HERE", class_code, local_type)];
        assert_eq!(severity(&found, FlightRules::Vfr), vfr, "{class_code}");
        assert_eq!(severity(&found, FlightRules::Ifr), ifr, "{class_code}");
    }
}

#[test]
fn the_most_serious_airspace_is_named_and_the_lowest_among_equals() {
    let here = [
        hit("DRIFTER LOW MOA", "MOA", "MOA"),
        hit("DRIFTER HIGH MOA", "MOA", "MOA"),
        hit("R-4808N", "R", "RESTRICTED"),
    ];
    let named = |hits: &[InspectedAirspaceHit]| {
        spot_airspace(hits, FlightRules::Vfr).map(|airspace| airspace.name)
    };
    assert_eq!(named(&here).as_deref(), Some("R-4808N"));
    assert_eq!(named(&here[..2]).as_deref(), Some("DRIFTER LOW MOA"));
}
