use super::*;

#[test]
fn coordinate_lookup_preserves_named_local_identity() -> Test {
    let mut s = session()?;
    let local = json!([{"ident":"BEFORE PT","coordinate":true,"lat":0,"lon":1}]);
    let lookup = json!({"ident":"0000.0N00100.0E","coordinate":true,"lat":0,"lon":1.0001});
    let result = ask(&mut s, 1, &local, json!({"lookup":lookup}));
    assert_eq!(result.take_field("matches"), json!([0]));
    Ok(())
}

#[test]
fn second_answer_is_ignored_and_first_choice_is_latched() -> Test {
    let mut s = session()?;
    rx(&mut s, A, 1);
    send(&mut s, 2)?;
    assert_eq!(action(&mut s, 120002, json!({})), "choice");
    assert_eq!(action(&mut s, 120001, json!({"answer":"mine"})), "kept");
    assert_eq!(action(&mut s, 120010, json!({"answer":"panel"})), "keep");
    Ok(())
}

#[test]
fn clear_and_restart_while_waiting_do_not_lose_keep_mine_baseline() -> Test {
    let mut s = session()?;
    rx(&mut s, A, 1);
    send(&mut s, 2)?;
    rx(&mut s, "FPN/RP", 5000);
    assert_eq!(action(&mut s, 120002, json!({"answer":"mine"})), "kept");
    s.reset_connext();
    rx(&mut s, A, 130000);
    assert_eq!(action(&mut s, 130001, json!({})), "keep");
    Ok(())
}

#[test]
fn opposite_deletions_of_repeated_fix_never_swap_visits() -> Test {
    let mut s = session()?;
    rx(
        &mut s,
        &format!("{A}:F:BRAVO,N00000E001000:F:ALFA,N00000E000000"),
        1,
    );
    assert_eq!(action(&mut s, 1, json!({})), "import");
    let local = json!([fix("ALFA", 0), fix("BRAVO", 1)]);
    rx(&mut s, &format!("{B}:F:ALFA,N00000E000000"), 2);
    let d = ask(&mut s, 2, &local, json!({}));
    assert_eq!(d.take_field("sources"), json!([1]));
    assert_eq!(d.take_field("aside"), json!([0]));
    Ok(())
}

#[test]
fn pre_send_fragment_cannot_accept_or_replace_plan() -> Test {
    let mut s = session()?;
    rx(&mut s, A, 10);
    let _ = action(&mut s, 10, json!({}));
    let first = encode_data_record(4, 2, 80, 4096, b"FPN/RP:F:");
    let last = encode_data_record(8, 2, 80, 4096, b"CHARL,N00000E002000");
    s.ingest_connext_bytes(&first, 20);
    send(&mut s, 25)?;
    s.ingest_connext_bytes(&last, 30);
    assert_eq!(action(&mut s, 30, json!({})), "waiting");
    rx(&mut s, B, 40);
    assert_eq!(action(&mut s, 40, json!({})), "confirmed");
    Ok(())
}

#[test]
fn keeping_mine_during_reboot_suppresses_repeated_ground_empty() -> Test {
    let mut s = session()?;
    rx(&mut s, A, 1);
    send(&mut s, 2)?;
    for t in 115..=120 {
        motion(&mut s, 1000 * t, 6.);
    }
    rx(&mut s, "FPN/RP", 120001);
    assert_eq!(action(&mut s, 120002, json!({"answer":"mine"})), "kept");
    rx(&mut s, "FPN/RP", 120003);
    assert_eq!(action(&mut s, 120003, json!({})), "keep");
    rx(&mut s, A, 120004);
    assert_eq!(action(&mut s, 120004, json!({})), "keep");
    rx(&mut s, C, 120005);
    assert_eq!(action(&mut s, 120005, json!({})), "import");
    Ok(())
}

#[test]
fn stale_airborne_clear_then_recovery_is_not_a_panel_edit() -> Test {
    let mut s = session()?;
    rx(&mut s, A, 1);
    assert_eq!(action(&mut s, 1, json!({})), "import");
    rx(&mut s, "FPN/RP", 3);
    assert_eq!(action(&mut s, 3, json!({})), "empty_airborne");
    for t in 4..=9 {
        motion(&mut s, t * 1000, 8.);
    }
    rx(&mut s, "FPN/RP", 9000);
    assert_eq!(action(&mut s, 9000, json!({})), "keep");
    rx(&mut s, A, 9100);
    assert_eq!(action(&mut s, 9100, json!({})), "keep");
    Ok(())
}

#[test]
fn named_points_do_not_match_a_different_decimal_name() -> Test {
    let mut s = session()?;
    let local = json!([{"ident":"PT.1","coordinate":true,"lat":0,"lon":1}]);
    let lookup = json!({"ident":"PT.2","coordinate":true,"lat":0,"lon":1.0001});
    assert_eq!(
        ask(&mut s, 1, &local, json!({"lookup":lookup})).take_field("matches"),
        json!([null])
    );
    Ok(())
}

