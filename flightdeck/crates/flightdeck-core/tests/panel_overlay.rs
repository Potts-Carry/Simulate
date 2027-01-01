//! Panel guidance must stay independent of the route and of device identification.
use flightdeck_core::connext::{apply_connext_event, decode_hex, encode_data_record};
use flightdeck_core::{
    ConnextIngestor, FlightDeckSession, OwnshipState, PlanetaryReference, TelemetrySourceMode,
    build_aircraft_state,
};
use indicate_instrument_state::NavFromTo;
use serde_json::Value;
type Test = Result<(), Box<dyn std::error::Error>>;

const OBS: &str = include_str!("../../flightdeck-link/fixtures/connext/obs.tsv");
const DTO: &str = include_str!("../../flightdeck-link/fixtures/connext/direct-to.tsv");
const BOXES: &str = include_str!("../../flightdeck-link/fixtures/connext/inventory-1006.tsv");

fn records(tsv: &str) -> impl Iterator<Item = Vec<u8>> + '_ {
    tsv.lines()
        .filter(|s| !s.starts_with('#'))
        .filter_map(|s| decode_hex(s.split_whitespace().last()?).ok())
}

fn session() -> Result<FlightDeckSession, flightdeck_core::FlightDeckError> {
    let mut panel = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    panel.set_source_mode(TelemetrySourceMode::ConnextLive);
    Ok(panel)
}

fn read(panel: &mut FlightDeckSession, record: &[u8]) -> Value {
    panel.ingest_connext_bytes(record, 850);
    panel.tick_connext(1000);
    serde_json::from_str(&panel.surveillance_and_panel_status_json()).unwrap_or_default()
}

fn leg(body: &[u8]) -> Vec<u8> {
    encode_data_record(12, 16, 80, 4096, body)
}

#[test]
fn measured_courses_and_clear() -> Test {
    let mut panel = session()?;
    let rmc = b"$GPRMC,120000,A,0000.0,N,00000.0,E,50,45,010126,012.1,W";
    read(&mut panel, &encode_data_record(12, 2, 32, 0, rmc));
    assert_eq!(records(OBS).count(), 4);
    for (record, expected) in records(OBS).zip([4., 51., 40., 287.9]) {
        let state = read(&mut panel, &record);
        let guide = &state
            .pointer("/panel_guidance")
            .cloned()
            .unwrap_or_default();
        assert_eq!(guide.pointer("/kind").cloned().unwrap_or_default(), "obs");
        assert!(
            (guide
                .pointer("/course_mag_deg")
                .cloned()
                .unwrap_or_default()
                .as_f64()
                .ok_or("variation")?
                - expected)
                .abs()
                < 0.1
        );
        assert!(
            state
                .pointer("/panel_active_leg")
                .cloned()
                .unwrap_or_default()
                .is_null()
        );
        assert_eq!(
            state
                .pointer("/panel_waypoints")
                .cloned()
                .unwrap_or_default(),
            serde_json::json!([])
        );
        assert_eq!(
            state
                .pointer("/panel_last_fpn_raw")
                .cloned()
                .unwrap_or_default(),
            ""
        );
        assert!(
            guide
                .pointer("/text")
                .cloned()
                .unwrap_or_default()
                .as_str()
                .is_some_and(|s| s.starts_with("OBS "))
        );
    }
    assert_eq!(
        read(&mut panel, &leg(b"FPN/RP"))
            .pointer("/panel_guidance/kind")
            .cloned()
            .unwrap_or_default(),
        "none"
    );
    Ok(())
}

