//! Panel guidance transactions, using the virtual panel's open handshake.
use flightdeck_link::connext::{
    ConnextIngestor,
    device::{ConnextDeviceSession, DeviceAuthMode},
    encode_data_record,
    plan::{decode_fpn_route, encode_fpn_poll_pair},
};
type Test = Result<(), Box<dyn std::error::Error>>;
const LEG: &str = "FPN/RP:ON:N00000W008.3184..FIX,N00000E000000";
const HOLD: &str =
    "FPN/RP:F:FIX,N00000E000000:H:FIX,000,AA0000,000,R,000,0244,10,0:F:END,N01000E000000";
fn frame(src: u8, text: &str) -> Vec<u8> {
    encode_data_record(12, src, 80, 4096, text.as_bytes())
}
fn connect(c: &mut ConnextIngestor) -> ConnextDeviceSession {
    let mut d = ConnextDeviceSession::new(DeviceAuthMode::OpenSimulator);
    let mut bytes = d.start();
    for _ in 0..5 {
        bytes = d
            .ingest(&c.ingest(&bytes, 0).writes.concat())
            .writes
            .concat();
    }
    assert!(c.authenticated());
    d
}
#[test]
fn changes_replace_the_burst_only() -> Test {
    let mut c = ConnextIngestor::new();
    let _d = connect(&mut c);
    c.ingest(&frame(16, LEG), 100);
    c.ingest(&frame(16, LEG), 300);
    let poll = encode_fpn_poll_pair().get(..13).ok_or("poll")?.to_vec();
    assert!(c.tick(399).writes.is_empty());
    assert_eq!(c.tick(400).writes, vec![poll.clone()]);
    c.ingest(&frame(16, "FPN/RP"), 900);
    for t in [1100, 1199, 1200, 1899, 1900, 3100, 3900, 4999, 5000] {
        let expected = match t {
            1200 | 1900 | 3900 => vec![poll.clone()],
            5000 => vec![encode_fpn_poll_pair()],
            _ => vec![],
        };
        assert_eq!(c.tick(t).writes, expected, "{t}");
    }
    Ok(())
}
#[test]
fn synthetic_origin_stops_at_decoder() {
    let mut c = ConnextIngestor::new();
    let batch = c.ingest(&frame(16, LEG), 0);
    assert!(!format!("{batch:?}").contains("P.POS"));
    assert!(!format!("{c:?}").contains("008.3184"));
}
#[test]
fn reboot_reopens_the_link_and_drops_pending_polls() {
    let mut c = ConnextIngestor::new();
    let mut d = connect(&mut c);
    c.ingest(&frame(16, LEG), 10);
    let reply = c.ingest(&d.start(), 3010);
    assert!(!reply.writes.is_empty());
    assert!(!c.authenticated());
    assert!(c.tick(5000).writes.is_empty());
}
#[test]
fn hold_survives_send_and_reorder_only_on_display() -> Test {
    let mut c = ConnextIngestor::new();
    c.ingest(&frame(2, HOLD), 0);
    let body = "FPN/RI:F:END,N01000E000000:F:FIX,N00000E000000";
    assert_eq!(c.write_raw_fpn_body(body)?, frame(1, body));
    let moved = c.write_raw_fpn_body(&body.replace("N00000", "N02000"))?;
    assert!(!moved.windows(3).any(|v| v == b":H:"));
    assert!(c.panel_hold().is_some());
    Ok(())
}
#[test]
fn virtual_commands_answer_the_right_poll() -> Test {
    let mut c = ConnextIngestor::new();
    let mut d = connect(&mut c);
    d.set_guidance_replies(Some(HOLD), Some(LEG))?;
    let replies = d.ingest(&encode_fpn_poll_pair()).writes;
    assert_eq!(replies, vec![frame(2, HOLD), frame(16, LEG)]);
    d.set_guidance_replies(Some("FPN/RP"), Some("FPN/RP"))?;
    assert_eq!(
        d.ingest(&encode_fpn_poll_pair()).writes,
        vec![frame(2, "FPN/RP"), frame(16, "FPN/RP")]
    );
    Ok(())
}
#[test]
fn hold_has_typed_details_only_for_the_capture() -> Test {
    let r = decode_fpn_route(HOLD.as_bytes());
    let h = r.hold.ok_or("hold")?;
    assert_eq!(h.fix, r.waypoints.first().ok_or("fix")?.clone());
    assert_eq!(
        h.details.map(|d| (d.inbound_deg, d.tenths)),
        Some((244, 10))
    );
    let other = decode_fpn_route(HOLD.replace(",R,", ",L,").as_bytes());
    assert!(other.hold.is_some_and(|h| h.details.is_none()));
    Ok(())
}

