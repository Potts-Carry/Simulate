//! End-to-end route ownership decisions at the Swift JSON boundary.
use flightdeck_core::{
    DeviceGnssSample, FlightDeckSession, PlanetaryReference, TelemetrySourceMode,
    connext::encode_data_record,
};
use serde_json::{Value, json};

type Test = Result<(), Box<dyn std::error::Error>>;
const A: &str = "FPN/RP:F:ALFA,N00000E000000";
const B: &str = "FPN/RP:F:BRAVO,N00000E001000";
const C: &str = "FPN/RP:F:CHARL,N00000E002000";
const HOLD: &str = ":H:ALFA,000,AA0000,000,R,000,0150,17,0";

fn session() -> Result<FlightDeckSession, flightdeck_core::FlightDeckError> {
    let mut s = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    s.set_source_mode(TelemetrySourceMode::ConnextLive);
    Ok(s)
}

fn rx(s: &mut FlightDeckSession, text: &str, now: u64) {
    s.ingest_connext_bytes(&encode_data_record(12, 2, 80, 4096, text.as_bytes()), now);
}

fn fix(name: &str, lon: u32) -> Value {
    json!({"ident":name,"lat":0,"lon":lon})
}

fn ask(s: &mut FlightDeckSession, now: u64, local: &Value, options: Value) -> Value {
    let mut request =
        json!({"local":local,"history":[],"automatic":true,"manual":false,"now_ms":now});
    if let (Some(obj), Some(extra)) = (request.as_object_mut(), options.as_object()) {
        obj.extend(extra.clone());
    }
    serde_json::from_str(&s.panel_sync_json(&request.to_string())).unwrap_or_default()
}

fn action(s: &mut FlightDeckSession, now: u64, options: Value) -> Value {
    ask(s, now, &json!([]), options).take_field("action")
}

trait Field {
    fn take_field(&self, name: &str) -> Value;
}
impl Field for Value {
    fn take_field(&self, name: &str) -> Value {
        self.get(name).cloned().unwrap_or_default()
    }
}

