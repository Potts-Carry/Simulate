//! Live state under interleaved station transmissions.
use super::*;
use flightdeck_link::fisb::twgo::{TwgoDecodedItem as Item, decode_twgo_product};
use great_circle::{LatLon, Sphere};

fn at(mut body: Vec<u8>, loc: &str) -> Vec<u8> {
    body.splice(2..5, encode_dlac_text(loc));
    body
}
fn report(s: &mut FlightDeckSession, body: &[u8], minute: u8, dt: i64) {
    send(s, 8, minute, 0, body, JAN + dt);
}
fn status(s: &FlightDeckSession, dt: i64) -> String {
    serde_json::to_string(&s.fisb_status(JAN + dt)).unwrap_or_default()
}
fn cylinders(alpha: u128) -> Vec<u8> {
    let mut bytes = Vec::new();
    for radius in [150_u128, 49] {
        let packed = (2_u128 << 33) | (11 << 26) | (radius << 17) | (radius << 8) | alpha;
        bytes.extend(packed.to_be_bytes().into_iter().skip(2));
    }
    block(&[graphic(314, 7, 2, &bytes, &[])])
}
#[test]
fn four_radii_on_each_cylinder() -> Test {
    let items = decode_twgo_product(8, &cylinders(0));
    assert_eq!(items.len(), 2);
    for (item, radius) in items.iter().zip([30., 9.8]) {
        let Item::Graphical(g) = item else {
            return Err("geometry".into());
        };
        let mut measured = 0;
        for &(lat, lon) in g.positions.iter().step_by(18).take(4) {
            let nm = Sphere::EARTH.distance_nm(LatLon::new(0., 0.), LatLon::new(lat, lon));
            assert!((nm - radius).abs() < 0.001, "{nm} NM for {radius}");
            measured += 1;
        }
        assert_eq!(measured, 4);
    }
    Ok(())
}
#[test]
fn alpha_withheld_with_reason() -> Test {
    let mut s = session()?;
    report(&mut s, &cylinders(7), 42, 0);
    assert!(areas(&s, JAN).is_empty());
    assert!(status(&s, 0).contains("alpha"));
    Ok(())
}
fn labels(id: u16) -> Test {
    for flag in [0x10, 1, 0x1f] {
        let mut g = polygon(87, 61, &[]);
        *g.get_mut(4).ok_or("label")? = flag;
        if flag & 1 != 0 {
            g.splice(5..7, [0_u8; 9]);
        }
        *g.get_mut(if flag & 1 == 0 { 7 } else { 14 })
            .ok_or("flags")? = 0x40;
        if id == 14 {
            let start = if flag & 1 == 0 { 9 } else { 16 };
            g.splice(start..start, [1, 2, 3]);
        }
        let size = g.len();
        g.splice(..2, [(size >> 2) as u8, (size << 6) as u8]);
        assert_eq!(
            decode_twgo_product(id, &block(&[g])).len(),
            1,
            "id {id} flag {flag}"
        );
    }
    Ok(())
}
#[test]
fn airmet_record_id_label_and_ignored_qualifier() -> Test {
    labels(11)
}
#[test]
fn g_airmet_record_id_label_and_three_qualifiers() -> Test {
    labels(14)
}
#[test]
fn notam_label_and_ignored_qualifier() -> Test {
    labels(8)
}
#[test]
fn long_window_and_contradictory_years() -> Test {
    let mut s = session()?;
    let mut g = polygon(83, 59, &[12, 2, 5, 0, 3, 1, 12, 0]);
    *g.get_mut(4).ok_or("field")? = 2 << 5;
    report(&mut s, &block(&[g]), 19, 0);
    assert_eq!(
        s.tfr_overlay(JAN).next_change,
        Some(JAN + 424 * 86400 + 43200)
    );
    let mut impossible = polygon(87, 81, &[12, 31, 1, 0, 1, 2, 0, 5]);
    *impossible.get_mut(4).ok_or("field")? = 0;
    report(&mut s, &block(&[impossible]), 21, 0);
    assert!(s.tfr_overlay(JAN).geojson.contains("Validity unknown"));
    assert_eq!(areas(&s, JAN + 20 * 86400).len(), 2);
    Ok(())
}
#[test]
fn year_offsets_include_both_start_bits() -> Test {
    let mut s = session()?;
    let mut g = polygon(92, 48, &[2, 1, 0, 0, 3, 1, 0, 0]);
    *g.get_mut(3).ok_or("field")? |= 1;
    *g.get_mut(4).ok_or("field")? = 0xe0;
    report(&mut s, &block(&[g]), 22, 0);
    assert_eq!(
        s.tfr_overlay(JAN).next_change,
        Some(JAN + (365 + 365 + 31) * 86400)
    );
    Ok(())
}
#[test]
fn consecutive_polygon_records_join_before_closure() -> Test {
    for overlap in [false, true] {
        let mut s = session()?;
        let poly = polygon(290, 24, &[]);
        let a = graphic(290, 3, 3, poly.get(11..29).ok_or("head")?, &[]);
        let b = graphic(
            290,
            3,
            if overlap { 2 } else { 1 },
            poly.get(if overlap { 23 } else { 29 }..).ok_or("tail")?,
            &[],
        );
        report(&mut s, &block(&[a, b]), 15, 0);
        let v = areas(&s, JAN);
        assert_eq!(
            v.first()
                .and_then(|p| p.pointer("/geometry/coordinates/0")?.as_array())
                .map(Vec::len),
            Some(4)
        );
    }
    Ok(())
}
#[test]
fn reversed_pair_is_incomplete() -> Test {
    let mut s = session()?;
    let bytes = [
        polygon(290, 21, &[]).get(11..).ok_or("ring")?,
        polygon(290, 61, &[]).get(11..).ok_or("ring")?,
    ]
    .concat();
    report(&mut s, &block(&[graphic(290, 3, 8, &bytes, &[])]), 16, 0);
    assert!(areas(&s, JAN).is_empty());
    Ok(())
}
#[test]
fn local_cancellation_cannot_withdraw_a_tfr() -> Test {
    let mut s = session()?;
    report(&mut s, &text(55, Some("NOTAM-TFR TEST")), 18, 0);
    report(&mut s, &at(block(&[polygon(55, 80, &[])]), "   "), 18, 2);
    report(&mut s, &at(text(55, Some("NOTAM-D TEST")), "ABC"), 19, 3);
    report(&mut s, &at(text(55, None), "ABC"), 20, 4);
    assert_eq!(areas(&s, JAN + 4).len(), 1);
    assert!(status(&s, 4).contains("NOTAM-TFR TEST"));
    Ok(())
}
#[test]
fn non_restrictions_count_without_map_or_incomplete_warning() -> Test {
    let mut s = session()?;
    for (n, kind) in [(74, "NOTAM-D"), (341, "NOTAM-FDC")] {
        report(&mut s, &text(n, Some(kind)), 36, 0);
        if n == 74 {
            report(&mut s, &block(&[polygon(n, 42, &[])]), 37, 1);
        }
    }
    assert!(areas(&s, JAN + 1).is_empty());
    let state = status(&s, 1);
    assert!(!state.contains("Shape incomplete"));
    assert!(state.contains("NOTAM-D 1") && state.contains("NOTAM-FDC 1"));
    Ok(())
}
#[test]
fn unmatched_graphic_needs_blank_location_and_tfr_number() -> Test {
    let mut s = session()?;
    for (n, loc) in [(0, "   "), (42, "ABC"), (10000, "   "), (9999, "   ")] {
        report(&mut s, &at(block(&[polygon(n, 33, &[])]), loc), 20, 0);
    }
    assert_eq!(areas(&s, JAN).len(), 1);
    assert!(status(&s, 0).contains("Text not seen"));
    report(&mut s, &text(9999, Some("NOTAM-FDC TEST")), 30, 3);
    assert!(areas(&s, JAN + 3).is_empty());
    Ok(())
}
#[test]
fn outage_expires_twenty_minutes_after_last_copy() -> Test {
    let mut s = session()?;
    let body = text(11777, Some("FIS-B RADAR UNAVAILABLE"));
    report(&mut s, &body, 10, 0);
    report(&mut s, &body, 10, 700);
    assert!(status(&s, 1899).contains("RADAR UNAVAILABLE"));
    assert!(!status(&s, 1900).contains("RADAR UNAVAILABLE"));
    Ok(())
}
#[test]
fn renewal_preserves_both_and_restarts_silence() -> Test {
    let mut s = session()?;
    let renew = text(203, Some(""));
    report(&mut s, &text(203, Some("NOTAM-TFR CHECK")), 39, 0);
    report(&mut s, &renew, 39, 1800);
    report(&mut s, &block(&[polygon(203, 90, &[])]), 39, 2400);
    report(&mut s, &renew, 39, 3600);
    let row = status(&s, 4320);
    assert!(
        row.contains("Received 12 min ago")
            && !row.contains("Issued")
            && !row.contains("Invalid TWGO")
    );
    assert!(row.contains("NOTAM-TFR CHECK") && !row.contains("Shape incomplete"));
    assert_eq!(areas(&s, JAN + 4320).len(), 1);
    Ok(())
}
#[test]
fn silence_marks_but_does_not_retire() -> Test {
    let mut s = session()?;
    report(&mut s, &block(&[polygon(443, 58, &[])]), 12, 0);
    assert_eq!(s.tfr_overlay(JAN).next_change, Some(JAN + 3600));
    assert!(!status(&s, 3599).contains("Not received"));
    assert!(status(&s, 4500).contains("Not received for 75 min"));
    assert!(
        s.tfr_overlay(JAN + 4500)
            .geojson
            .contains("Not received for 75 min")
    );
    assert_eq!(areas(&s, JAN + 4500).len(), 1);
    report(&mut s, &text(443, Some("")), 12, 4600);
    assert!(!status(&s, 4600).contains("Not received"));
    Ok(())
}
#[test]
fn amendments_follow_content_and_remember_all_replaced_headers() -> Test {
    let mut s = session()?;
    for (minute, height, expected) in [
        (50, 41, 41),
        (51, 41, 41),
        (24, 87, 87),
        (50, 41, 87),
        (51, 41, 87),
        (19, 41, 41),
    ] {
        report(&mut s, &block(&[polygon(12, height, &[])]), minute, 0);
        assert_eq!(
            areas(&s, JAN)
                .first()
                .and_then(|p| p.pointer("/properties/upper_ft")),
            Some(&Value::from(expected * 100))
        );
    }
    Ok(())
}
#[test]
fn changed_text_waits_for_graphic_confirmation() -> Test {
    let mut s = session()?;
    let p = block(&[polygon(8, 77, &[])]);
    report(&mut s, &text(8, Some("NOTAM-TFR A")), 42, 0);
    report(&mut s, &p, 42, 1);
    report(&mut s, &text(8, Some("NOTAM-TFR B")), 32, 2);
    let label = "Text changed, shape may be older";
    assert!(status(&s, 2).contains(label));
    assert_eq!(areas(&s, JAN + 2).len(), 1);
    report(&mut s, &p, 42, 3);
    assert!(!status(&s, 3).contains(label));
    assert!(status(&s, 3).contains("NOTAM-TFR B"));
    Ok(())
}
#[test]
fn later_header_reactivates_but_delayed_halves_stay_out() -> Test {
    let mut s = session()?;
    let p = block(&[polygon(701, 71, &[])]);
    report(&mut s, &text(701, None), 31, 0);
    report(&mut s, &p, 31, 1);
    assert!(areas(&s, JAN + 1).is_empty());
    report(&mut s, &p, 40, 2);
    assert_eq!(areas(&s, JAN + 2).len(), 1);
    report(&mut s, &text(701, Some("NOTAM-TFR OLD")), 29, 3);
    assert!(!status(&s, 3).contains("OLD"));
    Ok(())
}
#[test]
fn routine_broadcasts_are_not_rejections() -> Test {
    let mut s = session()?;
    let p = block(&[polygon(8, 42, &[])]);
    for _ in 0..2 {
        report(&mut s, &p, 47, 0);
        send(&mut s, 8, 42, 1, p.get(..11).ok_or("prefix")?, JAN);
    }
    let row = status(&s, 0);
    assert!(!row.contains("Duplicate segment") && !row.contains("Repeated report"));
    Ok(())
}
#[test]
fn current_reports_and_service_frames_are_counted() -> Test {
    let mut s = session()?;
    let mut data = vec![0, 0, 0, 0, 0, 1, 32, 0, 1, 14, 0, 1, 1, 15, 0, 1];
    data.resize(432, 0);
    s.ingest_gdl90_bytes_at(&encode_uat_uplink_frame(&data), JAN, 1);
    let state = status(&s, 0);
    assert!(!state.contains("Other information frame"));
    assert!(state.contains("Current reports 1") && state.contains("Service status 1"));
    Ok(())
}
#[test]
fn unrelated_internet_label_stays_as_published() -> Test {
    let mut s = session()?;
    let now = 1_797_670_140;
    let xml = include_str!("../../../flightdeck-map/src/airspace/tfr/tests/cape.xml");
    s.ingest_graphic_tfr_index(
        r#"[{"notam_id":"6/3491","facility":"ZMA","type":"SPACE"}]"#,
        now,
    )?;
    s.ingest_graphic_tfr_details(&[("6/3491".into(), xml.into())].into(), now);
    send(&mut s, 8, 11, 0, &block(&[polygon(55, 70, &[])]), now);
    assert!(!s.tfr_overlay(now).geojson.contains("Internet · "));
    Ok(())
}