#[test]
fn obs_north_displays_360_for_zero_and_rounded_magnetic_course() -> Test {
    let mut panel = session()?;
    let north = read(
        &mut panel,
        &leg(b"FPN/RP:ON:S08224E000000..FIX,N00000E000000"),
    );
    let rmc = b"$GPRMC,120000,A,0004.0,S,00000.0,E,50,0,010126,000.4,E";
    let rounded = read(&mut panel, &encode_data_record(12, 2, 32, 0, rmc));
    assert_eq!(
        north
            .pointer("/panel_guidance/course_true_deg")
            .and_then(Value::as_f64),
        Some(0.)
    );
    assert_eq!(
        rounded
            .pointer("/panel_guidance/course_mag_deg")
            .and_then(Value::as_f64),
        Some(359.6)
    );
    let labels = [&north, &rounded].map(|state| {
        state
            .pointer("/panel_guidance/text")
            .and_then(Value::as_str)
            .and_then(|text| text.split_once(" → "))
            .map(|(label, _)| label)
    });
    assert_eq!(labels, [Some("OBS 360°T"), Some("OBS 360°M")]);
    Ok(())
}

#[test]
fn true_course_without_variation_and_model_fallback() -> Test {
    let mut panel = session()?;
    let record = records(OBS).nth(1).ok_or("missing record")?;
    let state = read(&mut panel, &record);
    let guide = &state
        .pointer("/panel_guidance")
        .cloned()
        .unwrap_or_default();
    assert!(
        guide
            .pointer("/course_mag_deg")
            .cloned()
            .unwrap_or_default()
            .is_null()
    );
    assert_eq!(
        guide.pointer("/text").cloned().unwrap_or_default(),
        "OBS 039°T → N51"
    );
    let gga = b"$GPGGA,120000,1000.0,N,01000.0,E,1,9,1,100,M,0,M,,";
    let state = read(&mut panel, &encode_data_record(12, 0, 32, 0, gga));
    assert!(
        state
            .pointer("/panel_guidance/course_mag_deg")
            .cloned()
            .unwrap_or_default()
            .is_number()
    );
    Ok(())
}

#[test]
fn direct_to_boundaries_and_ordinary_leg() -> Test {
    let mut panel = session()?;
    let dto = records(DTO).next().ok_or("missing record")?;
    assert_eq!(
        read(&mut panel, &dto)
            .pointer("/panel_guidance/kind")
            .cloned()
            .unwrap_or_default(),
        "direct_to"
    );
    for nm in [499.5, 500.5] {
        let lon = (nm * 1852.0_f64 / 6_378_137.).to_degrees();
        let body = format!("FPN/RP:ON:N00000E000000..FIX,N00000E{lon:010.6}");
        assert_eq!(
            read(&mut panel, &leg(body.as_bytes()))
                .pointer("/panel_guidance/kind")
                .cloned()
                .unwrap_or_default(),
            "direct_to"
        );
    }
    let gga = b"$GPGGA,120000,0004.0,N,00000.0,E,1,9,1,100,M,0,M,,";
    read(&mut panel, &encode_data_record(12, 0, 32, 0, gga));
    let pair = leg(b"FPN/RP:ON:N00000E000000..FIX,N00000E008.3184");
    assert_eq!(
        read(&mut panel, &pair)
            .pointer("/panel_guidance/kind")
            .cloned()
            .unwrap_or_default(),
        "direct_to"
    );
    let normal = leg(b"FPN/RP:ON:AAA,N00000E000000:OF:FIX,N00000E008.3184");
    assert_eq!(
        read(&mut panel, &normal)
            .pointer("/panel_guidance/kind")
            .cloned()
            .unwrap_or_default(),
        "leg"
    );
    Ok(())
}

