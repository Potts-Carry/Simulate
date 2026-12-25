//! Integration tests for FRD, crossing radials, ICAO/ARINC coordinates, canonical ICAO route
//! formatting, `tokenize_route_tokens`, `find_airway_junction`, and standby GeoJSON emission.

use flightbag_core::waypoints::{
    KIND_AIRPORT, KIND_VOR, KIND_VORDME, KIND_VORTAC, SIMWPT02_MAGIC, SIMWPT02_VERSION, SimWptIndex,
};
use flightdeck_map::cifp::{CifpDatabase, tokenize_route_tokens};
use flightdeck_map::flight_plan::{
    FlightPlanAction, FlightPlanGeoJsonInput, FlightPlanState, FlightPlanWaypoint,
    LoadedProcedureSelection, WaypointAltitudeConstraint, WaypointKind, WaypointTurnDirection,
    WaypointTurnType, build_flight_plan_geojson, format_icao_route, normalize_ascii_route_ident,
    reduce,
};
use flightdeck_map::navdata::search::{parse_coordinate_or_pbd, search_nav_candidates};
use flightdeck_ownship::planet::PlanetaryReference;
use serde_json::Value;

fn push_simwpt02_row(out: &mut Vec<u8>, row: &(&str, u8, f64, f64, Option<i16>)) {
    let (ident, kind_code, lat, lon, mag_var_deg) = *row;
    out.extend_from_slice(&pad8(ident));
    out.push(kind_code);
    out.push(0); // name_len (falls back to ident)
    out.extend_from_slice(b"NY");
    out.extend_from_slice(&((lat * 1_000_000.0).round() as i32).to_le_bytes());
    out.extend_from_slice(&((lon * 1_000_000.0).round() as i32).to_le_bytes());
    out.extend_from_slice(&0_u32.to_le_bytes()); // str_off
    out.extend_from_slice(&0_u32.to_le_bytes()); // flags
    let aux0 = mag_var_deg.map_or(u16::MAX, |mv| (i32::from(mv) + 180) as u16);
    out.extend_from_slice(&aux0.to_le_bytes());
    out.extend_from_slice(&0_u16.to_le_bytes()); // aux1
}

fn wp(ident: &str, lat: f64, lon: f64, kind: WaypointKind) -> FlightPlanWaypoint {
    FlightPlanWaypoint {
        id: format!("id-{ident}"),
        point_key: String::new(),
        ident: ident.to_owned(),
        kind,
        name: ident.to_owned(),
        region: String::new(),
        latitude_deg: lat,
        longitude_deg: lon,
        altitude_datum_m: 0.0,
        runways: Vec::new(),
        airway_or_procedure_tag: String::new(),
        altitude_constraint_tag: String::new(),
        altitude_constraint: WaypointAltitudeConstraint::None,
        turn_type: WaypointTurnType::FlyBy,
        turn_direction: WaypointTurnDirection::Auto,
        procedure_role_tag: String::new(),
        is_missed_approach: false,
        icao_definition: None,
        speed_level_change: None,
        route_modifier: None,
        tot_utc_s: None,
        joins_procedure: false,
    }
}

fn pad8(s: &str) -> [u8; 8] {
    let mut out = [0_u8; 8];
    for (d, b) in out.iter_mut().zip(s.as_bytes().iter().copied()) {
        *d = b;
    }
    out
}

fn push_awy_fix(out: &mut Vec<u8>, ident: &str, lat: f64, lon: f64) {
    out.extend_from_slice(&pad8(ident));
    out.extend_from_slice(b"K6");
    out.push(1);
    out.push(0);
    out.extend_from_slice(&((lat * 1_000_000.0).round() as i32).to_le_bytes());
    out.extend_from_slice(&((lon * 1_000_000.0).round() as i32).to_le_bytes());
    out.extend_from_slice(&25_u16.to_le_bytes());
    out.extend_from_slice(&180_u16.to_le_bytes());
}

