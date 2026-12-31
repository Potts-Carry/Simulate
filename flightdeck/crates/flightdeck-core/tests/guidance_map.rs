//! Read the complete display state through the same JSON bridge as both maps.
use flightdeck_core::connext::{
    device::{ConnextDeviceSession, DeviceAuthMode},
    encode_data_record,
};
use flightdeck_core::{
    DeviceGnssSample, FlightDeckSession, PlanetaryReference, TelemetrySourceMode,
};
use serde_json::Value;
type Test = Result<(), Box<dyn std::error::Error>>;
const OBS: &str = "FPN/RP:ON:N00000W008.3184..FIX,N00000E000000";
const NORTH: &str = "FPN/RP:ON:S08224E000000..FIX,N00000E000000";
const DTO: &str = "FPN/RP:ON:N00000W000010..FIX,N00000E000000";
const LEG: &str = "FPN/RP:ON:FIX,N00000E000000:OF:END,N01000E000000";
const HOLD: &str =
    "FPN/RP:F:FIX,N00000E000000:H:FIX,000,AA0000,000,R,000,0244,10,0:F:END,N01000E000000";
const ROUTE: &str = "FPN/RP:F:FIX,N00000E000000:F:END,N01000E000000";
fn frame(src: u8, msg: &str) -> Vec<u8> {
    encode_data_record(12, src, 80, 4096, msg.as_bytes())
}
fn session() -> Result<FlightDeckSession, flightdeck_core::FlightDeckError> {
    let mut s = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    s.set_source_mode(TelemetrySourceMode::ConnextLive);
    Ok(s)
}
fn connect(s: &mut FlightDeckSession, t: u64) {
    let mut d = ConnextDeviceSession::new(DeviceAuthMode::OpenSimulator);
    let mut bytes = d.start();
    for _ in 0..5 {
        bytes = d
            .ingest(&s.ingest_connext_bytes(&bytes, t).concat())
            .writes
            .concat();
    }
}
fn status(s: &FlightDeckSession, t: u64) -> Value {
    let v: Value =
        serde_json::from_str(&s.surveillance_and_panel_status_json_at(t)).unwrap_or_default();
    v.get("panel_guidance").cloned().unwrap_or_default()
}
fn fix(s: &mut FlightDeckSession, t: u64, lon: f64, kt: f64, track: f64) {
    s.ingest_device_gnss(
        DeviceGnssSample {
            latitude_deg: 0.,
            longitude_deg: lon,
            gnss_altitude_m: 100.,
            pressure_altitude_ft: None,
            vertical_speed_fpm: None,
            ground_speed_kt: Some(kt),
            ground_track_true_deg: Some(track),
        },
        t,
    );
}
#[test]
fn obs_extent_loss_age_and_replacement() -> Test {
    let mut s = session()?;
    fix(&mut s, 0, -1., 120., 90.);
    s.ingest_connext_bytes(&frame(16, OBS), 100);
    let g = status(&s, 100);
    assert_eq!(g["paused"], true);
    assert!((g["obs"]["inbound"][0]["lon"].as_f64().ok_or("extended")? + 1.).abs() < 1e-7);
    assert!(
        g["text"]
            .as_str()
            .is_some_and(|t| t.contains("°M") && t.ends_with(" TO"))
    );
    let lost = status(&s, 10100);
    for (key, sign) in [("inbound", -1.), ("outbound", 1.)] {
        let line = lost["obs"][key].as_array().ok_or("line")?;
        let end = if sign < 0. { line.first() } else { line.last() }.ok_or("end")?;
        let nm = end["lon"].as_f64().ok_or("lon")?.to_radians() * 6378137. / 1852.;
        assert!((nm - sign * 40.).abs() < 1e-6);
    }
    assert!(lost["is_from"].is_null());
    assert!(!lost["text"].as_str().ok_or("label")?.contains(" NM"));
    s.ingest_connext_bytes(&frame(2, ROUTE), 15000);
    assert_eq!(status(&s, 15099)["stale"], false);
    let old = status(&s, 15100);
    assert_eq!(old["stale"], true);
    assert!(old["text"].as_str().ok_or("age")?.ends_with("15 s ago"));
    assert_eq!(status(&s, 15099)["stale"], true);
    s.ingest_connext_bytes(&frame(16, NORTH), 15500);
    let new = status(&s, 15500);
    assert_ne!(new["obs"], old["obs"]);
    assert_eq!(new["stale"], false);
    s.ingest_connext_bytes(&frame(16, DTO), 16000);
    let dto = status(&s, 16000);
    assert_eq!(dto["kind"], "direct_to");
    assert!(dto["obs"].is_null());
    Ok(())
}
#[test]
fn unknown_fields_are_advisory_only() -> Test {
    let mut s = session()?;
    fix(&mut s, 0, 0., 120., 90.);
    s.ingest_connext_bytes(&frame(16, DTO), 0);
    for raw in [
        "001,AA0000,000,R,000,0244,10,0",
        "000,AA2000,000,R,000,0244,10,0",
        "000,AA0000,001,R,000,0244,10,0",
        "000,AA0000,000,L,000,0244,10,0",
        "000,AA0000,000,R,001,0244,10,0",
        "000,AA0000,000,R,000,0XYZ,10,0",
        "000,AA0000,000,R,000,0244,00,0",
        "000,AA0000,000,R,000,0244,10,1",
        "000,AA0000,000,R,000,0244,10,0,0",
        "000",
    ] {
        let msg = HOLD.replace("000,AA0000,000,R,000,0244,10,0", raw);
        s.ingest_connext_bytes(&frame(2, &msg), 100);
        let g = status(&s, 100);
        assert_eq!(g["hold"]["text"], "Hold at FIX, see panel", "{raw}");
        assert!(g["hold"]["track"].is_null());
        assert_eq!(g["paused"], true);
    }
    Ok(())
}
#[test]
fn track_size_is_stable_and_requires_fresh_speed() -> Test {
    let mut s = session()?;
    let rmc = b"$GPRMC,120000,A,0000.0,N,00000.0,E,119,90,010126,002.0,E";
    s.ingest_connext_bytes(&encode_data_record(12, 2, 32, 0, rmc), 0);
    s.tick_connext(150);
    s.ingest_connext_bytes(&frame(2, HOLD), 150);
    let h = status(&s, 150)["hold"].clone();
    assert!(
        h["text"]
            .as_str()
            .is_some_and(|t| t.contains("right · 1 min") && t.contains("entry"))
    );
    assert!(
        h["label"]
            .as_str()
            .is_some_and(|t| t.contains("approximate"))
    );
    let track = h["track"].as_array().ok_or("track")?;
    assert!(track.len() >= 32);
    assert_eq!(track.first(), track.last());
    let rmc = b"$GPRMC,120001,A,0000.0,N,00000.0,E,121,90,010126,002.0,E";
    s.ingest_connext_bytes(&encode_data_record(12, 2, 32, 0, rmc), 350);
    s.tick_connext(500);
    assert_eq!(status(&s, 500)["hold"]["track"], h["track"]);
    let rmc = b"$GPRMC,120002,A,0000.0,N,00000.0,E,170,90,010126,002.0,E";
    s.ingest_connext_bytes(&encode_data_record(12, 2, 32, 0, rmc), 850);
    s.tick_connext(1000);
    assert_ne!(status(&s, 1000)["hold"]["track"], h["track"]);
    assert!(status(&s, 8000)["hold"]["track"].is_null());
    Ok(())
}
#[test]
fn two_distinct_poll_answers_across_disconnect() -> Test {
    let mut s = session()?;
    connect(&mut s, 0);
    s.ingest_connext_bytes(&frame(2, HOLD), 10);
    s.ingest_connext_bytes(&frame(16, DTO), 100);
    assert!(!s.tick_connext(400).is_empty());
    s.ingest_connext_bytes(&frame(2, ROUTE), 410);
    s.ingest_connext_bytes(&frame(2, ROUTE), 1050);
    assert_eq!(status(&s, 1050)["paused"], true);
    s.reset_connext();
    connect(&mut s, 1200);
    s.ingest_connext_bytes(&frame(16, LEG), 1300);
    assert_eq!(status(&s, 1300)["paused"], false);
    assert!(status(&s, 1300)["hold"].is_object());
    assert!(!s.tick_connext(1600).is_empty());
    s.ingest_connext_bytes(&encode_data_record(4, 2, 80, 4096, b"FPN/RP:F:FIX,"), 1610);
    assert!(!s.tick_connext(2300).is_empty());
    s.ingest_connext_bytes(&encode_data_record(8, 2, 80, 4096, b"N00000E000000"), 2700);
    s.ingest_connext_bytes(&frame(2, ROUTE), 2700);
    s.ingest_connext_bytes(&frame(4, ROUTE), 2750);
    assert_eq!(status(&s, 2800)["paused"], false);
    assert!(status(&s, 2800)["hold"].is_object());
    assert!(!s.tick_connext(4300).is_empty());
    s.ingest_connext_bytes(&frame(2, ROUTE), 4400);
    let normal = status(&s, 4400);
    assert_eq!(normal["paused"], false);
    assert!(normal["hold"].is_null());
    Ok(())
}