#[test]
fn obs_crosses_once_and_uses_signed_fix_plane() -> Test {
    let mut own = OwnshipState::default();
    let mut link = ConnextIngestor::new();
    let planet = PlanetaryReference::earth_wgs84_egm96();
    for event in link
        .ingest(&leg(b"FPN/RP:ON:N00000W008.3184..FIX,N00000E000000"), 0)
        .events
    {
        apply_connext_event(&mut own, &event, 0);
    }
    assert!(own.route.active_leg.is_none() && own.route.direct_to.is_none());
    for (idx, (lon, from)) in [
        ("001.0,W", false),
        ("000.001,E", false),
        ("001.0,E", true),
        ("000.001,W", true),
    ]
    .into_iter()
    .enumerate()
    {
        let body = format!("$GPGGA,12000{idx},0000.5,N,00{lon},1,9,1,100,M,0,M,,");
        link.ingest(&encode_data_record(12, 0, 32, 0, body.as_bytes()), 10);
        for event in link.tick(160).events {
            apply_connext_event(&mut own, &event, 10);
        }
        let nav = build_aircraft_state(&own, 10, &planet, false)
            .nav
            .data
            .ok_or("missing nav")?;
        assert_eq!(
            nav.fromto,
            if from { NavFromTo::From } else { NavFromTo::To }
        );
        assert!((nav.course_rad.to_degrees() - 90.).abs() < 0.001);
        assert!((nav.cdi_dots - 0.5).abs() < 0.01);
    }
    Ok(())
}

#[test]
fn inventory_is_not_device_information() -> Test {
    let mut panel = session()?;
    let device = |src, body: &[u8]| encode_data_record(12, src, 16, 0, body);
    read(
        &mut panel,
        &device(0, b"\0\x002.91\0TEST0001\0Panel\0Part\0"),
    );
    for record in [
        records(BOXES).next().ok_or("inventory")?,
        device(7, &[0; 5]),
        device(9, &[0; 34]),
        device(3, &[1]),
    ] {
        let state = read(&mut panel, &record);
        assert_eq!(
            state.pointer("/panel_model").cloned().unwrap_or_default(),
            "Panel"
        );
        assert_eq!(
            state
                .pointer("/panel_firmware")
                .cloned()
                .unwrap_or_default(),
            "2.91"
        );
        assert_eq!(
            state.pointer("/panel_part").cloned().unwrap_or_default(),
            "Part"
        );
        assert_eq!(
            state
                .pointer("/panel_inventory/0/model")
                .cloned()
                .unwrap_or_default(),
            "GTN 650"
        );
        assert_eq!(
            state
                .pointer("/panel_inventory/1/software")
                .cloned()
                .unwrap_or_default(),
            "3.41"
        );
    }
    assert_eq!(
        read(&mut panel, &device(9, &[0; 34]))
            .pointer("/panel_inventory_revision")
            .cloned()
            .unwrap_or_default(),
        1
    );
    assert_eq!(
        read(&mut panel, &device(9, &[1; 34]))
            .pointer("/panel_inventory_revision")
            .cloned()
            .unwrap_or_default(),
        2
    );
    Ok(())
}

#[test]
fn inventory_fails_closed() -> Test {
    let mut panel = session()?;
    let record = records(BOXES).next().ok_or("inventory")?;
    for len in [24, 23, 47, 48] {
        let previous = read(&mut panel, &record);
        let mut body = record.get(8..8 + len).ok_or("body")?.to_vec();
        if len == 48 {
            *body.get_mut(31).ok_or("model")? = 1;
        }
        let state = read(&mut panel, &encode_data_record(12, 6, 16, 0, &body));
        assert_eq!(
            state
                .pointer("/panel_inventory")
                .cloned()
                .unwrap_or_default(),
            if len == 24 {
                serde_json::json!([previous
                    .pointer("/panel_inventory/0")
                    .ok_or("first entry")?])
            } else {
                previous
                    .pointer("/panel_inventory")
                    .cloned()
                    .ok_or("prior list")?
            }
        );
        if len != 24 {
            assert_eq!(
                state.pointer("/panel_gps/issues/Invalid equipment list"),
                Some(&serde_json::json!(match len {
                    23 => 1,
                    47 => 2,
                    _ => 3,
                }))
            );
        }
    }
    Ok(())
}