fn build_two_crossing_airways() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"FBCIFP01");
    out.extend_from_slice(&1_u32.to_le_bytes());
    out.extend_from_slice(b"2612");
    out.extend_from_slice(&2_u32.to_le_bytes()); // airways
    out.extend_from_slice(&6_u32.to_le_bytes()); // airway fixes
    out.extend_from_slice(&0_u32.to_le_bytes());
    out.extend_from_slice(&0_u32.to_le_bytes());
    out.extend_from_slice(&0_u32.to_le_bytes());
    out.extend_from_slice(&[0_u8; 12]);

    // V1: AAA - MID1 (south) - MID2 (north)
    out.extend_from_slice(&pad8("V1"));
    out.push(b'V');
    out.push(0);
    out.extend_from_slice(&3_u16.to_le_bytes());
    out.extend_from_slice(&0_u32.to_le_bytes());

    // V2: BBB - MID1 (south) - MID2 (north)
    out.extend_from_slice(&pad8("V2"));
    out.push(b'V');
    out.push(0);
    out.extend_from_slice(&3_u16.to_le_bytes());
    out.extend_from_slice(&3_u32.to_le_bytes());

    push_awy_fix(&mut out, "AAA", 39.0, -75.0);
    push_awy_fix(&mut out, "MID1", 40.0, -75.0);
    push_awy_fix(&mut out, "MID2", 42.0, -75.0);
    push_awy_fix(&mut out, "BBB", 40.0, -76.0);
    push_awy_fix(&mut out, "MID1", 40.0, -75.0);
    push_awy_fix(&mut out, "MID2", 42.0, -75.0);
    out
}

fn test_index() -> Result<SimWptIndex, String> {
    let mut rows: Vec<(&str, u8, f64, f64, Option<i16>)> = vec![
        ("JFK", KIND_VORDME, 40.6329, -73.7714, Some(-13)),
        ("DPK", KIND_VORTAC, 40.7917, -73.3036, Some(-13)),
        ("TST", KIND_AIRPORT, 41.0, -74.0, None),
        ("TST", KIND_VORTAC, 35.0, -80.0, Some(0)),
        ("TST", KIND_VORTAC, 40.0, -75.0, Some(0)),
        ("ALP", KIND_VOR, 0.0, 0.0, Some(0)),
        ("BET", KIND_VOR, 1.0, 1.0, Some(0)),
        ("NOW", KIND_VORDME, 40.6329, -73.7714, None),
        ("FAR", KIND_VOR, 0.0, 60.0, Some(0)),
    ];
    rows.sort_by(|a, b| a.0.cmp(b.0));
    let mut buf = Vec::new();
    buf.extend_from_slice(&SIMWPT02_MAGIC);
    buf.extend_from_slice(&SIMWPT02_VERSION.to_le_bytes());
    buf.extend_from_slice(&(rows.len() as u32).to_le_bytes());
    for row in &rows {
        push_simwpt02_row(&mut buf, row);
    }
    SimWptIndex::from_bytes(&buf).ok_or_else(|| "failed to build test SIMWPT02".to_owned())
}