#[test]
fn unrelated_altitude_or_hold_never_renews_route_age() -> Test {
    let mut s = session()?;
    rx(&mut s, &format!("{A}:AP:RNAV9"), 1);
    rx(&mut s, &format!("FPN/RP{HOLD}"), 17000);
    let d = ask(&mut s, 17001, &json!([]), json!({"send_check":true}));
    assert!(
        d.get("warning")
            .and_then(Value::as_str)
            .is_some_and(|w| w.contains("RNAV9") && w.contains("15 s"))
    );
    Ok(())
}

#[test]
fn same_receive_count_after_reboot_is_still_a_different_snapshot() -> Test {
    let mut s = session()?;
    rx(&mut s, A, 10);
    let old = s.guidance_revision();
    s.reset_connext();
    rx(&mut s, B, 20);
    assert_eq!(action(&mut s, 21, json!({"rx":1,"revision":old})), "retry");
    let current = s.guidance_revision();
    assert_eq!(
        action(&mut s, 21, json!({"rx":1,"revision":current})),
        "import"
    );
    Ok(())
}

#[test]
fn repeated_leg_target_uses_origin_in_either_message_order() -> Test {
    let leg = encode_data_record(
        12,
        16,
        80,
        4096,
        b"FPN/RP:ON:BRAVO,N00000E001000:OF:ALFA,N00000E000000",
    );
    let panel = format!("{A}:F:BRAVO,N00000E001000:F:ALFA,N00000E000000");
    let local = json!([fix("ALFA", 0), fix("BRAVO", 1), fix("ALFA", 0)]);
    for together in [false, true] {
        let mut s = session()?;
        rx(&mut s, &panel, 1);
        if !together {
            let _ = ask(&mut s, 1, &local, json!({}));
        }
        s.ingest_connext_bytes(&leg, 2);
        assert_eq!(ask(&mut s, 2, &local, json!({})).take_field("index"), 2);
    }
    Ok(())
}

#[test]
fn bare_direct_to_requires_a_unique_named_destination() -> Test {
    let mut s = session()?;
    let dto = encode_data_record(12, 16, 80, 4096, b"FPN/RP:OF:BRAVO");
    s.ingest_connext_bytes(&dto, 1);
    let local = json!([fix("ALFA", 0), fix("BRAVO", 1)]);
    assert_eq!(ask(&mut s, 1, &local, json!({})).take_field("index"), 1);
    let repeated = json!([fix("BRAVO", 1), fix("BRAVO", 2)]);
    assert_eq!(
        ask(&mut s, 2, &repeated, json!({"manual":true})).take_field("action"),
        "keep"
    );
    Ok(())
}

#[test]
fn a_retained_annotation_never_blocks_an_explicit_ground_clear() -> Test {
    let mut s = session()?;
    for t in 1..=6 {
        motion(&mut s, 1000 * t, 6.);
    }
    rx(&mut s, &format!("{A}{HOLD}"), 6000);
    assert_eq!(action(&mut s, 6000, json!({})), "import");
    rx(&mut s, "FPN/RP", 6001);
    assert_eq!(action(&mut s, 6001, json!({})), "clear");
    Ok(())
}

#[test]
fn no_merge_is_derived_from_a_different_answer_to_the_same_poll() -> Test {
    let mut s = session()?;
    rx(&mut s, A, 1);
    assert_eq!(action(&mut s, 1, json!({})), "import");
    send(&mut s, 2)?;
    assert_eq!(action(&mut s, 120002, json!({})), "choice");
    assert_eq!(action(&mut s, 120003, json!({"answer":"panel"})), "import");
    assert_eq!(action(&mut s, 120004, json!({"answer":"panel"})), "keep");
    Ok(())
}

#[test]
fn two_legs_with_same_destination_still_select_different_visits() -> Test {
    let mut s = session()?;
    let local = json!([
        fix("BRAVO", 1),
        fix("ALFA", 0),
        fix("CHARL", 2),
        fix("ALFA", 0)
    ]);
    for (name, lon, index) in [("BRAVO", 1, 1), ("CHARL", 2, 3)] {
        let body = format!("FPN/RP:ON:{name},N00000E{lon:03}000:OF:ALFA,N00000E000000");
        s.ingest_connext_bytes(&encode_data_record(12, 16, 80, 4096, body.as_bytes()), lon);
        assert_eq!(
            ask(&mut s, lon, &local, json!({})).take_field("index"),
            index
        );
    }
    Ok(())
}

#[test]
fn offset_retains_metadata_after_adjacent_airport_disappears() -> Test {
    let mut s = session()?;
    let offset = json!({"ident":"BASE","lat":0.05,"lon":0,"coordinate":true});
    let db = fix("BASE", 0);
    rx(
        &mut s,
        "FPN/RP:F:BASE,N00030E000000:F:BASE,N00000E000000",
        1,
    );
    let first = ask(&mut s, 1, &json!([]), json!({"resolved":[offset,db]}));
    assert_eq!(first.pointer("/labels/0/ident"), Some(&json!("BASE -3")));
    rx(&mut s, "FPN/RP:F:BASE,N00030E000000", 2);
    let local = json!([{"ident":"BASE -3","lat":0.05,"lon":0,"coordinate":true},db]);
    let cut = ask(&mut s, 2, &local, json!({"resolved":[offset]}));
    assert_eq!(cut.take_field("sources"), json!([0]));
    assert_eq!(cut.take_field("aside"), json!([1]));
    Ok(())
}
