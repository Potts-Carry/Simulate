//! Synthetic UAT frames through the live GDL-90, map, and inspection path.
#[path = "fisb_notices/review.rs"]
mod review;
use flightdeck_core::{FlightDeckSession, PlanetaryReference};
use flightdeck_link::{fisb::dlac::encode_dlac_text, gdl90::encode_uat_uplink_frame};
use serde_json::Value;

type Test = Result<(), Box<dyn std::error::Error>>;
const JAN: i64 = 1_767_225_600;
const WINDOW: &[u8] = &[12, 31, 23, 54, 1, 1, 1, 12];

fn session() -> Result<FlightDeckSession, Box<dyn std::error::Error>> {
    Ok(FlightDeckSession::new_on(
        PlanetaryReference::earth_wgs84_egm96(),
    )?)
}
fn send(s: &mut FlightDeckSession, id: u16, minute: u8, part: u8, payload: &[u8], now: i64) {
    let mut apdu = vec![
        (id >> 6) as u8,
        (id << 2) as u8 | if part > 0 { 2 } else { 0 },
        23 << 2 | minute >> 4,
        minute << 4,
    ];
    if part > 0 {
        apdu.extend([4, 4, part]);
    }
    apdu.extend(payload);
    let mut frame = vec![
        0,
        0,
        0,
        0,
        0,
        1,
        32,
        0,
        (apdu.len() / 2) as u8,
        (apdu.len() % 2 * 128) as u8,
    ];
    frame.extend(apdu);
    frame.resize(432, 0);
    s.ingest_gdl90_bytes_at(&encode_uat_uplink_frame(&frame), now, 100);
}
fn text(num: u16, body: Option<&str>) -> Vec<u8> {
    let dlac = encode_dlac_text(body.unwrap_or_default());
    let mut v = vec![
        0x21,
        0x10,
        0,
        0,
        0,
        0,
        0,
        (5 + dlac.len()) as u8,
        (num >> 6) as u8,
        (num << 2) as u8,
        5 << 3 | if body.is_some() { 4 } else { 0 },
    ];
    v.extend(dlac);
    v
}
fn graphic(num: u16, kind: u8, count: u8, bytes: &[u8], bounds: &[u8]) -> Vec<u8> {
    let size = 11 + bytes.len() + bounds.len();
    let mut v = vec![
        (size >> 2) as u8,
        ((size & 3) << 6) as u8 | (num >> 8) as u8,
        num as u8,
        10,
        if bounds == WINDOW {
            0x20
        } else if !bounds.is_empty() {
            0xa0
        } else {
            0
        },
        0,
        0,
        0,
        15,
        kind | if bounds.is_empty() { 0 } else { 0xd0 },
        count - 1,
    ];
    v.extend(bounds);
    v.extend(bytes);
    v
}
fn block(parts: &[Vec<u8>]) -> Vec<u8> {
    let mut v = vec![0x81, (parts.len() << 4) as u8, 0, 0, 0, 0];
    for part in parts {
        v.extend(part);
    }
    v
}
fn polygon(n: u16, z: u64, bounds: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for (x, y) in [(0, 0), (72, 0), (0, 96), (0, 0)] {
        bytes.extend(
            ((x << 29) | (y << 10) | z)
                .to_be_bytes()
                .into_iter()
                .skip(2),
        );
    }
    graphic(n, 3, 4, &bytes, bounds)
}
fn circle(n: u16) -> Vec<u8> {
    let packed = (3_u128 << 33) | (15 << 26) | (52 << 17) | (52 << 8);
    graphic(
        n,
        8,
        1,
        &packed.to_be_bytes().into_iter().skip(2).collect::<Vec<_>>(),
        WINDOW,
    )
}
fn areas(s: &FlightDeckSession, now: i64) -> Vec<Value> {
    let v: Value = serde_json::from_str(&s.tfr_overlay(now).geojson).unwrap_or_default();
    v.get("features")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|f| f.pointer("/geometry/type").and_then(Value::as_str) == Some("Polygon"))
        .cloned()
        .collect()
}