#[test]
fn match_hold_against_local_order_without_editing_route() -> Test {
    let mut s = session()?;
    let point = serde_json::json!({"ident":"FIX","lat":0.,"lon":0.});
    let other = serde_json::json!({"ident":"FIX","lat":1.,"lon":0.});
    for (points, expected) in [
        (vec![&other, &point], Some(1)),
        (vec![&point, &other], Some(0)),
        (vec![&point, &point], None),
        (vec![&other], None),
    ] {
        let request = serde_json::json!({"hold_row":point,"manual":false,"automatic":false,"history":[],"local":points});
        let answer: Value = serde_json::from_str(&s.panel_sync_json(&request.to_string()))?;
        assert_eq!(answer.get("index").and_then(Value::as_u64), expected);
    }
    Ok(())
}

#[test]
fn leaving_hold_activates_next_leg_before_removing_annotation() -> Test {
    let mut s = session()?;
    connect(&mut s, 0);
    let request=serde_json::json!({"manual":false,"automatic":true,"history":[],"local":[{"ident":"END","lat":1.,"lon":0.}]}).to_string();
    s.ingest_connext_bytes(&frame(2, HOLD), 50);
    s.panel_sync_json(&request);
    s.ingest_connext_bytes(&frame(16, LEG), 100);
    let decision: Value = serde_json::from_str(&s.panel_sync_json(&request))?;
    assert_eq!(decision["action"], "activate");
    for t in [400, 1100] {
        s.tick_connext(t);
        s.ingest_connext_bytes(&frame(2, ROUTE), t + 1);
    }
    let decision: Value = serde_json::from_str(&s.panel_sync_json(&request))?;
    assert_eq!(decision["action"], "keep");
    Ok(())
}