#[test]
fn partial_answer_started_before_a_poll_is_not_its_reply() {
    let mut c = ConnextIngestor::new();
    c.ingest(&frame(2, HOLD), 0);
    c.ingest(&encode_data_record(4, 2, 80, 4096, b"FPN/RP:F:"), 100);
    assert_eq!(c.request_flight_plan(), encode_fpn_poll_pair());
    c.ingest(
        &encode_data_record(8, 2, 80, 4096, b"FIX,N00000E000000"),
        1500,
    );
    assert_eq!(c.request_flight_plan(), encode_fpn_poll_pair());
    c.ingest(&frame(2, "FPN/RP"), 2300);
    assert!(c.panel_hold().is_some());
}

#[test]
fn incomplete_tag_and_non_route_do_not_confirm_deletion() {
    let mut c = ConnextIngestor::new();
    c.ingest(&frame(2, HOLD), 0);
    for msg in [
        "FPN/RP:F:FIX,N00000E000000:H",
        "FPN/RP:ON:FIX",
        "FPN/RP:F:FIX,N00000E000000:F:END,BAD",
        "FPN/RP",
    ] {
        assert_eq!(c.request_flight_plan(), encode_fpn_poll_pair());
        c.ingest(&frame(2, msg), 500);
    }
    assert!(c.panel_hold().is_some());
}

#[test]
fn adopted_route_does_not_resurrect_the_hold() -> Test {
    let mut c = ConnextIngestor::new();
    let mut d = connect(&mut c);
    d.set_guidance_replies(Some(HOLD), None)?;
    c.ingest(&d.ingest(&c.request_flight_plan()).writes.concat(), 0);
    let tx = c.write_flight_plan(&decode_fpn_route(HOLD.as_bytes()).waypoints)?;
    c.ingest(&d.ingest(&tx).writes.concat(), 10);
    assert!(c.panel_hold().is_some());
    for t in [20, 30] {
        let reply = d.ingest(&c.request_flight_plan()).writes.concat();
        c.ingest(&reply, t);
        assert_eq!(c.panel_hold().is_some(), t == 20);
    }
    Ok(())
}
#[test]
fn general_import_does_not_return_the_obs_origin() {
    let decoded = decode_fpn_route(LEG.as_bytes());
    assert!(decoded.waypoints.iter().all(|p| p.ident != "P.POS"));
    let mut link = ConnextIngestor::new();
    let batch = link.ingest(&frame(2, LEG), 100);
    assert!(!format!("{batch:?}").contains("P.POS"));
    assert!(!link.stats().last_fpn_raw.contains("008.3184"));
}

#[test]
fn prior_position_batch_disambiguates_long_direct_to() {
    for via_tick in [true, false] {
        use flightdeck_link::connext::apply_connext_event;
        use flightdeck_ownship::{OwnshipState, guidance::PanelGuidance};
        let mut c = ConnextIngestor::new();
        let mut own = OwnshipState::default();
        c.ingest(
            &encode_data_record(
                12,
                0,
                32,
                0,
                b"$GPGGA,120000,0004.0,N,00000.0,E,1,9,1,100,M,0,M,,",
            ),
            0,
        );
        let batch = if via_tick {
            c.tick(150)
        } else {
            c.due_gps(150)
        };
        for e in batch.events {
            apply_connext_event(&mut own, &e, 150);
        }
        assert!(own.gnss_valid);
        let pair = frame(16, "FPN/RP:ON:N00000E000000..FIX,N00000E008.3184");
        for e in c.ingest(&pair, 250).events {
            apply_connext_event(&mut own, &e, 250);
        }
        assert!(matches!(
            own.route.panel_guidance,
            PanelGuidance::DirectTo { .. }
        ));
    }
}