#[test]
fn polygon_year_boundary_text_join_and_expiry() -> Test {
    let mut s = session()?;
    send(
        &mut s,
        8,
        51,
        0,
        &text(317, Some("NOTAM-TFR !FDC 5/0317 TEST")),
        JAN,
    );
    send(&mut s, 8, 51, 0, &block(&[polygon(317, 48, WINDOW)]), JAN);
    let a = areas(&s, JAN);
    assert_eq!(a.len(), 1);
    let p = a
        .first()
        .and_then(|f| f.get("properties"))
        .ok_or("properties")?;
    assert_eq!(p.get("source"), Some(&Value::from("FIS-B")));
    assert!(p.get("issue_utc_s").is_none());
    assert_eq!(p.get("upper_ft"), Some(&Value::from(4800)));
    assert_eq!(p.get("tfr_status"), Some(&Value::from("ACTIVE")));
    assert_eq!(s.tfr_overlay(JAN).next_change, Some(JAN + 4320));
    let hits = s.notice_hits_at(JAN, 0.01, 0.01);
    assert!(
        hits.iter()
            .any(|h| h.remarks.contains("5/0317 TEST") && h.remarks.contains("FIS-B"))
    );
    assert!(areas(&s, JAN + 4320).is_empty());
    Ok(())
}
#[test]
fn out_of_order_circle_and_multiple_bands() -> Test {
    let mut s = session()?;
    let product = block(&[
        circle(401),
        polygon(401, 64, WINDOW),
        polygon(401, 92, WINDOW),
    ]);
    let (a, b) = product.split_at(29);
    send(&mut s, 8, 43, 2, b, JAN);
    assert!(areas(&s, JAN).is_empty());
    send(&mut s, 8, 43, 1, a, JAN);
    let shapes = areas(&s, JAN);
    assert_eq!(shapes.len(), 3);
    assert!(shapes.iter().any(|v| {
        v.pointer("/properties/lower_ft") == Some(&Value::from(1500))
            && v.pointer("/properties/upper_ft") == Some(&Value::from(7500))
            && v.pointer("/properties/upper_datum") == Some(&Value::from("agl"))
            && v.pointer("/geometry/coordinates/0")
                .and_then(Value::as_array)
                .is_some_and(|r| r.len() > 40 && r.first() == r.last())
    }));
    Ok(())
}
#[test]
fn missing_validity_stays_unknown_and_rebroadcast_refreshes_receipt() -> Test {
    let mut s = session()?;
    for t in [JAN, JAN + 86400] {
        send(&mut s, 8, 35, 0, &block(&[polygon(19, 38, &[])]), t);
        let a = areas(&s, t);
        let v = a.first().ok_or("missing undated shape")?;
        assert_eq!(
            v.pointer("/properties/tfr_status"),
            Some(&Value::from("CHECK NOTAM"))
        );
        assert!(serde_json::to_string(&s.fisb_status(t + 720))?.contains("Received 12 min ago"));
        assert!(s.tfr_overlay(t).geojson.contains("Validity unknown"));
    }
    Ok(())
}
#[test]
fn cancel_removes_both_and_precedes_delayed_copies() -> Test {
    let mut s = session()?;
    for n in [87, 93] {
        let p = block(&[polygon(n, 32, &[])]);
        let t = text(n, Some("NOTAM-TFR TEST"));
        if n == 87 {
            send(&mut s, 8, 30, 0, &p, JAN);
            send(&mut s, 8, 30, 0, &t, JAN);
            assert_eq!(areas(&s, JAN).len(), 1);
        }
        send(&mut s, 8, 40, 0, &text(n, None), JAN);
        send(&mut s, 8, 30, 0, &t, JAN + 86400);
        send(&mut s, 8, 30, 0, &p, JAN + 86400);
        assert!(areas(&s, JAN + 86400).is_empty());
    }
    Ok(())
}

#[test]
fn same_fdc_keeps_both_and_flags_different_limits() -> Test {
    let mut s = session()?;
    let now = 1_797_670_140;
    let xml = include_str!("../../flightdeck-map/src/airspace/tfr/tests/cape.xml");
    for stamp in ["202612160158", "202612190849"] {
        let index = serde_json::json!([{"notam_id":"6/3491","facility":"ZMA","type":"SPACE","mod_abs_time":stamp}]);
        s.ingest_graphic_tfr_index(&index.to_string(), now)?;
        s.ingest_graphic_tfr_details(&[("6/3491".into(), xml.into())].into(), now);
        send(
            &mut s,
            8,
            22,
            0,
            &text(88, Some("NOTAM-TFR !FDC 6/3491 TEST")),
            now,
        );
        send(&mut s, 8, 22, 0, &block(&[polygon(88, 60, &[])]), now);
        let a = areas(&s, now);
        assert_eq!(a.len(), 2);
        assert!(
            a.iter()
                .any(|f| f.pointer("/properties/source") == Some(&Value::from("Internet")))
        );
        let geo = s.tfr_overlay(now).geojson;
        assert!(!geo.contains("newer"));
        assert!(geo.contains("Differs from internet") && geo.contains("Differs from FIS-B"));
        assert!(geo.contains("Internet · "));
    }
    send(&mut s, 8, 29, 0, &text(88, None), now);
    assert_eq!(areas(&s, now).len(), 1);
    assert_eq!(
        areas(&s, now)
            .first()
            .and_then(|f| f.pointer("/properties/source")),
        Some(&Value::from("Internet"))
    );
    Ok(())
}

