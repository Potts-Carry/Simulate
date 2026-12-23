use super::*;

/// 2026-12-23 09:15Z.
const NOW: i64 = 1_798_017_300;

fn relay() -> WxOrigin {
    WxOrigin::Relay {
        base_url: "https://relay.test".to_owned(),
    }
}

fn area() -> WxArea {
    WxArea::around(&[(40.69, -74.17), (40.58, -74.74)], 0.5).unwrap()
}

#[test]
fn an_area_snaps_outward_to_whole_degrees() {
    assert_eq!(
        area(),
        WxArea {
            west: -76.0,
            south: 40.0,
            east: -73.0,
            north: 42.0
        }
    );
    assert_eq!(WxArea::around(&[], 0.5), None);
    assert_eq!(WxArea::around(&[(40.0, -120.0), (40.0, -70.0)], 0.5), None);
}

#[test]
fn a_short_flight_gets_the_hours_around_it_from_the_newest_published_cycle() {
    let departure = NOW + 4 * 3_600; // 13:15Z
    let frames = aloft_frames(&relay(), area(), departure, departure + 25 * 60, NOW);
    let hours: Vec<i64> = frames
        .iter()
        .map(|f| f.valid_unix % 86_400 / 3_600)
        .collect();
    assert_eq!(hours, [13, 14]);
    // At 09:15Z the 06Z cycle is not complete yet, so 00Z comes first.
    let urls: Vec<&str> = frames[0].attempts.iter().map(|a| a.url.as_str()).collect();
    assert_eq!(
        urls,
        [
            "https://relay.test/v1/wx/aloft/gfs/20261223/00/013?west=-76&south=40&east=-73&north=42",
            "https://relay.test/v1/wx/aloft/gfs/20261222/18/019?west=-76&south=40&east=-73&north=42",
            "https://relay.test/v1/wx/aloft/gfs/20261222/12/025?west=-76&south=40&east=-73&north=42",
        ]
    );
}

#[test]
fn a_long_flight_widens_the_step_and_still_covers_the_arrival() {
    let frames = aloft_frames(&relay(), area(), NOW, NOW + 13 * 3_600, NOW);
    assert!(frames.len() <= 7, "{}", frames.len());
    assert!(frames[0].valid_unix <= NOW);
    assert!(frames.last().unwrap().valid_unix >= NOW + 13 * 3_600);
    assert!(
        frames
            .windows(2)
            .all(|w| w[1].valid_unix - w[0].valid_unix <= 6 * 3_600)
    );
}

#[test]
fn a_flight_beyond_the_forecast_has_no_requests() {
    let next_week = NOW + 7 * 86_400;
    assert!(aloft_frames(&relay(), area(), next_week, next_week + 3_600, NOW).is_empty());
}

#[test]
fn government_and_relay_requests_ask_for_the_same_forecast() {
    let direct = aloft_frames(&WxOrigin::Government, area(), NOW, NOW + 3_600, NOW);
    let url = &direct[0].attempts[0].url;
    for part in [
        "dir=%2Fgfs.20261223%2F00%2Fatmos",
        "file=gfs.t00z.pgrb2.0p25.f009",
        "&lev_850_mb=on",
        "&lev_0C_isotherm=on",
        "&var_HGT=on",
        "&leftlon=-76&rightlon=-73&toplat=42&bottomlat=40",
    ] {
        assert!(url.contains(part), "{part} missing from {url}");
    }
    assert!(!direct[0].attempts[0].needs_session);
    assert!(awc_request(&relay(), AwcProduct::Metar, area()).needs_session);
}

#[test]
fn the_awc_box_is_south_west_north_east() {
    let request = awc_request(&WxOrigin::Government, AwcProduct::Taf, area());
    assert_eq!(
        request.url,
        "https://aviationweather.gov/api/data/taf?format=json&bbox=40,-76,42,-73"
    );
}

#[test]
fn a_radar_tile_covers_its_mercator_square() {
    let request = radar_tile_request(&WxOrigin::Government, 1_798_016_698_000, 1, 0, 0);
    assert!(
        request
            .url
            .contains("bbox=-20037508.34,0.00,0.00,20037508.34"),
        "{}",
        request.url
    );
    assert!(request.url.contains("time=1798016698000"));
}