#[test]
fn qualifier_flag_does_not_consume_airmet_clock() -> Test {
    let mut record = polygon(255, 62, WINDOW);
    *record.get_mut(7).ok_or("field")? = 0x40;
    let data = block(&[record]);
    for id in [11, 12, 15, 8] {
        assert!(
            matches!(decode_twgo_product(id,&data).as_slice(),[Item::Graphical(g)] if g.start_mdhm==(12,31,23,54))
        );
    }
    Ok(())
}
#[test]
fn sixty_four_vertices_and_tail_in_two_segments() -> Test {
    let mut s = session()?;
    let mut first = Vec::new();
    for x in 0_u64..64 {
        first.extend(((x << 29) | 51).to_be_bytes().into_iter().skip(2));
    }
    let mut last = Vec::new();
    for bits in [(82_u64 << 10) | 51, 51] {
        last.extend(bits.to_be_bytes().into_iter().skip(2));
    }
    let p = block(&[
        graphic(34, 3, 64, &first, &[]),
        graphic(34, 3, 2, &last, &[]),
    ]);
    send(&mut s, 8, 47, 2, p.get(340..).ok_or("last")?, JAN);
    send(&mut s, 8, 47, 1, p.get(..340).ok_or("first")?, JAN);
    let a = areas(&s, JAN);
    assert_eq!(
        a.first()
            .and_then(|v| v.pointer("/geometry/coordinates/0")?.as_array())
            .map(Vec::len),
        Some(66)
    );
    Ok(())
}