#[test]
fn stale_hold_does_not_borrow_fresh_obs_time() -> Test {
    let mut s = session()?;
    s.ingest_connext_bytes(&frame(2, HOLD), 0);
    s.ingest_connext_bytes(&frame(16, OBS), 16000);
    let g = status(&s, 16000);
    assert_eq!(g["stale"], false);
    assert_eq!(g["hold"]["stale"], true);
    assert!(
        g["hold"]["text"]
            .as_str()
            .is_some_and(|t| t.ends_with("16 s ago"))
    );
    assert!(
        g["hold"]["label"]
            .as_str()
            .is_some_and(|t| t.ends_with("16 s ago"))
    );
    Ok(())
}

#[test]
fn replay_cannot_display_live_panel_guidance() -> Test {
    let mut s = session()?;
    s.ingest_connext_bytes(&frame(16, OBS), 100);
    s.ingest_connext_bytes(&frame(2, HOLD), 200);
    s.set_source_mode(TelemetrySourceMode::KmlReplay);
    let g = status(&s, 500);
    assert!(g["obs"].is_null() && g["hold"].is_null());
    s.set_source_mode(TelemetrySourceMode::ConnextLive);
    assert_eq!(status(&s, 600)["paused"], true);
    Ok(())
}
#[test]
fn a_broken_active_message_cannot_replace_or_refresh_obs() -> Test {
    let mut s = session()?;
    s.ingest_connext_bytes(&frame(16, OBS), 0);
    s.ingest_connext_bytes(&frame(16, "FPN/RP:ON:"), 14000);
    let g = status(&s, 15000);
    assert_eq!(g["kind"], "obs");
    assert_eq!(g["stale"], true);
    Ok(())
}