#[test]
fn repeated_twgo_headers_month_end_and_graphic_withdrawal() -> Test {
    let mut s = session()?;
    let feb = JAN + 31 * 86400;
    let file = block(&[polygon(127, 73, &[1, 31, 23, 12, 2, 1, 0, 25])]);
    let (first, last) = file.split_at(23);
    let mut repeated = file.get(..6).ok_or("header")?.to_vec();
    repeated.extend(last);
    send(&mut s, 8, 10, 2, &repeated, feb);
    send(&mut s, 8, 10, 1, first, feb);
    assert_eq!(areas(&s, feb).len(), 1);
    assert_eq!(s.tfr_overlay(feb).next_change, Some(feb + 1500));
    send(
        &mut s,
        8,
        28,
        0,
        &block(&[vec![2, 64, 127, 10, 0, 0, 0, 0, 13]]),
        feb,
    );
    assert!(areas(&s, feb).is_empty());
    Ok(())
}

#[test]
fn newer_graphic_replaces_the_band_set_and_old_replay_loses() -> Test {
    let mut s = session()?;
    for (m, z) in [(20, 55), (28, 82), (20, 55)] {
        send(&mut s, 8, m, 0, &block(&[polygon(65, z, WINDOW)]), JAN);
    }
    let a = areas(&s, JAN);
    assert_eq!(a.len(), 1);
    assert_eq!(
        a.first().and_then(|f| f.pointer("/properties/upper_ft")),
        Some(&Value::from(8200))
    );
    Ok(())
}

#[test]
fn interleaved_rebroadcast_across_midnight_cannot_undo_replacement() -> Test {
    let mut s = session()?;
    for (m, z, t) in [(18, 35, JAN), (25, 75, JAN), (18, 35, JAN + 86400)] {
        send(&mut s, 8, m, 0, &block(&[polygon(313, z, &[])]), t);
    }
    let a = areas(&s, JAN + 86400);
    assert_eq!(
        a.first().and_then(|f| f.pointer("/properties/upper_ft")),
        Some(&Value::from(7500))
    );
    Ok(())
}

#[test]
fn missing_middle_of_a_polygon_is_not_a_ring() -> Test {
    let mut s = session()?;
    let mut data = Vec::new();
    for bits in [52_u64, (40 << 29) | 52, (60 << 10) | 52] {
        data.extend(bits.to_be_bytes().into_iter().skip(2));
    }
    send(&mut s, 8, 17, 0, &text(111, Some("NOTAM-TFR CHECK")), JAN);
    send(
        &mut s,
        8,
        17,
        0,
        &block(&[graphic(111, 3, 3, &data, WINDOW)]),
        JAN,
    );
    assert!(areas(&s, JAN).is_empty());
    assert!(serde_json::to_string(&s.fisb_status(JAN))?.contains("Shape incomplete"));
    Ok(())
}

#[test]
fn two_vertical_limits_share_one_inspectable_footprint() -> Test {
    let mut s = session()?;
    let mut bytes = Vec::new();
    for z in [82_u64, 29] {
        for (x, y) in [(0, 0), (87, 0), (0, 105), (0, 0)] {
            bytes.extend(
                ((x << 29) | (y << 10) | z)
                    .to_be_bytes()
                    .into_iter()
                    .skip(2),
            );
        }
    }
    send(
        &mut s,
        8,
        14,
        0,
        &block(&[graphic(723, 4, 8, &bytes, WINDOW)]),
        JAN,
    );
    let a = areas(&s, JAN);
    let f = a.first().ok_or("band")?;
    assert_eq!(
        f.pointer("/geometry/coordinates/0")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(4)
    );
    assert_eq!(f.pointer("/properties/lower_ft"), Some(&Value::from(2900)));
    assert_eq!(f.pointer("/properties/upper_ft"), Some(&Value::from(8200)));
    assert_eq!(s.notice_hits_at(JAN, 0.01, 0.01).len(), 1);
    Ok(())
}
