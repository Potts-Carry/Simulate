//! Pilot-visible states on the same session used by the controller.
use super::*;

const AB: &str = "FPN/RP:F:ALFA,N00000E000000:F:BRAVO,N00000E001000";
const BAD: &str = "FPN/RP:F:DELTA,N00000E003000:XYZ:123";
const ALERT: &str = "Panel route can't be read. Check the panel.";
const WARNING: &str = "Replaces a panel route this app can't read.";

fn status(s: &FlightDeckSession) -> Value {
    serde_json::from_str(&s.surveillance_and_panel_status_json()).unwrap_or_default()
}

fn comparison(s: &mut FlightDeckSession, local: &Value) -> Value {
    let v = ask(s, 5, local, json!({"compare":true}));
    assert_eq!(v.take_field("action"), "keep");
    v
}

fn edited() -> Value {
    json!([fix("ALFA", 0), fix("CHARL", 2)])
}

#[test]
fn comparison_is_read_only_and_counts_visits_in_both_directions() -> Test {
    let mut s = session()?;
    rx(&mut s, AB, 1);
    let v = comparison(&mut s, &edited());
    assert_eq!(v.take_field("same"), false);
    assert_eq!(
        v.take_field("difference"),
        "Differs from panel: +CHARL, −BRAVO"
    );
    let a = fix("ALFA", 0);
    for n in 1..=7 {
        let mut local = vec![a.clone()];
        local.extend((1..=n).map(|i| fix(&format!("PT{i}"), i)));
        local.push(a.clone());
        let report = comparison(&mut s, &json!(local));
        let expected = match n {
            1 => "Differs from panel: +PT1, +ALFA, −BRAVO".to_owned(),
            2 => "Differs from panel: +PT1, +PT2, +ALFA and 1 more".to_owned(),
            _ => format!("Differs from panel: +PT1, +PT2, +PT3 and {} more", n - 1),
        };
        assert_eq!(report.take_field("difference"), expected);
    }
    assert_eq!(action(&mut s, 6, json!({})), "import");
    Ok(())
}

#[test]
fn order_only_and_local_annotations_are_distinct() -> Test {
    let mut s = session()?;
    rx(&mut s, &format!("{AB}:AL:7000{HOLD}"), 1);
    let reversed = json!([fix("BRAVO", 1), fix("ALFA", 0)]);
    assert_eq!(
        comparison(&mut s, &reversed).take_field("difference"),
        "Differs from panel: order"
    );
    let local = json!([fix("ALFA",0),{"ident":"BRAVO","lat":0,"lon":1.001,"assigned":true,
        "name":"Personal","turn":"left","time":5000}]);
    let version = status(&s).take_field("panel_route_version");
    assert!(version.is_number());
    for msg in [
        "FPN/RP:ON:N00100E000000..OTHER,N00000E003000",
        "FPN/RP:OF:OTHER,N00000E003000",
    ] {
        s.ingest_connext_bytes(&encode_data_record(12, 16, 80, 4096, msg.as_bytes()), 2);
        rx(&mut s, AB, 3);
        assert_eq!(status(&s).take_field("panel_route_version"), version);
        let v = comparison(&mut s, &local);
        assert_eq!(v.take_field("same"), true);
        assert!(v.take_field("difference").is_null());
    }
    rx(&mut s, B, 4);
    assert_ne!(status(&s).take_field("panel_route_version"), version);
    Ok(())
}

#[test]
fn wait_and_answers_compare_only_the_plan_that_remains() -> Test {
    for answer in [json!({"edited":true}), json!({"answer":"mine"})] {
        let mut s = session()?;
        rx(&mut s, AB, 1);
        send(&mut s, 2)?;
        assert!(comparison(&mut s, &edited()).take_field("same").is_null());
        assert_eq!(action(&mut s, 120002, json!({})), "choice");
        assert_eq!(action(&mut s, 120003, answer), "kept");
        assert_eq!(comparison(&mut s, &edited()).take_field("same"), false);
        assert_eq!(status(&s).take_field("panel_route_tx_count"), 1);
    }
    Ok(())
}