#[test]
fn frame_lists_from_both_origins_read_the_same() {
    let relay =
        br#"{"source":"NOAA/NWS MRMS","frames":[{"validUnixMs":1000},{"validUnixMs":2000}]}"#;
    let direct = br#"{"features":[{"attributes":{"idp_validtime":2000}},
        {"attributes":{"idp_validtime":1000}},{"attributes":{"idp_validtime":2000}}]}"#;
    assert_eq!(parse_radar_frames(relay), Some(vec![1000, 2000]));
    assert_eq!(parse_radar_frames(direct), Some(vec![1000, 2000]));
    assert_eq!(parse_radar_frames(br#"{"error":{"code":400}}"#), None);
}

#[test]
fn gairmet_requests_cover_the_flight_and_stop_at_the_last_snapshot() {
    let hours = |departure_h: f64, arrival_h: f64| -> Vec<String> {
        // 2026-12-23 09:15Z: the 09Z package is out.
        let now = 1_798_017_300;
        let at = |hours: f64| now + (hours * 3_600.0) as i64;
        gairmet_requests(&WxOrigin::Government, at(departure_h), at(arrival_h), now)
            .iter()
            .map(|request| request.url.rsplit('=').next().unwrap().to_owned())
            .collect()
    };
    // The 03Z package is still the newest certain one at 09:15Z minus the usual delay.
    let near = hours(0.5, 1.5);
    assert!(near.len() >= 2 && near.len() <= 3, "{near:?}");
    assert_eq!(hours(30.0, 31.0), Vec::<String>::new());
    assert_eq!(hours(0.0, 12.0).last().unwrap(), "12");
}

#[test]
fn a_flight_asks_for_every_product_the_desk_reads() {
    let query = FlightWeatherQuery {
        origin: WxOrigin::Government,
        points: vec![(40.6925, -74.1687), (40.5829, -74.7366)],
        airports: vec![(40.6925, -74.1687), (40.5829, -74.7366)],
        departure_unix: 1_798_028_400,
        arrival_unix: 1_798_029_400,
        now_unix: 1_798_017_300,
    };
    let downloads = flight_weather(&query);
    for product in [
        PlanningProduct::Observations,
        PlanningProduct::Forecasts,
        PlanningProduct::PilotReports,
        PlanningProduct::Sigmets,
        PlanningProduct::Gairmets,
        PlanningProduct::WindsAloft,
    ] {
        assert!(
            downloads
                .iter()
                .any(|download| download.product == product && !download.attempts.is_empty()),
            "{product:?}"
        );
    }
    let too_large = FlightWeatherQuery {
        points: vec![(40.0, -74.0), (51.0, 0.0)],
        ..query
    };
    assert_eq!(flight_weather(&too_large), []);
}

#[test]
fn station_rows_are_one_degree_high_and_reach_every_station_in_range() {
    let (newark, boston) = ((40.6925, -74.1687), (42.3630, -71.0064));
    let rows = WxArea::station_rows(&[newark, (40.5829, -74.7366), boston], 30.0);
    assert!(
        rows.iter().all(|row| row.north - row.south == 1.0),
        "{rows:?}"
    );
    let holds = |lat: f64, lon: f64| {
        rows.iter()
            .any(|r| (r.south..=r.north).contains(&lat) && (r.west..=r.east).contains(&lon))
    };
    for (lat, lon) in [newark, boston] {
        let east_deg = 0.5 / lat.to_radians().cos();
        for (north, east) in [
            (0.499, 0.0),
            (-0.499, 0.0),
            (0.0, east_deg),
            (0.0, -east_deg),
        ] {
            assert!(holds(lat + north, lon + east), "{lat} {lon} {north} {east}");
        }
    }
    // Neighbours share a request; Boston does not stretch one across the space between.
    assert_eq!(rows.iter().filter(|row| row.south == 40.0).count(), 1);
    assert!(
        rows.iter().all(|row| row.east - row.west <= 4.0),
        "{rows:?}"
    );
}