#[test]
fn holding_display_never_changes_writes() -> Test {
    use flightdeck_link::connext::plan::{encode_fpn_ri_raw_record, encode_fpn_ri_record};
    let mut c = ConnextIngestor::new();
    for route in [HOLD.to_owned(), HOLD.replace(",R,", ",L,")] {
        c.ingest(&frame(2, &route), 0);
        let mut points = decode_fpn_route(route.as_bytes()).waypoints;
        points.reverse();
        assert_eq!(
            c.write_flight_plan(&points)?,
            encode_fpn_ri_record(&points)?
        );
        let body = "FPN/RI:F:END,N01000E000000:F:FIX,N00000E000000";
        assert_eq!(c.write_raw_fpn_body(body)?, encode_fpn_ri_raw_record(body)?);
        assert!(c.panel_hold().is_some());
        for n in 1..=2 {
            assert_eq!(c.request_flight_plan(), encode_fpn_poll_pair());
            c.ingest(&frame(2, &body.replace("RI", "RP")), n * 100);
            assert_eq!(c.panel_hold().is_some(), n == 1);
        }
    }
    Ok(())
}

#[test]
fn repeated_greeting_must_follow_three_seconds_of_silence() {
    let mut c = ConnextIngestor::new();
    let mut d = connect(&mut c);
    c.ingest(&frame(16, LEG), 5000);
    let hello = d.start();
    let early = c.ingest(&hello, 7999);
    assert!(early.writes.is_empty() && c.authenticated());
    assert!(c.tick(8000).writes.len() == 1);
    let late = c.ingest(&hello, 10999);
    assert!(!late.writes.is_empty() && !c.authenticated());
}

#[test]
fn known_extensions_allow_deletion_after_two_complete_replies() {
    for suffix in [
        ":V:TEST",
        ":N:01",
        ":SN:02",
        ":C:03",
        ":ON:FIX:OF:END",
        ":AL:AA2000:AP:TEST",
    ] {
        let mut c = ConnextIngestor::new();
        c.ingest(&frame(2, HOLD), 0);
        for t in [1, 2] {
            assert_eq!(c.request_flight_plan(), encode_fpn_poll_pair());
            c.ingest(&frame(2, &format!("FPN/RP:F:FIX,N00000E000000{suffix}")), t);
            assert_eq!(c.panel_hold().is_some(), t == 1, "{suffix}");
        }
    }
}

#[test]
fn timed_hold_fields_are_variable_and_bounded() {
    for (fields, valid) in [
        ("0000,1", true),
        ("0051,01", true),
        ("0360,99", true),
        ("0230,15", true),
        ("0361,10", false),
        ("244,10", false),
        ("0A44,10", false),
        ("0244,1x", false),
        ("0244,+1", false),
        ("0244,100", false),
        ("0244,0", false),
    ] {
        let r = decode_fpn_route(HOLD.replace("0244,10", fields).as_bytes());
        assert!(
            r.hold
                .is_some_and(|h| h.fix.ident == "FIX" && h.details.is_some() == valid),
            "{fields}"
        );
    }
}

#[test]
fn greeting_is_timed_at_first_byte() -> Test {
    let mut c = ConnextIngestor::new();
    let mut d = connect(&mut c);
    let hello = d.start();
    c.ingest(&frame(16, LEG), 100);
    c.ingest(hello.get(..2).ok_or("header")?, 200);
    c.ingest(hello.get(2..).ok_or("tail")?, 3200);
    assert!(c.authenticated());
    Ok(())
}

#[test]
fn damaged_chains_never_vote_for_deletion() {
    for token in ["FIX..", "FIX...END", "FIX..BAD,COORD"] {
        let mut c = ConnextIngestor::new();
        c.ingest(&frame(2, HOLD), 0);
        for t in 1..=2 {
            assert_eq!(c.request_flight_plan(), encode_fpn_poll_pair());
            c.ingest(&frame(2, &format!("FPN/RP:F:{token}:V:VALUE")), t);
        }
        assert!(c.panel_hold().is_some(), "{token}");
    }
}

#[test]
fn a_complete_on_of_reply_on_the_route_channel_can_confirm_removal() {
    let mut c = ConnextIngestor::new();
    c.ingest(&frame(2, HOLD), 0);
    for t in 1..=2 {
        assert_eq!(c.request_flight_plan(), encode_fpn_poll_pair());
        c.ingest(
            &frame(2, "FPN/RP:ON:FIX,N00000E000000:OF:END,N01000E000000"),
            t,
        );
    }
    assert!(c.panel_hold().is_none());
}
