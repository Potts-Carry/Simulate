//! Route ownership, manual override, and ordered per-plan metadata decisions.
use flightdeck_core::{
    FlightDeckSession, PlanetaryReference, TelemetrySourceMode, connext::encode_data_record,
};
use serde_json::{Value, json};

type Test = Result<(), Box<dyn std::error::Error>>;
const OLD: &str = "FPN/RP:F:AAA,N00000E000000";
const SENT: &str = "FPN/RP:F:BBB,N00000E001000";
const OTHER: &str = "FPN/RP:F:CCC,N00000E002000";

fn session() -> Result<FlightDeckSession, flightdeck_core::FlightDeckError> {
    let mut s = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    s.set_source_mode(TelemetrySourceMode::ConnextLive);
    Ok(s)
}

fn receive(s: &mut FlightDeckSession, source: u8, body: &str) {
    s.ingest_connext_bytes(
        &encode_data_record(12, source, 80, 4096, body.as_bytes()),
        120_000,
    );
}

fn decide(s: &mut FlightDeckSession, local: Value, history: Value, manual: bool) -> Value {
    let request =
        json!({"now_ms":120000,"local":local,"history":history,"manual":manual,"automatic":true});
    serde_json::from_str(&s.panel_sync_json(&request.to_string())).unwrap_or_default()
}

fn action(s: &mut FlightDeckSession) -> Value {
    decide(s, json!([]), json!([]), false)
        .pointer("/action")
        .cloned()
        .unwrap_or_default()
}

fn ground_fix(s: &mut FlightDeckSession) {
    let fix = flightdeck_core::DeviceGnssSample {
        latitude_deg: 0.,
        longitude_deg: 0.,
        gnss_altitude_m: 0.,
        pressure_altitude_ft: None,
        vertical_speed_fpm: None,
        ground_speed_kt: Some(15.),
        ground_track_true_deg: Some(1.),
    };
    for t in 115..=120 {
        s.ingest_device_gnss(fix, t * 1000);
    }
}