#[test]
fn frd_prefers_navaid_disambiguates_by_near_and_preserves_token() -> Result<(), String> {
    let db = flightbag_airports::builtin();
    let planet = PlanetaryReference::earth_wgs84_egm96();
    let idx = test_index()?;

    let jfk = parse_coordinate_or_pbd("JFK180020", Some(&idx), db, &planet, None)
        .ok_or_else(|| "JFK180020".to_owned())?;
    assert_eq!(jfk.ident, "JFK180020");
    assert_eq!(jfk.tag_label, "JFK180020");
    assert_eq!(jfk.region, "FRD");
    assert!(jfk.name.starts_with("JFK R-180° · 20 NM ("));
    // True bearing = 180 + (-13) = 167 deg -> slightly east of due south (lon > -73.7714, lat < 40.6329)
    assert!(jfk.lat_deg < 40.6329 - 0.28 && jfk.lat_deg > 40.6329 - 0.36);
    assert!(jfk.lon_deg > -73.7714);

    // TST has Airport at (41,-74), VORTAC at (35,-80), VORTAC at (40,-75).
    // Near (40.1,-75.1), should prefer VORTAC at (40,-75) over Airport at (41,-74).
    let tst = parse_coordinate_or_pbd("TST000010", Some(&idx), db, &planet, Some((40.1, -75.1)))
        .ok_or_else(|| "TST000010".to_owned())?;
    assert_eq!(tst.ident, "TST000010");
    assert!(tst.name.starts_with("TST R-360° · 10 NM ("));
    assert!((tst.lat_deg - 40.1667).abs() < 0.02);
    assert!((tst.lon_deg + 75.0).abs() < 0.01);

    // Missing magvar falls back to WMM2025 (~-13 deg around JFK), matching JFK180020 closely.
    let now = parse_coordinate_or_pbd("NOW180020", Some(&idx), db, &planet, None)
        .ok_or_else(|| "NOW180020".to_owned())?;
    assert!((now.lat_deg - jfk.lat_deg).abs() < 0.02);
    assert!((now.lon_deg - jfk.lon_deg).abs() < 0.02);

    // Out-of-range distance 000 rejected; radial 361 rejected.
    assert!(parse_coordinate_or_pbd("JFK180000", Some(&idx), db, &planet, None).is_none());
    assert!(parse_coordinate_or_pbd("JFK361020", Some(&idx), db, &planet, None).is_none());

    // Search ranks FRD at tier 0.
    let hits = search_nav_candidates(&idx, db, &planet, "JFK180020", None, None, 5);
    assert_eq!(hits.first().map(|h| h.ident.as_str()), Some("JFK180020"));
    Ok(())
}

#[test]
fn crossing_radials_intersect_accurately_and_reject_invalid() -> Result<(), String> {
    let db = flightbag_airports::builtin();
    let planet = PlanetaryReference::earth_wgs84_egm96();
    let idx = test_index()?;

    // ALP (0,0) heading 000° (north) and BET (1,1) heading 270° (west) intersect at (1°N, 0°E).
    let slash = parse_coordinate_or_pbd("ALP000/BET270", Some(&idx), db, &planet, None)
        .ok_or_else(|| "ALP000/BET270".to_owned())?;
    assert_eq!(slash.ident, "ALP000/BET270");
    assert_eq!(slash.tag_label, "ALP000/BET270");
    assert_eq!(slash.region, "XRAD");
    assert!(slash.name.starts_with("ALP R-360° × BET R-270° ("));
    assert!((slash.lat_deg - 1.0).abs() < 1e-3);
    assert!(slash.lon_deg.abs() < 1e-3);

    let star = parse_coordinate_or_pbd("ALP360*BET270", Some(&idx), db, &planet, None)
        .ok_or_else(|| "ALP360*BET270".to_owned())?;
    assert_eq!(star.ident, "ALP360*BET270");
    assert_eq!(star.tag_label, "ALP360*BET270");
    assert!((star.lat_deg - 1.0).abs() < 1e-3);
    assert!(star.lon_deg.abs() < 1e-3);

    // Search ranks star-separated crossing radial at tier 0.
    let hits = search_nav_candidates(&idx, db, &planet, "ALP360*BET270", None, None, 5);
    assert_eq!(
        hits.first().map(|h| h.ident.as_str()),
        Some("ALP360*BET270")
    );

    // Real JFK180/DPK230 intersects south of JFK / west of DPK (while JFK180/DPK270 diverges north of JFK).
    let xrad = parse_coordinate_or_pbd("JFK180/DPK230", Some(&idx), db, &planet, None)
        .ok_or_else(|| "JFK180/DPK230".to_owned())?;
    assert_eq!(xrad.ident, "JFK180/DPK230");
    assert!(xrad.lat_deg < 40.6329 && xrad.lat_deg > 40.0);
    assert!(xrad.lon_deg < -73.3036 && xrad.lon_deg > -74.0);
    assert!(parse_coordinate_or_pbd("JFK180/DPK270", Some(&idx), db, &planet, None).is_none());

    // Diverging / behind station rays must return None.
    assert!(parse_coordinate_or_pbd("ALP180/BET270", Some(&idx), db, &planet, None).is_none());
    assert!(parse_coordinate_or_pbd("ALP000/BET090", Some(&idx), db, &planet, None).is_none());
    // Parallel rays must return None.
    assert!(parse_coordinate_or_pbd("ALP090/BET090", Some(&idx), db, &planet, None).is_none());
    // > 45 deg station separation rejected.
    assert!(parse_coordinate_or_pbd("ALP000/FAR270", Some(&idx), db, &planet, None).is_none());
    Ok(())
}

