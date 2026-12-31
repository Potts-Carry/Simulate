//! Receiver inventory uses product UTC and shows holes in coverage.
use flightdeck_core::{FlightDeckSession, PlanetaryReference};
use flightdeck_link::gdl90::encode_uat_uplink_frame;
use serde_json::Value;
type Test = Result<(), Box<dyn std::error::Error>>;
const JAN: i64 = 1_767_225_600;

fn send(s: &mut FlightDeckSession, apdu: &[u8], now: i64) {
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
    s.ingest_gdl90_bytes_at(&encode_uat_uplink_frame(&frame), now, 200);
}
fn row(s: &FlightDeckSession, id: u16, now: i64) -> Value {
    let state = serde_json::to_value(s.fisb_status(now)).unwrap_or_default();
    state
        .get("products")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|p| p.get("id") == Some(&Value::from(id)))
        .cloned()
        .unwrap_or_default()
}
#[test]
fn empty_radar_unknown_clock_and_unsupported() -> Test {
    let mut s = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    send(&mut s, &[], JAN);
    assert_eq!(
        row(&s, 8, JAN).get("detail"),
        Some(&Value::from("not seen"))
    );
    for t in [JAN, JAN + 86400] {
        send(&mut s, &[0, 252, 95, 0, 128, 24, 87, 32], t);
        let r = row(&s, 63, t);
        assert_eq!(r.get("age_s"), Some(&Value::from(t - JAN + 720)));
        assert!(r.to_string().contains("not shown"));
    }
    assert_eq!(row(&s, 63, JAN).get("count"), Some(&Value::from(2)));
    send(&mut s, &[1, 0, 127, 0, 42, 8, 0], JAN);
    assert!(row(&s, 64, JAN).to_string().contains("age unknown"));
    send(&mut s, &[3, 36, 42, 0, 1], JAN);
    assert!(row(&s, 201, JAN).to_string().contains("Unsupported"));
    Ok(())
}
#[test]
fn rejected_segments_and_damaged_products_have_reasons() -> Test {
    let mut s = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    for i in [5, 6] {
        send(&mut s, &[0, 34, 44, 0, 4, 4, 1, i], JAN);
    }
    send(&mut s, &[0, 32, 52, 0, 0], JAN);
    send(&mut s, &[1, 2], JAN);
    let state = serde_json::to_string(&s.fisb_status(JAN))?;
    for reason in ["Conflicting segment", "Invalid TWGO", "Invalid header"] {
        assert!(state.contains(reason), "{state}");
    }
    Ok(())
}

fn twgo(s: &mut FlightDeckSession, minute: u8, body: &[u8]) {
    let mut packet = vec![0, 32, 92 | minute >> 4, minute << 4];
    packet.extend(body);
    send(s, &packet, JAN);
}
#[test]
fn text_survives_broken_graphic_and_connection_reset() -> Test {
    let mut s = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    let bytes = flightdeck_link::fisb::dlac::encode_dlac_text("NOTAM-TFR TEST AIRSPACE");
    let mut text = vec![32, 16, 0, 0, 0, 0, 0, (bytes.len() + 5) as u8, 0, 80, 44];
    text.extend(bytes);
    twgo(&mut s, 21, &text);
    let before = serde_json::to_string(&s.fisb_status(JAN))?;
    assert!(before.contains("Shape incomplete") && before.contains("TEST AIRSPACE"));
    let mut g = vec![128, 32, 0, 0, 0, 0, 7, 64, 20, 10, 0, 0, 0, 0, 15, 3, 2];
    for bits in [20_u64, (25 << 29) | 20, (25 << 10) | 20] {
        g.extend(bits.to_be_bytes().into_iter().skip(2));
    }
    twgo(&mut s, 21, &g);
    s.reset_connext();
    let after = serde_json::to_string(&s.fisb_status(JAN))?;
    assert!(after.contains("Shape incomplete") && after.contains("TEST AIRSPACE"));
    assert!(s.tfr_overlay(JAN).mapped_ids.is_empty());
    twgo(&mut s, 26, &[32, 16, 0, 0, 0, 0, 0, 5, 0, 80, 40]);
    twgo(&mut s, 21, &text);
    let end = serde_json::to_string(&s.fisb_status(JAN))?;
    assert!(!end.contains("TEST AIRSPACE") && end.contains("Cancelled report"));
    Ok(())
}

#[test]
fn interleaved_product_clock_is_not_reinferred_tomorrow() -> Test {
    let mut s = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    for (minute, t) in [(42_u8, JAN), (47, JAN + 100), (42, JAN + 86400)] {
        send(
            &mut s,
            &[0, 252, 92 | minute >> 4, minute << 4, 128, 24, 41, 31],
            t,
        );
    }
    assert_eq!(
        row(&s, 63, JAN + 86400).get("age_s"),
        Some(&Value::from(87480))
    );
    Ok(())
}