#[test]
fn obs_instrument_variation_agrees_with_panel_rmc() -> Test {
    let planet = PlanetaryReference::earth_wgs84_egm96();
    let mut own = OwnshipState::default();
    let mut link = ConnextIngestor::new();
    let rmc = b"$GPRMC,120000,A,1000.0,N,01000.0,E,50,45,010126,012.1,W";
    let mut stream = encode_data_record(12, 2, 32, 0, rmc);
    stream.extend(records(OBS).nth(1).ok_or("OBS")?);
    for event in link
        .ingest(&stream, 100)
        .events
        .into_iter()
        .chain(link.tick(250).events)
    {
        apply_connext_event(&mut own, &event, 100);
    }
    own.refresh_geomag_on(world_core::DecimalYear(2026.), &planet);
    let state = build_aircraft_state(&own, 100, &planet, false);
    let variation = state
        .variation
        .data
        .ok_or("missing variation")?
        .east_positive_rad
        .to_degrees();
    assert!((variation + 12.1).abs() < 0.01);
    Ok(())
}

#[test]
fn fallback_aircraft_near_origin_is_direct_to() -> Test {
    let mut panel = session()?;
    panel.ingest_device_gnss(
        flightdeck_core::DeviceGnssSample {
            latitude_deg: 0.06667,
            longitude_deg: 0.,
            gnss_altitude_m: 100.,
            pressure_altitude_ft: None,
            vertical_speed_fpm: None,
            ground_speed_kt: None,
            ground_track_true_deg: None,
        },
        900,
    );
    let state = read(
        &mut panel,
        &leg(b"FPN/RP:ON:N00000E000000..FIX,N00000E008.3184"),
    );
    assert_eq!(
        state
            .pointer("/panel_guidance/kind")
            .and_then(Value::as_str),
        Some("direct_to")
    );
    Ok(())
}

#[test]
fn invalid_variation_uses_model() -> Test {
    let mut panel = session()?;
    let rmc = b"$GPRMC,120000,A,0000.0,N,00000.0,E,50,45,010126,999.9,W";
    read(&mut panel, &encode_data_record(12, 2, 32, 0, rmc));
    let record = records(OBS).next().ok_or("missing record")?;
    let state = read(&mut panel, &record);
    let angle = state
        .pointer("/panel_guidance/course_mag_deg")
        .and_then(Value::as_f64)
        .ok_or("model")?;
    let mut control = session()?;
    let gga = b"$GPGGA,120000,0000.0,N,00000.0,E,1,9,1,0,M,0,M,,";
    read(&mut control, &encode_data_record(12, 0, 32, 0, gga));
    let model = read(&mut control, &record);
    let expected = model
        .pointer("/panel_guidance/course_mag_deg")
        .and_then(Value::as_f64)
        .ok_or("model")?;
    assert!((angle - expected).abs() < 0.001);
    Ok(())
}

#[test]
fn external_gps_moves_overlay_across_live_source_change() -> Test {
    let mut panel = session()?;
    read(
        &mut panel,
        &leg(b"FPN/RP:ON:N00000W008.3184..FIX,N00000E000000"),
    );
    let _ = panel.ingest_xplane_udp_bytes(b"XGPSTest,-0.07,0,100,90,60", 1100);
    let before: Value = serde_json::from_str(&panel.surveillance_and_panel_status_json())?;
    assert_eq!(
        before.pointer("/panel_guidance/is_from"),
        Some(&Value::Bool(false))
    );
    panel.set_source_mode(TelemetrySourceMode::Gdl90Live);
    let _ = panel.ingest_xplane_udp_bytes(b"XGPSTest,0.07,0,100,90,60", 1200);
    let after: Value = serde_json::from_str(&panel.surveillance_and_panel_status_json())?;
    assert_eq!(
        after.pointer("/panel_guidance/is_from"),
        Some(&Value::Bool(true))
    );
    Ok(())
}