fn send(s: &mut FlightDeckSession) -> Test {
    s.write_panel_flight_plan_json(r#"[{"ident":"BBB","lat":0,"lon":1}]"#)?;
    Ok(())
}

#[test]
fn old_route_waits_across_reset_until_echo_or_new_route() -> Test {
    let mut s = session()?;
    receive(&mut s, 2, OLD);
    assert_eq!(action(&mut s), "import");
    send(&mut s)?;
    for _ in 0..3 {
        s.reset_connext();
        assert_eq!(action(&mut s), "waiting");
        receive(&mut s, 2, OLD);
        assert_eq!(action(&mut s), "waiting");
    }
    receive(&mut s, 2, SENT);
    assert_eq!(action(&mut s), "confirmed");
    assert_eq!(action(&mut s), "keep");
    receive(&mut s, 2, OTHER);
    assert_eq!(action(&mut s), "import");
    send(&mut s)?;
    receive(&mut s, 2, OLD);
    assert_eq!(action(&mut s), "import");
    Ok(())
}

#[test]
fn empty_report_preserves_pending_send_on_ground_and_in_flight() -> Test {
    let mut sequences = Vec::new();
    for speed in [0, 80] {
        let mut s = session()?;
        let rmc = format!("$GPRMC,120000,A,0000.0,N,00000.0,E,{speed},45,010126,012.1,W");
        s.ingest_connext_bytes(&encode_data_record(12, 2, 32, 0, rmc.as_bytes()), 120_000);
        receive(&mut s, 2, OLD);
        assert_eq!(action(&mut s), "import");
        send(&mut s)?;
        let mut sequence = vec![action(&mut s)];
        for report in ["FPN/RP", OLD, SENT] {
            receive(&mut s, 2, report);
            sequence.push(action(&mut s));
        }
        sequences.push(sequence);
    }
    assert_eq!(
        sequences,
        [["waiting", "waiting", "waiting", "confirmed"]; 2]
    );
    Ok(())
}

#[test]
fn leg_and_direct_to_same_target_activate_once_per_command() -> Test {
    let mut s = session()?;
    let local = json!([{"ident":"AAA","lat":0,"lon":0},{"ident":"BBB","lat":0.5,"lon":0},
        {"ident":"CCC","lat":1,"lon":0}]);
    let leg = "FPN/RP:ON:AAA,N00000E000000:OF:BBB,N00300E000000";
    let dto = "FPN/RP:ON:N00001E000000..BBB,N00300E000000";
    let responses = [leg, leg, dto, dto, leg, leg].map(|report| {
        receive(&mut s, 16, report);
        decide(&mut s, local.clone(), json!([]), false)
    });
    let activate = json!({"action":"activate","index":1});
    let keep = json!({"action":"keep"});
    assert_eq!(
        responses,
        [
            activate.clone(),
            keep.clone(),
            activate.clone(),
            keep.clone(),
            activate,
            keep
        ]
    );
    Ok(())
}

#[test]
fn manual_get_ends_wait_and_airborne_empty_preserves_plan() -> Test {
    let mut s = session()?;
    receive(&mut s, 2, OLD);
    send(&mut s)?;
    assert_eq!(
        decide(&mut s, json!([]), json!([]), true)
            .pointer("/action")
            .cloned()
            .unwrap_or_default(),
        "import"
    );
    assert_eq!(action(&mut s), "keep");
    let rmc = b"$GPRMC,120000,A,0000.0,N,00000.0,E,41,45,010126,012.1,W";
    s.ingest_connext_bytes(&encode_data_record(12, 2, 32, 0, rmc), 120_000);
    receive(&mut s, 2, "FPN/RP");
    assert_eq!(action(&mut s), "empty_airborne");
    let mut ground = session()?;
    ground_fix(&mut ground);
    receive(&mut ground, 2, "FPN/RP");
    assert_eq!(action(&mut ground), "keep");
    receive(&mut ground, 2, OLD);
    assert_eq!(action(&mut ground), "import");
    receive(&mut ground, 2, "FPN/RP");
    assert_eq!(action(&mut ground), "clear");
    Ok(())
}

#[test]
fn guidance_alone_can_only_select_or_seed_empty_plan() -> Test {
    let mut s = session()?;
    ground_fix(&mut s);
    let local = json!([{"ident":"AAA","lat":0,"lon":0},{"ident":"CCC","lat":0,"lon":2}]);
    let dto = "FPN/RP:ON:N00000E000001..BBB,N00000E001000";
    receive(&mut s, 16, dto);
    assert_eq!(
        decide(&mut s, local.clone(), json!([]), false)
            .pointer("/action")
            .cloned()
            .unwrap_or_default(),
        "keep"
    );
    receive(&mut s, 16, "FPN/RP:ON:N00000E000001..CCC,N00000E002000");
    let active = decide(&mut s, local.clone(), json!([]), false);
    assert_eq!(
        active.pointer("/action").cloned().unwrap_or_default(),
        "activate"
    );
    assert_eq!(active.pointer("/index").cloned().unwrap_or_default(), 1);
    receive(&mut s, 16, "FPN/RP:ON:N33549W081012..N51,N40350W074442");
    receive(&mut s, 2, "FPN/RP");
    assert_eq!(
        decide(&mut s, local, json!([]), false)
            .pointer("/action")
            .cloned()
            .unwrap_or_default(),
        "keep"
    );
    receive(&mut s, 16, "FPN/RP");
    assert_eq!(action(&mut s), "keep");
    receive(&mut s, 16, dto);
    assert_eq!(action(&mut s), "seed");
    Ok(())
}

#[test]
fn matches_offset_and_rounded_coordinate_once_in_order() -> Test {
    let mut s = session()?;
    let local = json!([{"ident":"KHWV","lat":40.82167,"lon":-72.86667},
        {"ident":"CUSTOM","lat":0,"lon":1.001,"coordinate":true}]);
    receive(
        &mut s,
        2,
        "FPN/RP:F:KHWV,N40489W072559:F:KHWV,N40493W072520:F:N00000E001000:F:N00000E001000",
    );
    assert_eq!(
        decide(&mut s, local, json!([]), false)
            .pointer("/matches")
            .cloned()
            .unwrap_or_default(),
        json!([null, 0, 1, null])
    );
    Ok(())
}

#[test]
fn removed_point_can_return_only_from_supplied_plan_history() -> Test {
    let mut s = session()?;
    let old = json!([{"ident":"AAA","lat":0,"lon":0},{"ident":"BBB","lat":0,"lon":1}]);
    let local = json!([{"ident":"BBB","lat":0,"lon":1}]);
    receive(&mut s, 2, "FPN/RP:F:AAA,N00000E000000:F:BBB,N00000E001000");
    let restored = decide(&mut s, local.clone(), old, true);
    assert_eq!(
        restored.pointer("/matches").cloned().unwrap_or_default(),
        json!([1, 0])
    );
    assert_eq!(
        restored.pointer("/history").cloned().unwrap_or_default(),
        json!([1, 0])
    );
    assert_eq!(
        decide(&mut s, local, json!([]), true)
            .pointer("/matches")
            .cloned()
            .unwrap_or_default(),
        json!([null, 0])
    );
    Ok(())
}

#[test]
fn airborne_device_protects_plan_before_first_render() -> Test {
    let mut s = session()?;
    receive(&mut s, 2, OLD);
    assert_eq!(action(&mut s), "import");
    s.ingest_device_gnss(
        flightdeck_core::DeviceGnssSample {
            latitude_deg: 0.,
            longitude_deg: 0.,
            gnss_altitude_m: 100.,
            pressure_altitude_ft: None,
            vertical_speed_fpm: None,
            ground_speed_kt: Some(80.),
            ground_track_true_deg: Some(1.),
        },
        120_000,
    );
    receive(&mut s, 2, "FPN/RP");
    assert_eq!(action(&mut s), "empty_airborne");
    Ok(())
}

#[test]
fn automatic_empty_needs_current_ground_evidence() -> Test {
    let mut actions = Vec::new();
    for now in [None, Some(123000), Some(123001), Some(130000)] {
        let mut s = session()?;
        if now.is_some() {
            ground_fix(&mut s);
        }
        receive(&mut s, 2, OLD);
        assert_eq!(action(&mut s), "import");
        receive(&mut s, 2, "FPN/RP");
        let req = json!({"local":[],"history":[],"manual":false,"automatic":true,"now_ms":now.unwrap_or(120000)});
        let answer: Value = serde_json::from_str(&s.panel_sync_json(&req.to_string()))?;
        actions.push(answer.get("action").cloned().unwrap_or_default());
    }
    assert_eq!(
        actions,
        [
            "empty_airborne",
            "clear",
            "empty_airborne",
            "empty_airborne"
        ]
    );
    Ok(())
}