fn send(s: &mut FlightDeckSession, now: u64) -> Test {
    let _ = ask(s, now, &json!([]), json!({"send_check":true}));
    s.write_panel_flight_plan_json(r#"[{"ident":"BRAVO","lat":0,"lon":1}]"#)?;
    Ok(())
}

#[test]
fn preserve_both_visits_and_local_edits_across_panel_deletion() -> Test {
    let mut s = session()?;
    let old = format!("{A}:F:BRAVO,N00000E001000:F:ALFA,N00000E000000");
    rx(&mut s, &old, 1);
    assert_eq!(action(&mut s, 1, json!({})), "import");
    let (a, b, c) = (fix("ALFA", 0), fix("BRAVO", 1), fix("CHARL", 2));
    let local = json!([a, b, c, a]);
    rx(&mut s, &format!("{B}:F:ALFA,N00000E000000"), 2);
    let cut = ask(&mut s, 2, &local, json!({}));
    assert_eq!(cut.take_field("aside"), json!([0]));
    assert_eq!(cut.take_field("sources"), json!([1, 2, 3]));
    rx(&mut s, &old, 3);
    let back = ask(
        &mut s,
        3,
        &json!([b, c, a]),
        json!({"history":[a],"gaps":cut.get("gaps")}),
    );
    assert_eq!(back.take_field("sources"), json!([3, 0, 1, 2]));
    assert_eq!(back.take_field("aside"), json!([]));
    Ok(())
}

#[test]
fn base_distinguishes_a_pilot_deletion_from_a_new_panel_fix() -> Test {
    let mut s = session()?;
    rx(&mut s, &format!("{A}:F:BRAVO,N00000E001000"), 1);
    assert_eq!(action(&mut s, 1, json!({})), "import");
    rx(
        &mut s,
        &format!("{A}:F:BRAVO,N00000E001000:F:CHARL,N00000E002000"),
        2,
    );
    let updated = ask(&mut s, 2, &json!([fix("ALFA", 0)]), json!({}));
    assert_eq!(updated.take_field("panels"), json!([0, 2]));
    Ok(())
}

#[test]
fn order_context_beats_first_duplicate_and_reordering_keeps_names() -> Test {
    let mut s = session()?;
    let (a, b, c) = (fix("ALFA", 0), fix("BRAVO", 1), fix("CHARL", 2));
    rx(
        &mut s,
        &format!("{B}:F:ALFA,N00000E000000:F:CHARL,N00000E002000"),
        2,
    );
    let cut = ask(&mut s, 2, &json!([a, b, a, c]), json!({}));
    assert_eq!(cut.take_field("matches"), json!([1, 2, 3]));
    rx(
        &mut s,
        &format!("{C}:F:ALFA,N00000E000000:F:BRAVO,N00000E001000"),
        3,
    );
    let moved = ask(
        &mut s,
        3,
        &json!([b, a, c]),
        json!({"history":[a],"gaps":[0]}),
    );
    assert_eq!(moved.take_field("matches"), json!([2, 1, 0]));
    assert_eq!(moved.take_field("aside"), json!([3]));
    Ok(())
}

#[test]
fn offsets_and_coordinate_aliases_do_not_capture_another_named_fix() -> Test {
    for ident in ["ALFA -3", "ALFA +2.5", "OTHER"] {
        let mut s = session()?;
        rx(&mut s, A, 1);
        let p = json!([{"ident":ident,"coordinate":true,"lat":0,"lon":0.001}]);
        assert_eq!(
            ask(&mut s, 1, &p, json!({})).take_field("matches"),
            json!([null]),
            "{ident}"
        );
    }
    Ok(())
}

#[test]
fn unchanged_route_is_neither_acceptance_nor_a_reconnect_edit() -> Test {
    let mut s = session()?;
    rx(&mut s, B, 1);
    assert_eq!(action(&mut s, 1, json!({})), "import");
    send(&mut s, 2)?;
    rx(&mut s, B, 3);
    assert_eq!(action(&mut s, 3, json!({})), "waiting");
    assert_eq!(action(&mut s, 120002, json!({})), "choice");
    assert_eq!(action(&mut s, 120003, json!({"answer":"mine"})), "kept");
    s.reset_connext();
    rx(&mut s, B, 130000);
    assert_eq!(action(&mut s, 130000, json!({})), "keep");
    Ok(())
}

#[test]
fn timeout_and_answers_work_without_another_record() -> Test {
    for answer in ["mine", "panel"] {
        let mut s = session()?;
        rx(&mut s, A, 1000);
        send(&mut s, 2000)?;
        assert_eq!(action(&mut s, 121999, json!({})), "waiting");
        rx(&mut s, &format!("{A}{HOLD}"), 122000);
        assert_eq!(action(&mut s, 122000, json!({})), "choice");
        let chosen = if answer == "mine" { "kept" } else { "import" };
        assert_eq!(action(&mut s, 122001, json!({"answer":answer})), chosen);
        assert_eq!(action(&mut s, 250000, json!({})), "keep");
        let status: Value = serde_json::from_str(&s.surveillance_and_panel_status_json())?;
        assert_eq!(status.take_field("panel_route_tx_count"), 1);
        rx(&mut s, C, 250001);
        assert_eq!(action(&mut s, 250001, json!({})), "import");
    }
    Ok(())
}

#[test]
fn new_edit_cancels_wait_without_importing_old_panel() -> Test {
    let mut s = session()?;
    rx(&mut s, A, 1000);
    send(&mut s, 2000)?;
    assert_eq!(action(&mut s, 3000, json!({"edited":true})), "kept");
    s.reset_connext();
    rx(&mut s, A, 4000);
    assert_eq!(action(&mut s, 140000, json!({})), "keep");
    Ok(())
}

#[test]
fn confirm_actual_last_losses_with_age_even_after_reset() -> Test {
    for (suffix, loss) in [
        (HOLD, "HOLD at ALFA"),
        (":AP:R04", "approach R04"),
        (&format!("{HOLD}:AP:I19"), "HOLD at ALFA and approach I19"),
    ] {
        let mut s = session()?;
        rx(&mut s, &format!("{A}{suffix}"), 2000);
        let check =
            |s: &mut FlightDeckSession, t| ask(s, t, &json!([]), json!({"send_check":true}));
        let words =
            format!("Replaces the panel route, including {loss}. Panel altitudes may be lost.");
        assert_eq!(check(&mut s, 17000).take_field("warning"), words);
        s.reset_connext();
        assert_eq!(
            check(&mut s, 17001).take_field("warning"),
            format!("{words} Last panel route is over 15 s old.")
        );
    }
    let mut s = session()?;
    rx(&mut s, B, 2000);
    assert!(
        ask(&mut s, 2001, &json!([]), json!({"send_check":true}))
            .get("warning")
            .is_none()
    );
    Ok(())
}

#[test]
fn raw_send_cannot_write_a_hold() -> Test {
    let mut s = session()?;
    let raw = format!("FPN/RI:F:ALFA,N00000E000000{HOLD}");
    assert!(
        s.write_panel_flight_plan_json(&json!({"fpn_body":raw}).to_string())
            .is_err()
    );
    Ok(())
}

#[test]
fn no_import_on_reconnect_late_fragment_or_damaged_reply() -> Test {
    let mut s = session()?;
    rx(&mut s, A, 1);
    assert_eq!(action(&mut s, 1, json!({})), "import");
    s.reset_connext();
    rx(&mut s, A, 5);
    assert_eq!(action(&mut s, 5, json!({})), "keep");
    for report in [
        format!("{A}{HOLD}"),
        format!("{A}:F:"),
        format!("{C}:Q:BAD"),
        "FPN/RP:H:UNKNOWN".to_owned(),
    ] {
        rx(&mut s, &report, 6);
        assert_eq!(action(&mut s, 6, json!({})), "keep", "{report}");
    }
    rx(&mut s, C, 3);
    assert_eq!(action(&mut s, 7, json!({})), "keep");
    Ok(())
}

#[test]
fn interleaved_fragments_leg_and_hold_do_not_author_a_route() -> Test {
    for leg_first in [true, false] {
        let mut s = session()?;
        let old = format!("{A}:F:BRAVO,N00000E001000");
        rx(&mut s, &old, 2);
        assert_eq!(action(&mut s, 2, json!({})), "import");
        let leg = encode_data_record(
            12,
            16,
            80,
            4096,
            b"FPN/RP:ON:ALFA,N00000E000000:OF:BRAVO,N00000E001000",
        );
        let first = encode_data_record(4, 2, 80, 4096, A.as_bytes());
        let last = encode_data_record(
            8,
            2,
            80,
            4096,
            format!("{HOLD}:F:BRAVO,N00000E001000").as_bytes(),
        );
        let local = json!([fix("ALFA", 0), fix("BRAVO", 1)]);
        let frames = if leg_first {
            [leg, first, last]
        } else {
            [first, last, leg]
        };
        for frame in frames {
            for part in frame.chunks(3) {
                s.ingest_connext_bytes(part, 3);
                let d = ask(&mut s, 3, &local, json!({}));
                assert!(matches!(
                    d.get("action").and_then(Value::as_str),
                    Some("keep" | "activate")
                ));
            }
        }
        rx(&mut s, &format!("{C}:F:NOT.."), 5);
        assert_eq!(action(&mut s, 5, json!({})), "keep");
    }
    Ok(())
}

fn motion(s: &mut FlightDeckSession, at: u64, speed: f64) {
    s.ingest_device_gnss(
        DeviceGnssSample {
            latitude_deg: 0.,
            longitude_deg: 0.,
            gnss_altitude_m: 10.,
            pressure_altitude_ft: None,
            ground_speed_kt: Some(speed),
            ground_track_true_deg: Some(40.),
            vertical_speed_fpm: None,
        },
        at,
    );
}

#[test]
fn clear_protects_unknown_and_keeps_ground_metadata_for_undo() -> Test {
    let mut s = session()?;
    let local = json!([fix("ALFA", 0)]);
    rx(&mut s, A, 1);
    assert_eq!(action(&mut s, 1, json!({})), "import");
    rx(&mut s, "FPN/RP", 2);
    assert_eq!(
        ask(&mut s, 2, &local, json!({"manual":true})).take_field("action"),
        "empty_airborne"
    );
    for t in 1..=6 {
        motion(&mut s, t * 1000, 8.);
    }
    rx(&mut s, A, 6000);
    let _ = ask(&mut s, 6000, &local, json!({}));
    rx(&mut s, "FPN/RP", 6100);
    let cleared = ask(&mut s, 6100, &local, json!({}));
    assert_eq!(cleared.take_field("action"), "clear");
    assert_eq!(cleared.take_field("aside"), json!([0]));
    Ok(())
}

#[test]
fn only_a_confirmed_landing_ends_flight() -> Test {
    let mut s = session()?;
    let ended = |s: &FlightDeckSession| {
        serde_json::from_str::<Value>(&s.surveillance_and_panel_status_json())
            .unwrap_or_default()
            .take_field("panel_flight_end")
    };
    for t in 1..=6 {
        motion(&mut s, t * 1000, 85.);
    }
    for t in 7..=11 {
        motion(&mut s, t * 1000, 10.);
    }
    for t in 12..=17 {
        motion(&mut s, t * 1000, 90.);
    }
    assert_eq!(ended(&s), 0);
    for t in 18..=32 {
        motion(&mut s, t * 1000, 7.);
    }
    assert_eq!(ended(&s), 1);
    Ok(())
}

#[path = "panel_merge/sequences.rs"]
mod sequences;

#[test]
fn stale_snapshot_retries_against_the_current_plan() -> Test {
    let mut s = session()?;
    rx(&mut s, A, 1);
    let old = json!([fix("ALFA", 0)]);
    rx(&mut s, B, 2);
    let stale = ask(&mut s, 2, &old, json!({"rx":1}));
    assert_eq!(stale.take_field("action"), "retry");
    let current = json!([fix("CHARL", 2), fix("BRAVO", 1)]);
    let preview = ask(&mut s, 3, &old, json!({"rx":2,"preview":true}));
    assert_eq!(preview.take_field("aside"), json!([0]));
    let revised = ask(&mut s, 4, &current, json!({"rx":2}));
    assert_eq!(revised.take_field("sources"), json!([1]));
    assert_eq!(revised.take_field("aside"), json!([0]));
    Ok(())
}

#[test]
fn send_check_never_consumes_an_import() -> Test {
    let mut s = session()?;
    rx(&mut s, A, 1);
    assert_eq!(action(&mut s, 2, json!({"send_check":true})), "keep");
    assert_eq!(action(&mut s, 3, json!({})), "import");
    Ok(())
}

#[test]
fn warning_is_single_use_and_bound_to_the_latest_route() -> Test {
    let mut s = session()?;
    let write = r#"[{"ident":"BRAVO","lat":0,"lon":1}]"#;
    rx(&mut s, &format!("{C}:AP:I23"), 1);
    assert!(s.write_panel_flight_plan_json(write).is_err());
    let warning = ask(&mut s, 2, &json!([]), json!({"send_check":true})).take_field("warning");
    rx(&mut s, &format!("{A}{HOLD}"), 3);
    let change = ask(
        &mut s,
        4,
        &json!([]),
        json!({"send_check":true,"approved":warning}),
    );
    assert_ne!(change.get("warning"), Some(&warning));
    assert!(s.write_panel_flight_plan_json(write).is_err());
    let approved = ask(
        &mut s,
        5,
        &json!([]),
        json!({"send_check":true,"approved":change.get("warning")}),
    );
    assert!(approved.get("warning").is_none());
    assert_eq!(
        s.write_panel_flight_plan_json(write)?,
        [encode_data_record(
            12,
            1,
            80,
            4096,
            b"FPN/RI:F:BRAVO,N00000E001000"
        )]
    );
    assert!(s.write_panel_flight_plan_json(write).is_err());
    Ok(())
}

#[test]
fn named_constraint_survives_conflicting_wire_altitude() -> Test {
    let mut s = session()?;
    rx(
        &mut s,
        &format!("{A}:AL:3000:F:BRAVO,N00000E001000:AL:5500"),
        1,
    );
    let local = json!([{"ident":"ALFA","lat":0,"lon":0,"assigned":true},fix("BRAVO",1)]);
    let decision = ask(&mut s, 1, &local, json!({}));
    assert_eq!(decision.take_field("localAltitude"), json!([true, false]));
    Ok(())
}

#[path = "panel_merge/edges.rs"]
mod edges;

#[path = "panel_merge/review.rs"]
mod review;
