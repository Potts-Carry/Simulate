use super::*;

const START: i64 = 1_797_670_140;
const INDEX: &str = r#"[{"notam_id":"6/3491","facility":"ZMA","type":"SPACE OPERATIONS"}]"#;
const CAPE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../flightdeck/crates/flightdeck-map/src/airspace/tfr/tests/cape.xml"
));

fn cape_coordinator(now: i64) -> NotamCoordinator {
    let mut coord = NotamCoordinator::new();
    let _ = coord.ingest_graphic_tfr_index(INDEX, now);
    let mut details = BTreeMap::new();
    details.insert("6/3491".to_owned(), CAPE.to_owned());
    let _ = coord.ingest_graphic_tfr_details(&details, now);
    coord
}

fn cape_batch(now: i64) -> DownloadedGraphicBatch {
    let mut details = BTreeMap::new();
    details.insert("6/3491".to_owned(), CAPE.to_owned());
    DownloadedGraphicBatch {
        index_json: INDEX.to_owned(),
        details,
        now_utc_s: now,
    }
}

fn render(feed: &mut GraphicFeed, now: i64) -> String {
    feed.advance(now);
    assert!(feed.dirty);
    let overlay = feed.coordinator.tfr_catalog().overlay(now, feed.stale);
    feed.publish(&overlay);
    overlay.geojson
}

#[test]
fn browser_never_promotes_an_offline_snapshot_and_expires_it_with_the_ipad() {
    let store = CacheStore::in_memory().ok();
    let mut feed = GraphicFeed::with_coordinator(cape_coordinator(START - 15), store);
    assert!(render(&mut feed, START - 2).contains("STALE"));
    assert_eq!(feed.status(), ("TFR STALE".to_owned(), true));
    feed.accept(Some(cape_batch(START - 1)), START - 1);
    assert!(render(&mut feed, START - 1).contains("SCHEDULED"));
    assert_eq!(feed.status(), ("TFR 1/1".to_owned(), true));
    assert_eq!(feed.change_at, Some(START));
    assert!(render(&mut feed, START).contains("ACTIVE"));
    feed.accept(None, START + 1);
    assert!(render(&mut feed, START + 1).contains("STALE"));
    assert!(render(&mut feed, START + MAX_AGE).contains(r#""features":[]"#));
    assert_eq!(feed.status(), ("TFR N/A".to_owned(), true));
}

#[test]
fn hiding_and_resuming_cannot_restore_an_unverified_active_polygon() {
    let mut feed = GraphicFeed::with_coordinator(
        NotamCoordinator::new(),
        CacheStore::in_memory().ok(),
    );
    feed.accept(Some(cape_batch(START)), START);
    assert!(render(&mut feed, START).contains("ACTIVE"));
    feed.toggle();
    assert_eq!(feed.status(), ("TFR OFF".to_owned(), false));
    feed.toggle();
    assert!(render(&mut feed, START + 1).contains("STALE"));
    feed.accept(Some(cape_batch(START + 2)), START + 2);
    assert!(render(&mut feed, START + 2).contains("ACTIVE"));
    assert!(render(&mut feed, START + 2 + REFRESH + 31).contains("STALE"));
}