#[test]
fn icao_and_arinc_coordinate_formats_preserve_canonical_tokens() -> Result<(), String> {
    let db = flightbag_airports::builtin();
    let planet = PlanetaryReference::earth_wgs84_egm96();

    let cases: [(&str, f64, f64); 14] = [
        ("40N074W", 40.0, -74.0),
        ("4030S074E", -40.5, 74.0),
        ("40N07415E", 40.0, 74.25),
        ("4030N07415W", 40.5, -74.25),
        ("4030N/07415W", 40.5, -74.25),
        ("4030/07415", 40.5, -74.25),
        (
            "403823N0734644W",
            40.0 + 38.0 / 60.0 + 23.0 / 3600.0,
            -(73.0 + 46.0 / 60.0 + 44.0 / 3600.0),
        ),
        ("5030N", 50.0, -30.0),
        ("50N30", 50.0, -130.0),
        ("5030E", 50.0, 30.0),
        ("50E30", 50.0, 130.0),
        ("5030S", -50.0, 30.0),
        ("5030W", -50.0, -30.0),
        ("50S30", -50.0, 130.0),
    ];
    for (tok, exp_lat, exp_lon) in cases {
        let feat = parse_coordinate_or_pbd(tok, None, db, &planet, None)
            .ok_or_else(|| format!("missing coord for {tok}"))?;
        assert_eq!(feat.ident, tok, "token {tok}");
        assert_eq!(feat.tag_label, tok, "tag_label {tok}");
        assert!((feat.lat_deg - exp_lat).abs() < 1e-4, "lat for {tok}");
        assert!((feat.lon_deg - exp_lon).abs() < 1e-4, "lon for {tok}");
    }
    let w50 = parse_coordinate_or_pbd("50W30", None, db, &planet, None)
        .ok_or_else(|| "50W30".to_owned())?;
    assert!((w50.lat_deg + 50.0).abs() < 1e-4);
    assert!((w50.lon_deg + 130.0).abs() < 1e-4);
    Ok(())
}

fn sample_proc_sel(kind: u8, airport: &str, ident: &str, badge: &str) -> LoadedProcedureSelection {
    LoadedProcedureSelection {
        kind,
        airport_ident: airport.to_owned(),
        procedure_ident: ident.to_owned(),
        human_title: ident.to_owned(),
        short_badge: badge.to_owned(),
        runway_transition_ident: None,
        enroute_or_feeder_transition_ident: None,
        is_vectors_to_final: false,
        partial_start_fix_ident: None,
        partial_exit_fix_ident: None,
        include_missed_approach: false,
        is_partial: false,
        has_vector_legs: false,
        vtf_faf_ident: None,
        vtf_faf_lat_deg: None,
        vtf_faf_lon_deg: None,
        vtf_inbound_course_true_deg: None,
    }
}

