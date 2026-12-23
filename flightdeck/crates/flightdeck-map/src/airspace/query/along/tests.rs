use super::*;

fn hit(name: &str, class_code: &str, lower_ft: i32) -> InspectedAirspaceHit {
    InspectedAirspaceHit {
        airspace_key: name.to_owned(),
        ident: name.to_owned(),
        name: name.to_owned(),
        class_code: class_code.to_owned(),
        local_type: String::new(),
        lower_ft,
        upper_ft: 7_000,
        lower_datum: if lower_ft == 0 { "sfc" } else { "msl" }.to_owned(),
        upper_datum: "msl".to_owned(),
        lower_exclusive: false,
        upper_exclusive: false,
        lower_min_agl_ft: None,
        upper_min_agl_ft: None,
        altitude_summary: String::new(),
        agency: String::new(),
        hours: String::new(),
        is_enroute_blanket: false,
        center_lat: 0.0,
        center_lon: 0.0,
        frequencies: Vec::new(),
        remarks: String::new(),
        cruise_table: None,
        outline_geojson: String::new(),
    }
}

fn route(points: usize) -> Vec<RouteSample> {
    (0..points)
        .map(|nm| RouteSample {
            distance_nm: nm as f64,
            lat_deg: 40.0,
            lon_deg: -74.0,
        })
        .collect()
}

fn tenths(distance_nm: f64) -> f64 {
    (distance_nm * 10.0).round() / 10.0
}

fn spans(crossings: &[AirspaceCrossing]) -> Vec<(&str, f64, f64)> {
    crossings
        .iter()
        .map(|c| (c.name.as_str(), tenths(c.start_nm), tenths(c.end_nm)))
        .collect()
}

#[test]
fn overlapping_sectors_become_one_span_each() {
    let crossings = trace_crossings(&route(11), |s| {
        let mut hits = vec![hit("CORE", "B", 0)];
        hits.retain(|_| s.distance_nm <= 4.0);
        if (2.0..=8.0).contains(&s.distance_nm) {
            hits.push(hit("SHELF", "B", 3_000));
        }
        hits
    });
    assert_eq!(spans(&crossings), [("CORE", 0.0, 4.0), ("SHELF", 2.0, 8.0)]);
    assert_eq!(crossings[0].floor.msl_ft(500.0).round(), 500.0);
    assert_eq!(crossings[1].floor.msl_ft(500.0).round(), 3_000.0);
    assert_eq!(tenths(crossings[1].inside.distance_nm), 5.0);
}

#[test]
fn leaving_and_re_entering_makes_two_spans() {
    let crossings = trace_crossings(&route(10), |s| {
        let inside = s.distance_nm < 3.0 || s.distance_nm > 6.0;
        inside.then(|| hit("DELTA", "D", 0)).into_iter().collect()
    });
    assert_eq!(
        spans(&crossings),
        [("DELTA", 0.0, 3.0), ("DELTA", 6.0, 9.0)]
    );
}

#[test]
fn neighbouring_sectors_meet() {
    let crossings = trace_crossings(&route(6), |s| {
        let name = if s.distance_nm < 2.6 {
            "INNER"
        } else {
            "OUTER"
        };
        vec![hit(name, "B", 0)]
    });
    assert_eq!(
        spans(&crossings),
        [("INNER", 0.0, 2.6), ("OUTER", 2.6, 5.0)]
    );
    assert!(crossings[0].end_nm >= crossings[1].start_nm);
    assert!(crossings[0].end_nm - crossings[1].start_nm < 0.02);
}

#[test]
fn an_area_between_two_route_points_is_found() {
    let crossings = trace_crossings(&route(3), |s| {
        let inside = (1.3..1.6).contains(&s.distance_nm);
        inside.then(|| hit("SMALL", "P", 0)).into_iter().collect()
    });
    assert_eq!(spans(&crossings), [("SMALL", 1.3, 1.6)]);
}

#[test]
fn positions_cross_the_antimeridian_the_short_way() {
    let ends = [(0.0, 179.5), (60.0, -179.5)].map(|(distance_nm, lon_deg)| RouteSample {
        distance_nm,
        lat_deg: 0.0,
        lon_deg,
    });
    let quarter = position_at(&ends, 15.0).map(|sample| sample.lon_deg);
    assert_eq!(quarter, Some(179.75));
    let beyond = position_at(&ends, 45.0).map(|sample| sample.lon_deg);
    assert_eq!(beyond, Some(-179.75));
}

#[test]
fn class_e_and_blankets_are_not_reported() {
    let mut blanket = hit("ZNY", "A", 0);
    blanket.is_enroute_blanket = true;
    let crossings = trace_crossings(&route(3), |_| vec![hit("E5", "E", 700), blanket.clone()]);
    assert_eq!(crossings, []);
}

#[test]
fn a_long_route_is_looked_at_a_limited_number_of_times() {
    let mut seen = 0_usize;
    let crossings = trace_crossings(&route(1_002), |_| {
        seen = seen.wrapping_add(1);
        vec![hit("WIDE", "R", 0)]
    });
    assert!(seen as f64 <= MAX_STEPS + 1.0, "{seen}");
    assert_eq!(spans(&crossings), [("WIDE", 0.0, 1_001.0)]);
    assert_eq!(trace_crossings(&[], |_| Vec::new()), []);
}