#[test]
fn altitude_pair_can_split_at_first_lower_vertex() -> Test {
    let bytes = [
        polygon(610, 86, &[]).get(11..).ok_or("ring")?,
        polygon(610, 28, &[]).get(11..).ok_or("ring")?,
    ]
    .concat();
    for split in [5, 4, 3, 6, 7] {
        let (a, b) = bytes.split_at(split * 6);
        let file = block(&[
            graphic(610, 3, split as u8, a, &[]),
            graphic(610, 3, 8 - split as u8, b, &[]),
        ]);
        assert!(
            matches!(decode_twgo_product(8,&file).as_slice(),[Item::Graphical(g)] if g.top_ft==8600 && g.base_ft==2800 && g.positions.len()==4),
            "split {split}"
        );
    }
    Ok(())
}

#[test]
fn first_unseen_delayed_half_cannot_reset_a_withdrawal_tomorrow() -> Test {
    let mut s = session()?;
    report(&mut s, &text(881, None), 50, 0);
    report(&mut s, &block(&[polygon(881, 68, &[])]), 32, 86400);
    assert!(areas(&s, JAN + 86400).is_empty());
    Ok(())
}

#[test]
fn known_end_and_matching_limits_only_warn_for_different_times() -> Test {
    let mut s = session()?;
    let now = 1_797_670_140;
    let xml = include_str!("../../../flightdeck-map/src/airspace/tfr/tests/cape.xml")
        .replace(">ALT<", ">HEI<")
        .replace(">180<", ">6700<")
        .replace(">FL<", ">FT<");
    s.ingest_graphic_tfr_index(
        r#"[{"notam_id":"6/3491","facility":"ZMA","type":"SPACE"}]"#,
        now,
    )?;
    s.ingest_graphic_tfr_details(&[("6/3491".into(), xml)].into(), now);
    send(&mut s, 8, 21, 0, &text(932, Some("NOTAM-TFR 6/3491")), now);
    for minute in [16, 17] {
        let mut p = polygon(932, 67, &[12, 19, 8, 49, 12, 19, 12, minute]);
        *p.get_mut(9).ok_or("field")? = 0xd4;
        send(&mut s, 8, minute, 0, &block(&[p]), now);
        let geo = s.tfr_overlay(now).geojson;
        assert_eq!(geo.contains("Differs from FIS-B"), minute != 16, "{geo}");
        assert_eq!(geo.contains("Differs from internet"), minute != 16);
        assert!(!s.tfr_overlay(now + 3600).geojson.contains("Not received"));
    }
    send(&mut s, 8, 35, 0, &text(932, None), now);
    assert!(!s.tfr_overlay(now).geojson.contains("Internet · "));
    Ok(())
}

#[test]
fn a_later_active_clock_can_also_be_a_future_start() -> Test {
    let mut s = session()?;
    // UTC 23:08. The product clock may be a start time later the same day.
    report(&mut s, &text(302, None), 5, -52 * 60);
    report(&mut s, &block(&[polygon(302, 48, &[])]), 28, -52 * 60 + 1);
    assert_eq!(areas(&s, JAN - 52 * 60 + 1).len(), 1);
    Ok(())
}

#[test]
fn unavailable_prefix_survives_punctuation() -> Test {
    let mut s = session()?;
    report(
        &mut s,
        &text(10000, Some("FIS-B: PRODUCT UNAVAILABLE")),
        47,
        0,
    );
    assert!(status(&s, 0).contains("FIS-B: PRODUCT UNAVAILABLE"));
    Ok(())
}
