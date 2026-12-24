use super::*;
use crate::navdata::simwpt::{NavPointKind, NavPointRecord};
use crate::navdata::symbology::{is_legacy_vot_record, select_viewport_features};

fn sample_record(
    ident: &str,
    kind: NavPointKind,
    state: &str,
    name: &str,
    lat_deg: f64,
    lon_deg: f64,
    aux0: u16,
) -> NavPointRecord {
    NavPointRecord {
        ident: ident.to_owned(),
        kind,
        state: state.to_owned(),
        name: name.to_owned(),
        lat_deg,
        lon_deg,
        flags: 0,
        aux0,
        aux1: 0,
    }
}

#[test]
fn legacy_vot_records_with_missing_magvar_are_filtered_out() {
    let real_sfo = sample_record(
        "SFO",
        NavPointKind::VorDme,
        "CA",
        "SAN FRANCISCO",
        37.619_485_13,
        -122.373_893_47,
        197,
    );
    let vot_sfo = sample_record(
        "SFO",
        NavPointKind::Vor,
        "CA",
        "SAN FRANCISCO",
        37.620_315_83,
        -122.365_646_3,
        0xFFFF,
    );
    let real_vor = sample_record(
        "SFO",
        NavPointKind::Vor,
        "CA",
        "SAN FRANCISCO",
        37.619_485_13,
        -122.373_893_47,
        197,
    );

    assert!(!is_legacy_vot_record(&real_sfo));
    assert!(is_legacy_vot_record(&vot_sfo));
    assert!(!is_legacy_vot_record(&real_vor));

    let db = flightbag_airports::builtin();
    let refs = [&real_sfo, &vot_sfo];
    let kept = select_viewport_features(&refs, 11.0, false, AeroChartStyle::Base, db);
    let sfo_navaids: Vec<_> = kept
        .into_iter()
        .filter(|f| f.ident == "SFO" && matches!(f.kind, NavPointKind::VorDme | NavPointKind::Vor))
        .collect();
    assert_eq!(sfo_navaids.len(), 1);
    let first = sfo_navaids.first();
    assert_eq!(first.map(|f| f.kind), Some(NavPointKind::VorDme));
    assert!(first.is_some_and(|f| (f.lon_deg - real_sfo.lon_deg).abs() < 1e-6));
}

#[test]
fn search_sort_prioritizes_exact_k_match_and_prefix_over_alias_fallback() {
    let db = flightbag_airports::builtin();
    let planet = PlanetaryReference::earth_wgs84_egm96();
    let near_kbwi = Some((39.175, -76.668));

    let palb = classify_record(
        &sample_record(
            "PALB",
            NavPointKind::Airport,
            "AK",
            "LARSEN BAY",
            57.535,
            -153.977,
            87,
        ),
        db,
        AeroChartStyle::Base,
    );
    let klns = classify_record(
        &sample_record(
            "KLNS",
            NavPointKind::Airport,
            "PA",
            "LANCASTER",
            40.122,
            -76.294,
            403,
        ),
        db,
        AeroChartStyle::Base,
    );
    let klnn = classify_record(
        &sample_record(
            "KLNN",
            NavPointKind::Airport,
            "OH",
            "LAKE COUNTY EXEC",
            41.684,
            -81.390,
            626,
        ),
        db,
        AeroChartStyle::Base,
    );

    let mut prefix_results = vec![palb.clone(), klnn.clone(), klns.clone()];
    search::sort_search_results(&mut prefix_results, "KLN", &planet, near_kbwi);
    let prefix_idents: Vec<&str> = prefix_results.iter().map(|f| f.ident.as_str()).collect();
    assert_eq!(prefix_idents, vec!["KLNS", "KLNN", "PALB"]);

    let mut three_letter = vec![palb, klnn, klns];
    search::sort_search_results(&mut three_letter, "LNS", &planet, near_kbwi);
    assert_eq!(three_letter.first().map(|f| f.ident.as_str()), Some("KLNS"));
}