#[test]
fn an_echo_of_only_the_sent_portion_is_not_a_full_match() -> Test {
    let mut s = session()?;
    rx(&mut s, A, 1);
    send(&mut s, 2)?;
    rx(&mut s, B, 3);
    let b = fix("BRAVO", 1);
    let local = json!([b, fix("CHARL", 2)]);
    assert_eq!(
        ask(&mut s, 3, &local, json!({})).take_field("action"),
        "confirmed"
    );
    assert_eq!(
        comparison(&mut s, &local).take_field("difference"),
        "Differs from panel: +CHARL"
    );
    assert_eq!(comparison(&mut s, &json!([b])).take_field("same"), true);
    Ok(())
}

fn synced() -> Result<FlightDeckSession, Box<dyn std::error::Error>> {
    let mut s = session()?;
    rx(&mut s, AB, 1);
    assert_eq!(action(&mut s, 1, json!({})), "import");
    Ok(s)
}

#[test]
fn next_panel_edit_keeps_both_local_changes() -> Test {
    let mut s = synced()?;
    rx(&mut s, &format!("{AB}:F:DELTA,N00000E003000"), 2);
    let v = ask(&mut s, 2, &edited(), json!({}));
    assert_eq!(v.take_field("panels"), json!([0, 2, null]));
    assert_eq!(v.take_field("sources"), json!([0, null, 1]));
    let after = json!([fix("ALFA", 0), fix("DELTA", 3), fix("CHARL", 2)]);
    assert_eq!(
        comparison(&mut s, &after).take_field("difference"),
        "Differs from panel: +CHARL, −BRAVO"
    );
    Ok(())
}

#[test]
fn explicit_get_and_use_panel_restore_removed_and_set_aside_added() -> Test {
    for manual in [true, false] {
        let mut s = synced()?;
        let mut options = json!({"manual":true});
        if !manual {
            send(&mut s, 2)?;
            assert_eq!(action(&mut s, 120002, json!({})), "choice");
            options = json!({"answer":"panel"});
        }
        let v = ask(&mut s, 120003, &edited(), options);
        assert_eq!(v.take_field("panels"), json!([0, 1]));
        assert_eq!(v.take_field("sources"), json!([0, null]));
        assert_eq!(v.take_field("aside"), json!([1]));
        assert_eq!(
            comparison(&mut s, &json!([fix("ALFA", 0), fix("BRAVO", 1)])).take_field("same"),
            true
        );
    }
    Ok(())
}

#[test]
fn disconnect_and_first_unchanged_report_leave_both_edits_intact() -> Test {
    let mut s = synced()?;
    s.reset_connext();
    assert_eq!(
        ask(&mut s, 2, &edited(), json!({})).take_field("action"),
        "keep"
    );
    assert!(comparison(&mut s, &edited()).take_field("same").is_null());
    rx(&mut s, AB, 3);
    assert_eq!(
        ask(&mut s, 3, &edited(), json!({})).take_field("action"),
        "keep"
    );
    assert_eq!(
        comparison(&mut s, &edited()).take_field("difference"),
        "Differs from panel: +CHARL, −BRAVO"
    );
    Ok(())
}

#[test]
fn unreadable_is_counted_but_never_partially_imported() -> Test {
    let mut s = synced()?;
    for (i, wire) in [BAD, "FPN/RP:F:ALFA,N00000E000000:XYZ:456", BAD, BAD]
        .iter()
        .enumerate()
    {
        rx(&mut s, wire, 2 + i as u64);
        let v = status(&s);
        assert_eq!(v.take_field("panel_unreadable_count"), i + 1);
        assert_eq!(v.take_field("panel_route_rx_count"), 1);
        assert_eq!(v.take_field("panel_route_error"), "Unknown route tag XYZ");
        if i < 2 {
            assert!(v.take_field("panel_route_problem").is_null());
        } else {
            assert_eq!(v.take_field("panel_route_problem"), ALERT);
        }
        assert_eq!(action(&mut s, 6, json!({})), "keep");
    }
    rx(&mut s, "FPN/RP:F:", 7);
    assert_eq!(status(&s).take_field("panel_route_problem"), ALERT);
    rx(&mut s, AB, 8);
    assert!(status(&s).take_field("panel_route_problem").is_null());
    assert_eq!(status(&s).take_field("panel_unreadable_count"), 5);
    Ok(())
}