#[test]
fn far_abeam_does_not_extend_course_by_cross_track_error() -> Test {
    let mut s = session()?;
    fix(&mut s, 0, -1., 120., 0.);
    s.ingest_connext_bytes(&frame(16, NORTH), 0);
    let before = status(&s, 0);
    let mut sample = DeviceGnssSample {
        latitude_deg: -0.00001,
        longitude_deg: -1.,
        gnss_altitude_m: 100.,
        pressure_altitude_ft: None,
        vertical_speed_fpm: None,
        ground_speed_kt: Some(120.),
        ground_track_true_deg: Some(0.),
    };
    for lat in [-0.00001, 0.00001] {
        sample.latitude_deg = lat;
        s.ingest_device_gnss(sample, 100);
        let after = status(&s, 100);
        assert_eq!(after["obs"]["inbound"].as_array().map(Vec::len), Some(21));
        assert_eq!(after["is_from"], before["is_from"]);
    }
    Ok(())
}

#[test]
fn restart_keeps_only_the_unconfirmed_hold_until_polled() -> Test {
    let mut s = session()?;
    connect(&mut s, 0);
    s.ingest_connext_bytes(&frame(2, HOLD), 10);
    s.ingest_connext_bytes(&frame(16, OBS), 15);
    let first = status(&s, 20);
    assert_eq!(first["label"], "OBS 090°T");
    assert_eq!(
        first["hold"]["text"],
        "HOLD FIX · 244° inbound · right · 1 min"
    );
    let rmc = b"$GPRMC,120000,A,0000.0,N,00000.0,E,50,45,010126,012.1,W";
    s.ingest_connext_bytes(&encode_data_record(12, 2, 32, 0, rmc), 50);
    s.tick_connext(200);
    let mag = status(&s, 200);
    assert!(
        mag["hold"]["text"]
            .as_str()
            .is_some_and(|t| t.contains("244° inbound"))
    );
    assert_eq!(mag["label"], "OBS 102°M");
    connect(&mut s, 3200);
    let restart = status(&s, 3210);
    assert!(restart["obs"].is_null());
    assert_eq!(restart["paused"], false);
    assert!(s.tick_connext(3315).is_empty());
    s.ingest_connext_bytes(&frame(16, LEG), 3400);
    for (t, visible) in [(3700, true), (4400, false)] {
        assert!(!s.tick_connext(t).is_empty());
        s.ingest_connext_bytes(&frame(2, ROUTE), t + 5);
        assert_eq!(status(&s, t + 5)["hold"].is_object(), visible);
    }
    Ok(())
}