#[test]
fn kil_prefix_ranks_nearby_fix_kilma_and_kilg_ahead_of_distant_kile() {
    let db = flightbag_airports::builtin();
    let planet = PlanetaryReference::earth_wgs84_egm96();
    // Reference near N51 (40.583, -74.736).
    let near_n51 = Some((40.583, -74.736));

    let kilma = classify_record(
        &sample_record("KILMA", NavPointKind::Fix, "NJ", "ZNY", 40.520, -74.380, 0),
        db,
        AeroChartStyle::Base,
    );
    let kilg = classify_record(
        &sample_record(
            "KILG",
            NavPointKind::Airport,
            "DE",
            "WILMINGTON",
            39.679,
            -75.607,
            80,
        ),
        db,
        AeroChartStyle::Base,
    );
    let kiln = classify_record(
        &sample_record(
            "KILN",
            NavPointKind::Airport,
            "OH",
            "WILMINGTON AIRPARK",
            39.428,
            -83.792,
            1077,
        ),
        db,
        AeroChartStyle::Base,
    );
    let kile = classify_record(
        &sample_record(
            "KILE",
            NavPointKind::Airport,
            "TX",
            "SKYLARK FLD",
            31.086,
            -97.686,
            848,
        ),
        db,
        AeroChartStyle::Base,
    );

    let mut matches = vec![kile, kiln, kilg, kilma];
    search::sort_search_results(&mut matches, "KIL", &planet, near_n51);
    let idents: Vec<&str> = matches.iter().map(|f| f.ident.as_str()).collect();
    assert_eq!(idents.first().copied(), Some("KILMA"));
    assert_eq!(idents.get(1).copied(), Some("KILG"));
    assert_eq!(idents.last().copied(), Some("KILE"));
}

#[test]
fn multi_format_coordinates_and_pbd_parse_cleanly() {
    let db = flightbag_airports::builtin();
    let planet = PlanetaryReference::earth_wgs84_egm96();

    let comma = search::parse_coordinate_or_pbd("38.39, -119.55", None, db, &planet, None)
        .expect("comma lat/lon");
    assert!((comma.lat_deg - 38.39).abs() < 1e-4);
    assert!((comma.lon_deg + 119.55).abs() < 1e-4);

    let dm = search::parse_coordinate_or_pbd("N38 23.4 W119 33.0", None, db, &planet, None)
        .expect("degrees decimal minutes");
    assert!((dm.lat_deg - 38.39).abs() < 1e-3);
    assert!((dm.lon_deg + 119.55).abs() < 1e-3);

    let dms = search::parse_coordinate_or_pbd("38°23'24\"N 119°33'00\"W", None, db, &planet, None)
        .expect("DMS");
    assert!((dms.lat_deg - 38.39).abs() < 1e-3);
    assert!((dms.lon_deg + 119.55).abs() < 1e-3);

    let pbd = search::parse_coordinate_or_pbd("KEWR090010", None, db, &planet, None)
        .expect("PBD 10 NM east of KEWR");
    assert!(pbd.lon_deg > -74.0 && pbd.lon_deg < -73.8);
}

#[test]
fn typed_coordinates_read_alike_in_every_client() {
    let read = |raw: &str| {
        let typed =
            search::parse_typed_coordinate(raw, true).unwrap_or_else(|| panic!("reads {raw}"));
        (typed.latitude_deg, typed.longitude_deg, typed.is_route_text)
    };
    for (raw, is_route_text) in [
        ("3851N07702W", true),
        ("3851N/07702W", true),
        ("3851/07702", true),
        (" 385100n0770200w ", true),
        ("N3851/W07702", false),
        ("N38 51 W077 02", false),
        ("38.85/-77.033333333", false),
        ("38\u{b0}51'00\"N 77\u{b0}02'00\"W", false),
    ] {
        let (lat, lon, route_text) = read(raw);
        assert!((lat - 38.85).abs() < 1e-8, "{raw}: {lat}");
        assert!((lon + 77.0 + 2.0 / 60.0).abs() < 1e-8, "{raw}: {lon}");
        assert_eq!(route_text, is_route_text, "{raw}");
    }
    for raw in [
        "",
        "KEWR",
        "N3861/W07702",
        "9100N07702W",
        "38.85",
        "JFK180020",
    ] {
        assert_eq!(search::parse_typed_coordinate(raw, true), None, "{raw}");
    }
}

#[test]
fn a_position_is_read_back_in_every_format_it_is_written_in() {
    let db = flightbag_airports::builtin();
    let earth = PlanetaryReference::earth_wgs84_egm96();
    for (lat, lon) in [
        (40.422957, -105.519251),
        (-33.946111, 151.177222),
        (0.0, 0.0),
        (-54.8, -68.3),
        (78.246, 15.4656),
        (60.29, 5.22),
    ] {
        for option in crate::coords::format_coordinate_options(lat, lon, true) {
            let typed = search::parse_typed_coordinate(&option.value, true)
                .unwrap_or_else(|| panic!("reads {}", option.value));
            // Hundredths of a degree are the coarsest that is written.
            assert!((typed.latitude_deg - lat).abs() < 0.006, "{}", option.value);
            assert!(
                (typed.longitude_deg - lon).abs() < 0.006,
                "{}",
                option.value
            );
            assert!(!typed.is_route_text, "{}", option.value);
            let found = search::parse_coordinate_or_pbd(&option.value, None, db, &earth, None)
                .unwrap_or_else(|| panic!("finds {}", option.value));
            assert_eq!(found.region, "COORD", "{}", option.value);
            assert_eq!(found.lat_deg, typed.latitude_deg, "{}", option.value);
        }
    }
}