#[test]
fn format_icao_route_handles_sid_airway_star_slc_modifiers_and_definitions() {
    let kewr = wp("KEWR", 40.6925, -74.1687, WaypointKind::Airport);
    let mut sid1 = wp("ELIOT", 40.70, -74.30, WaypointKind::Fix);
    sid1.airway_or_procedure_tag = "SID PORTT4".to_owned();
    let mut sid2 = wp("PORTT", 40.50, -74.60, WaypointKind::Fix);
    sid2.airway_or_procedure_tag = "SID PORTT4".to_owned();

    let mut awy1 = wp("PTW", 40.22, -75.56, WaypointKind::Vor);
    awy1.point_key = "cifp-awy:V3:PTW".to_owned();
    awy1.airway_or_procedure_tag = "V3".to_owned();
    let mut awy2 = wp("MXE", 39.92, -75.67, WaypointKind::Vor);
    awy2.point_key = "cifp-awy:V3:MXE".to_owned();
    awy2.airway_or_procedure_tag = "V3".to_owned();
    awy2.speed_level_change = Some("N0150A095".to_owned());

    let mut frd = wp("JFK180020", 40.30, -73.70, WaypointKind::Coordinate);
    frd.icao_definition = Some("JFK180020".to_owned());
    frd.route_modifier = Some("DCT".to_owned());

    let mut cruise = wp("48N050W", 48.0, -50.0, WaypointKind::Coordinate);
    cruise.speed_level_change = Some("C/M082F290F350".to_owned());

    let mut star1 = wp("LVZ", 41.27, -75.69, WaypointKind::Vor);
    star1.airway_or_procedure_tag = "STAR LENDY6".to_owned();
    let mut star2 = wp("LENDY", 40.92, -74.20, WaypointKind::Fix);
    star2.airway_or_procedure_tag = "STAR LENDY6".to_owned();

    let mut missed = wp("PATRN", 40.55, -74.22, WaypointKind::Fix);
    missed.is_missed_approach = true;
    let kjfk = wp("KJFK", 40.6398, -73.7789, WaypointKind::Airport);

    let dep_sel = sample_proc_sel(0, "KEWR", "PORTT4", "SID PORTT4");
    let arr_sel = sample_proc_sel(1, "KJFK", "LENDY6", "STAR LENDY6");
    let route = vec![
        kewr.clone(),
        sid1,
        sid2,
        awy1,
        awy2,
        frd,
        cruise,
        star1,
        star2,
        kjfk.clone(),
        missed,
    ];
    let fmt = format_icao_route(&route, Some(&dep_sel), Some(&arr_sel));
    assert_eq!(fmt.departure.as_deref(), Some("KEWR"));
    assert_eq!(fmt.destination.as_deref(), Some("KJFK"));
    assert_eq!(
        fmt.route_raw,
        "PORTT4 PORTT V3 MXE/N0150A095 DCT JFK180020 C/4800N05000W/M082F290F350 LVZ LENDY6"
    );
    assert_eq!(
        format_icao_route(&[kewr, kjfk], None, None).route_raw,
        "DCT"
    );
}

#[test]
fn tokenize_and_airway_junction_work_as_specified() -> Result<(), String> {
    assert_eq!(
        normalize_ascii_route_ident("jfk180*dpk270"),
        Some("JFK180*DPK270".to_owned())
    );
    assert_eq!(
        tokenize_route_tokens(&[
            "PORTT4.SBJ".to_owned(),
            "LVZ.LENDY6".to_owned(),
            "SBJ.V3.MXE".to_owned(),
            "40.58/-74.70".to_owned(),
            "DCT".to_owned(),
            "VFR".to_owned(),
            "IFR".to_owned(),
            "STAY1/0030".to_owned(),
            "JFK180/DPK270".to_owned(),
            "JFK180*DPK270".to_owned(),
            "SBJ/N0120A070".to_owned(),
            "C/48N050W/M082F290F350".to_owned(),
        ]),
        vec![
            "PORTT4",
            "SBJ",
            "LVZ",
            "LENDY6",
            "SBJ",
            "V3",
            "MXE",
            "40.58/-74.70",
            "DCT",
            "VFR",
            "IFR",
            "STAY1/0030",
            "JFK180/DPK270",
            "JFK180*DPK270",
            "SBJ/N0120A070",
            "C/48N050W/M082F290F350",
        ]
    );
    let db = CifpDatabase::from_bytes(build_two_crossing_airways())
        .ok_or_else(|| "crossing airways db".to_owned())?;
    assert_eq!(
        db.find_airway_junction("V1", "V2", Some((40.1, -75.0)))
            .as_deref(),
        Some("MID1")
    );
    assert_eq!(
        db.find_airway_junction("V1", "V2", Some((41.9, -75.0)))
            .as_deref(),
        Some("MID2")
    );
    Ok(())
}