#[test]
fn hold_at_fourth_fix_pauses_only_on_target() -> Test {
    let mut s = session()?;
    s.ingest_connext_bytes(&frame(2,"FPN/RP:F:AAA,N03000E000000:F:BBB,N02000E000000:F:CCC,N01000E000000:F:FIX,N00000E000000:H:FIX,000,AA0000,000,R,000,0244,10,0"),0);
    for (leg, paused) in [
        ("FPN/RP:ON:AAA,N03000E000000:OF:BBB,N02000E000000", false),
        ("FPN/RP:ON:BBB,N02000E000000:OF:CCC,N01000E000000", false),
        ("FPN/RP:ON:CCC,N01000E000000:OF:FIX,N00000E000000", true),
        (DTO, true),
        (LEG, false),
    ] {
        s.ingest_connext_bytes(&frame(16, leg), 50);
        assert_eq!(status(&s, 50)["paused"], paused, "{leg}");
    }
    Ok(())
}
fn efb_pause(
    s: &mut FlightDeckSession,
    ident: &str,
    lat: f64,
    now: u64,
) -> Result<bool, Box<dyn std::error::Error>> {
    let query = serde_json::json!({"sequence_at":{"ident":ident,"lat":lat,"lon":0.},"now_ms":now,"manual":false,"automatic":false,"local":[],"history":[]});
    let answer: Value = serde_json::from_str(&s.panel_sync_json(&query.to_string()))?;
    Ok(answer
        .get("paused")
        .and_then(Value::as_bool)
        .ok_or("no sequencing decision")?)
}
#[test]
fn efb_target_matters_only_without_a_panel_target() -> Test {
    let mut s = session()?;
    s.ingest_connext_bytes(&frame(2, HOLD), 0);
    assert!(!efb_pause(&mut s, "END", 1., 10)?);
    assert!(!efb_pause(&mut s, "FIX", 1., 10)?);
    assert!(efb_pause(&mut s, "FIX", 0., 10)?);
    s.ingest_connext_bytes(&frame(16, LEG), 20);
    assert!(!efb_pause(&mut s, "FIX", 0., 20)?);
    s.ingest_connext_bytes(&frame(16, DTO), 30);
    assert!(efb_pause(&mut s, "END", 1., 30)?);
    s.reset_connext();
    assert!(!efb_pause(&mut s, "FIX", 0., 40)?);
    Ok(())
}
#[test]
fn stale_instructions_stay_visible_without_suspension() -> Test {
    for src in [2, 16] {
        let mut s = session()?;
        if src == 2 {
            s.ingest_connext_bytes(&frame(16, DTO), 100);
        }
        s.ingest_connext_bytes(&frame(src, if src == 2 { HOLD } else { OBS }), 100);
        assert_eq!(status(&s, 15099)["paused"], true);
        for t in [15100, 15099] {
            let g = status(&s, t);
            assert_eq!(g["paused"], false);
            assert_eq!(if src == 2 { &g["hold"] } else { &g }["stale"], true);
        }
    }
    Ok(())
}

#[test]
fn ambiguous_course_and_fractional_time() -> Test {
    let mut s = session()?;
    s.ingest_connext_bytes(&frame(2, &HOLD.replace(",10,", ",15,")), 0);
    let h = status(&s, 0)["hold"].clone();
    assert_eq!(h["text"], "HOLD FIX · 244° inbound · right · 1.5 min");
    assert_eq!(h["label"], "HOLD FIX · see panel for course");
    Ok(())
}
#[test]
fn uncertain_reference_shows_both_entries_but_no_path() -> Test {
    let mut s = session()?;
    s.ingest_connext_bytes(&frame(2, HOLD), 0);
    let rmc = b"$GPRMC,120000,A,0000.0,N,00000.0,E,120,58,010126,012.1,W";
    s.ingest_connext_bytes(&encode_data_record(12, 2, 32, 0, rmc), 50);
    s.tick_connext(200);
    let h = status(&s, 200)["hold"].clone();
    assert_eq!(
        h["text"],
        "HOLD FIX · 244° inbound · right · 1 min · Teardrop / Parallel entry"
    );
    assert_eq!(h["label"], "HOLD FIX · see panel for course");
    assert!(h["track"].is_null());
    Ok(())
}