#[test]
fn repeated_unreadable_without_a_prior_route_requires_single_use_approval() -> Test {
    let mut s = session()?;
    let write = r#"[{"ident":"BRAVO","lat":0,"lon":1}]"#;
    rx(&mut s, BAD, 1);
    let check = json!({"send_check":true});
    assert!(
        ask(&mut s, 1, &edited(), check.clone())
            .take_field("warning")
            .is_null()
    );
    rx(&mut s, BAD, 2);
    assert!(s.write_panel_flight_plan_json(write).is_err());
    assert_eq!(
        ask(&mut s, 3, &edited(), check).take_field("warning"),
        WARNING
    );
    let _ = ask(
        &mut s,
        4,
        &edited(),
        json!({"send_check":true,"approved":WARNING}),
    );
    s.write_panel_flight_plan_json(write)?;
    assert!(s.write_panel_flight_plan_json(write).is_err());
    s.reset_connext();
    assert!(status(&s).take_field("panel_route_problem").is_null());
    assert_eq!(status(&s).take_field("panel_unreadable_count"), 0);
    Ok(())
}

#[test]
fn readable_repair_or_disconnect_breaks_a_pair_and_old_records_do_not_vote() -> Test {
    for restart in [true, false] {
        let mut s = synced()?;
        rx(&mut s, BAD, 2);
        if restart {
            s.reset_connext();
        } else {
            rx(&mut s, AB, 4);
        }
        rx(&mut s, BAD, 6);
        rx(&mut s, BAD, 3);
        assert!(status(&s).take_field("panel_route_problem").is_null());
        let wire = encode_data_record(12, 2, 80, 4096, BAD.as_bytes());
        for chunk in wire.chunks(2) {
            s.ingest_connext_bytes(chunk, 7);
        }
        assert_eq!(status(&s).take_field("panel_route_problem"), ALERT);
        rx(&mut s, C, 5);
        assert_eq!(status(&s).take_field("panel_route_problem"), ALERT);
        rx(&mut s, C, 8);
        assert!(status(&s).take_field("panel_route_problem").is_null());
    }
    Ok(())
}

#[test]
fn cockpit_and_menu_have_the_same_send_refusals() -> Test {
    let mut s = session()?;
    for (connected, accepted, has_route, why) in [
        (false, true, true, "disconnected"),
        (true, false, true, "unaccepted"),
        (true, true, false, "invalid"),
    ] {
        let v = ask(
            &mut s,
            1,
            &edited(),
            json!({"delivery":{"connected":connected,
            "accepted":accepted,"has_route":has_route}}),
        );
        assert_eq!(v.take_field("failure"), why);
        assert_eq!(status(&s).take_field("panel_route_tx_count"), 0);
    }
    Ok(())
}

#[test]
fn demo_get_rejects_an_older_clock_and_accepts_a_fresh_coordinate() -> Test {
    let mut s = session()?;
    rx(&mut s, AB, 50000);
    assert_eq!(action(&mut s, 50000, json!({"manual":true})), "import");
    send(&mut s, 50001)?;
    let wire = "FPN/RP:F:N00000E003000:F:BRAVO,N00000E001000";
    rx(&mut s, wire, 9000);
    assert_eq!(status(&s).take_field("panel_route_rx_count"), 1);
    rx(&mut s, wire, 50002);
    assert_eq!(status(&s).take_field("panel_route_rx_count"), 2);
    let opts = json!({"manual":true});
    assert_eq!(action(&mut s, 50002, opts), "import");
    let local = json!([{"ident":"USER","lat":0,"lon":3,"coordinate":true},fix("BRAVO",1)]);
    assert_eq!(comparison(&mut s, &local).take_field("same"), true);
    Ok(())
}