#[test]
fn custom_ident_24_chars_preserved() {
    let state = FlightPlanState {
        waypoints: vec![wp("TMP", 40.5, -74.5, WaypointKind::Fix)],
        active_waypoint_index: 0,
        destination_runway: None,
        active_departure_procedure: None,
        active_arrival_procedure: None,
        active_approach_procedure: None,
        direct_to_origin: None,
        direct_to_intercept_deg: None,
        sequencing_suspended: false,
        active_hold: None,
        parallel_offset_nm: 0.0,
        route_revision: 0,
        body_radius_meters: 6_371_000.0,
    };
    let updated = reduce(
        state,
        FlightPlanAction::UpdateWaypointMetadata {
            id: "id-TMP".to_owned(),
            altitude_constraint: WaypointAltitudeConstraint::None,
            turn_type: WaypointTurnType::FlyBy,
            turn_direction: WaypointTurnDirection::Auto,
            custom_ident: Some("CUTOP180/SPARTA270".to_owned()),
            custom_kind: None,
        },
    );
    assert_eq!(
        updated.state.waypoints.first().map(|w| w.ident.as_str()),
        Some("CUTOP180/SPARTA270")
    );
}

#[test]
fn standby_and_alternate_geojson_emit() -> Result<(), String> {
    let s1 = wp("KEWR", 40.6925, -74.1687, WaypointKind::Airport);
    let s2 = wp("KJFK", 40.6398, -73.7789, WaypointKind::Airport);
    let geo_str = build_flight_plan_geojson(&FlightPlanGeoJsonInput {
        kml_coords: Vec::new(),
        waypoints: vec![s1.clone(), s2.clone()],
        active_waypoint_index: 1,
        body_radius_meters: 6_371_000.0,
        preview_primary: Vec::new(),
        preview_missed: Vec::new(),
        preview_points: Vec::new(),
        crossing_preview: None,
        standby_waypoints: vec![s1.clone(), s2.clone()],
        alternate1_waypoints: vec![
            s2.clone(),
            wp("KTEB", 40.8501, -74.0608, WaypointKind::Airport),
        ],
        alternate2_waypoints: vec![s2, wp("KPHL", 39.8719, -75.2411, WaypointKind::Airport)],
        corridor: None,
        direct_to_origin: None,
        direct_to_intercept_deg: None,
        active_hold: None,
        parallel_offset_nm: 0.0,
    });
    let geo: Value = serde_json::from_str(&geo_str).unwrap_or(Value::Null);
    let features = geo
        .get("features")
        .and_then(Value::as_array)
        .ok_or_else(|| "geojson features array".to_owned())?;
    let count = |kind: &str, alt_idx: Option<u64>| {
        features
            .iter()
            .filter(|f| {
                f.pointer("/properties/kind").and_then(Value::as_str) == Some(kind)
                    && alt_idx.is_none_or(|i| {
                        f.pointer("/properties/alternate_index")
                            .and_then(Value::as_u64)
                            == Some(i)
                    })
            })
            .count()
    };
    assert_eq!(count("active_leg", None), 1);
    assert_eq!(count("standby_leg", None), 1);
    assert_eq!(count("standby_waypoint", None), 2);
    assert_eq!(count("alternate_leg", Some(1)), 1);
    assert_eq!(count("alternate_waypoint", Some(1)), 2);
    assert_eq!(count("alternate_leg", Some(2)), 1);
    assert_eq!(count("alternate_waypoint", Some(2)), 2);
    Ok(())
}
