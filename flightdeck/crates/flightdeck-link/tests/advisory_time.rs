//! TWGO product time and validity must survive retransmission.
use flightdeck_link::airmass::{AirmassCoordinator, MapAdvisoryRenderParams};
use flightdeck_link::fisb::{
    FisBDecodedEvent, FisBProductTime,
    twgo::{FisBAltitudeDatum, FisBGraphicalAdvisory, TwgoDecodedItem},
};
use serde_json::Value;

const JAN: i64 = 1_767_225_600; // 2026-01-01 00:00 UTC
type Stamp = (u8, u8, u8, u8);
const NONE: Stamp = (0, 0, 0, 0);

fn product(
    (month, day, hour, minute): Stamp,
    start_mdhm: Stamp,
    end_mdhm: Stamp,
) -> FisBDecodedEvent {
    FisBDecodedEvent::Twgo {
        product_id: 12,
        station_pos: None,
        time: FisBProductTime {
            month: (month != 0).then_some(month),
            day: (day != 0).then_some(day),
            hour,
            minute,
            second: None,
        },
        items: vec![TwgoDecodedItem::Graphical(FisBGraphicalAdvisory {
            key: Default::default(),
            year_offsets: (0, 0),
            radius_nm: None,
            advisory_id: "test".into(),
            product_id: 12,
            cancelled: false,
            is_polygon: true,
            positions: vec![(1., 1.), (1., 2.), (2., 2.), (1., 1.)],
            datum: FisBAltitudeDatum::MeanSeaLevel,
            base_ft: 1000,
            top_ft: 5000,
            start_mdhm,
            end_mdhm,
        })],
    }
}

fn properties(store: &AirmassCoordinator, now: i64) -> Value {
    let geo = store.map_advisories_geojson(MapAdvisoryRenderParams {
        now_utc_s: now,
        ..Default::default()
    });
    let value: Value = serde_json::from_str(&geo).unwrap_or_default();
    value
        .pointer("/features/0/properties")
        .cloned()
        .unwrap_or_default()
}

#[test]
fn broadcast_does_not_reset_age_or_expiry() {
    let mut store = AirmassCoordinator::new();
    let event = product((0, 0, 23, 50), NONE, NONE);
    for dt in [60, 3600, 14000, 86460] {
        store.ingest_fisb_events(std::slice::from_ref(&event), JAN + dt, dt as u64 * 1000);
        let props = properties(&store, JAN + dt);
        if dt < 13800 {
            assert_eq!(
                props.pointer("/age_s").cloned().unwrap_or_default(),
                dt + 600
            );
        } else {
            assert!(
                props.is_null() || props.pointer("/stale").cloned().unwrap_or_default() == true
            );
        }
    }
}

#[test]
fn resolves_partial_date_rollovers_and_future_limit() {
    for (stamp, now, age) in [
        ((12, 31, 23, 59), JAN + 60, 120),
        ((0, 31, 23, 59), JAN + 31 * 86400, 60),
        ((1, 1, 0, 3), JAN - 60, 0),
        ((0, 0, 0, 6), JAN, 86400 - 360),
    ] {
        let mut store = AirmassCoordinator::new();
        store.ingest_fisb_events(&[product(stamp, NONE, NONE)], now, 1);
        if age == 0 {
            // The store keeps future products unavailable until their validity starts.
            store.advance_time(now + 240, 240_001);
            assert_eq!(
                properties(&store, now + 240)
                    .pointer("/age_s")
                    .cloned()
                    .unwrap_or_default(),
                0
            );
        } else if age > 14400 {
            assert!(properties(&store, now).is_null());
        } else {
            assert_eq!(
                properties(&store, now)
                    .pointer("/age_s")
                    .cloned()
                    .unwrap_or_default(),
                age
            );
        }
    }
}

#[test]
fn invalid_product_time_is_unknown() {
    for stamp in [(2, 30, 0, 0), (0, 0, 24, 0), (0, 0, 12, 60)] {
        let mut store = AirmassCoordinator::new();
        store.ingest_fisb_events(&[product(stamp, NONE, NONE)], JAN, 1);
        let props = properties(&store, JAN);
        assert!(props.is_null());
        assert_eq!(store.fisb_unknown_time_drops(), 1);
        store.ingest_fisb_events(&[product(stamp, (12, 31, 23, 0), (1, 1, 1, 0))], JAN, 2);
        let timed = properties(&store, JAN);
        assert!(
            timed
                .pointer("/age_s")
                .cloned()
                .unwrap_or_default()
                .is_null()
        );
        assert_eq!(timed.pointer("/stale").cloned().unwrap_or_default(), true);
    }
}

#[test]
fn explicit_validity_is_separate_from_issue_time() {
    let mut store = AirmassCoordinator::new();
    let event = product((12, 31, 23, 40), (12, 31, 23, 55), (1, 1, 0, 30));
    store.ingest_fisb_events(std::slice::from_ref(&event), JAN, 1);
    assert_eq!(
        properties(&store, JAN)
            .pointer("/age_s")
            .cloned()
            .unwrap_or_default(),
        1200
    );
    store.ingest_fisb_events(&[event], JAN + 1900, 1_900_001);
    let props = properties(&store, JAN + 1900);
    assert!(props.is_null() || props.pointer("/stale").cloned().unwrap_or_default() == true);
}