#[test]
fn unreadable_does_not_replay_an_old_get_or_consent() -> Test {
    let mut s = synced()?;
    rx(&mut s, &format!("{AB}{HOLD}"), 2);
    let check = json!({"send_check":true});
    let warning = ask(&mut s, 2, &edited(), check.clone()).take_field("warning");
    let _ = ask(
        &mut s,
        2,
        &edited(),
        json!({"send_check":true,"approved":warning}),
    );
    for t in 3..=4 {
        rx(&mut s, BAD, t);
    }
    assert!(
        s.write_panel_flight_plan_json(r#"[{"ident":"BRAVO","lat":0,"lon":1}]"#)
            .is_err()
    );
    assert_eq!(action(&mut s, 4, json!({"manual":true})), "keep");
    assert_eq!(
        ask(&mut s, 4, &edited(), check).take_field("warning"),
        WARNING
    );
    Ok(())
}

#[test]
fn damaged_bytes_and_truncated_points_are_diagnostic_only() -> Test {
    for payload in [
        b"FPN/RP:F:\xff".as_slice(),
        b"FPN/RP:F:BRAVO,N00000E001000:F:",
    ] {
        let mut s = synced()?;
        for t in 2..=3 {
            s.ingest_connext_bytes(&encode_data_record(12, 2, 80, 4096, payload), t);
        }
        let v = status(&s);
        assert_eq!(v.take_field("panel_route_problem"), ALERT);
        assert_eq!(v.take_field("panel_unreadable_count"), 2);
        assert!(v.take_field("panel_route_error").is_string());
        assert_eq!(v.take_field("panel_route_rx_count"), 1);
    }
    Ok(())
}

#[test]
fn leg_replies_on_route_channel_are_not_unreadable_reports() -> Test {
    let mut s = synced()?;
    for t in 2..=4 {
        rx(
            &mut s,
            "FPN/RP:ON:ALFA,N00000E000000:OF:BRAVO,N00000E001000",
            t,
        );
    }
    let v = status(&s);
    assert_eq!(v.take_field("panel_unreadable_count"), 0);
    assert_eq!(v.take_field("panel_route_rx_count"), 1);
    assert!(v.take_field("panel_route_problem").is_null());
    Ok(())
}

#[test]
fn no_hold_is_imported_from_an_unreadable_suffix() -> Test {
    let mut s = synced()?;
    rx(&mut s, &format!("{A}{HOLD}:UNSUPPORTED:1"), 2);
    let check = ask(&mut s, 2, &edited(), json!({"send_check":true}));
    assert!(check.take_field("warning").is_null());
    assert_eq!(status(&s).take_field("panel_route_rx_count"), 1);
    Ok(())
}

#[test]
fn repeat_is_based_on_the_whole_record_since_the_last_good_route() -> Test {
    let mut s = synced()?;
    let prefix = format!("{AB}:UNKNOWN:{}", "0".repeat(165));
    for n in 0..65 {
        rx(&mut s, &format!("{prefix}{n}"), 2 + n);
    }
    assert!(status(&s).take_field("panel_route_problem").is_null());
    rx(&mut s, &format!("{prefix}0"), 100);
    assert_eq!(status(&s).take_field("panel_route_problem"), ALERT);
    Ok(())
}

#[test]
fn standalone_hold_is_neither_a_route_nor_a_read_failure() -> Test {
    let mut s = synced()?;
    let version = status(&s).take_field("panel_route_version");
    for t in 2..=3 {
        rx(&mut s, &format!("FPN/RP{HOLD}"), t);
    }
    let v = status(&s);
    assert_eq!(v.take_field("panel_unreadable_count"), 0);
    assert_eq!(v.take_field("panel_route_version"), version);
    assert_eq!(v.take_field("panel_route_rx_count"), 1);
    let check = ask(&mut s, 4, &edited(), json!({"send_check":true}));
    assert!(
        check
            .get("warning")
            .and_then(Value::as_str)
            .is_some_and(|line| line.contains("HOLD at ALFA"))
    );
    Ok(())
}

#[test]
fn reconnect_rejects_reports_older_than_the_last_complete_route() -> Test {
    let mut s = session()?;
    rx(&mut s, AB, 100);
    assert_eq!(action(&mut s, 100, json!({})), "import");
    let version = status(&s).take_field("panel_route_version");
    s.reset_connext();
    rx(&mut s, C, 50);
    assert_eq!(action(&mut s, 102, json!({})), "keep");
    assert!(comparison(&mut s, &edited()).take_field("same").is_null());
    rx(&mut s, AB, 103);
    let stale = ask(
        &mut s,
        104,
        &edited(),
        json!({"compare":true,"route_version":version}),
    );
    assert_eq!(stale.take_field("action"), "retry");
    Ok(())
}