#[test]
fn grid_references_do_not_take_the_place_of_other_text() {
    let db = flightbag_airports::builtin();
    let earth = PlanetaryReference::earth_wgs84_egm96();
    // A grid zone alone is also the identifier of an airport, a polar square that of a navaid, and
    // three letters with six digits are a point on a radial.
    for raw in [
        "47N",
        "BAL",
        "BAL180020",
        "BAL12180020",
        "BAL 180 020",
        "BAL361020",
        "ALLAN",
        "13TDE",
        "13TDE55",
        "13T DE 45 11",
    ] {
        assert_eq!(search::parse_typed_coordinate(raw, true), None, "{raw}");
        let found = search::parse_coordinate_or_pbd(raw, None, db, &earth, None);
        assert!(found.is_none_or(|f| f.region != "COORD"), "{raw}");
    }
    for (raw, is_south) in [
        ("BAL1218020020", true),
        ("B AL 180 020", true),
        ("13TDE180020", false),
        ("13T DE 180 020", false),
    ] {
        let typed =
            search::parse_typed_coordinate(raw, true).unwrap_or_else(|| panic!("reads {raw}"));
        assert_eq!(typed.latitude_deg < -80.0, is_south, "{raw}");
        // The text is no word of an ICAO route, so nothing may keep it as one.
        assert!(!typed.is_route_text, "{raw}");
    }
    let moon = PlanetaryReference::moon_iau();
    assert!(search::parse_coordinate_or_pbd("13TDE559748", None, db, &moon, None).is_none());
    assert_eq!(search::parse_typed_coordinate("13TDE559748", false), None);
}

#[test]
fn a_point_on_a_radial_without_its_station_says_so_and_goes_nowhere_else() {
    let db = flightbag_airports::builtin();
    let earth = PlanetaryReference::earth_wgs84_egm96();
    for raw in ["QQQ180020", "bal12180020", "BAL361020"] {
        let raw = raw.to_ascii_uppercase();
        assert!(
            search::parse_coordinate_or_pbd(&raw, None, db, &earth, None).is_none(),
            "{raw}"
        );
    }
    assert_eq!(
        search::describe_missing_station(" qqq180020 ", true).as_deref(),
        Some("QQQ180020 is a point on a radial of QQQ, which is not in the navigation data.")
    );
    let expired = search::describe_missing_station("BAL180020", false).expect("a radial");
    assert!(
        expired.contains("without current navigation data"),
        "{expired}"
    );
    for raw in [
        "BAL",
        "BAL361020",
        "13TDE180020",
        "BAL1218020020",
        "KEWR SBJ",
    ] {
        assert_eq!(search::describe_missing_station(raw, true), None, "{raw}");
    }
}

#[test]
fn coordinate_candidate_outranks_airport_matches() {
    let db = flightbag_airports::builtin();
    let planet = PlanetaryReference::earth_wgs84_egm96();
    let coord = search::parse_coordinate_or_pbd("40.58/-74.70", None, db, &planet, None)
        .expect("coordinate candidate");
    let klns = classify_record(
        &sample_record(
            "KLNS",
            NavPointKind::Airport,
            "PA",
            "LANCASTER",
            40.122,
            -76.294,
            403,
        ),
        db,
        AeroChartStyle::Base,
    );
    let mut mixed = vec![klns, coord];
    search::sort_search_results(&mut mixed, "40.58/-74.70", &planet, Some((39.175, -76.668)));
    assert_eq!(mixed.first().map(|f| f.tag_palette), Some("coord"));
}

#[test]
fn viewport_bbox_boosts_visible_candidate_ahead_of_closer_offscreen_match() {
    let db = flightbag_airports::builtin();
    let planet = PlanetaryReference::earth_wgs84_egm96();
    // Reference near N51 (40.583, -74.736).
    let near = Some((40.583, -74.736));
    // Slightly closer airport (~49 NM SW) outside the viewport.
    let closer_outside = classify_record(
        &sample_record(
            "KPHL",
            NavPointKind::Airport,
            "PA",
            "PHILADELPHIA",
            39.872,
            -75.241,
            36,
        ),
        db,
        AeroChartStyle::Base,
    );
    // Slightly farther airport (~55 NM NE) inside the viewport gets 0.7x effective-distance boost (~38.5 NM).
    let visible_inside = classify_record(
        &sample_record(
            "KHPN",
            NavPointKind::Airport,
            "NY",
            "WESTCHESTER",
            41.067,
            -73.708,
            439,
        ),
        db,
        AeroChartStyle::Base,
    );
    let mut ranked = vec![closer_outside, visible_inside];
    search::sort_search_results_with_viewport(
        &mut ranked,
        "K",
        &planet,
        near,
        Some((40.8, -74.2, 41.4, -73.3)),
    );
    assert_eq!(ranked.first().map(|f| f.ident.as_str()), Some("KHPN"));
}
