use super::*;

const START: i64 = 1_797_670_140;
const CAPE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../flightdeck/crates/flightdeck-map/src/airspace/tfr/tests/cape.xml"
));

fn cape() -> TfrCatalog {
    let index = r#"[{"notam_id":"6/3491","facility":"ZMA","type":"SPACE OPERATIONS"}]"#;
    let mut catalog = TfrCatalog::default().reconcile(index, START - 15).unwrap();
    assert!(catalog.supply("6/3491", CAPE));
    catalog
}

fn render(feed: &mut GraphicFeed, now: i64) -> String {
    feed.advance(now);
    assert!(feed.dirty);
    let overlay = feed.catalog.overlay(now, feed.stale);
    feed.publish(&overlay);
    overlay.geojson
}

#[test]
fn browser_never_promotes_an_offline_snapshot_and_expires_it_with_the_ipad() {
    let mut feed = GraphicFeed::new(cape());
    assert!(render(&mut feed, START - 2).contains("STALE"));
    assert_eq!(feed.status(), ("TFR STALE".to_owned(), true));
    feed.accept(Some(cape()), START - 1);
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
    let mut feed = GraphicFeed::new(TfrCatalog::default());
    feed.accept(Some(cape()), START);
    assert!(render(&mut feed, START).contains("ACTIVE"));
    feed.toggle();
    assert_eq!(feed.status(), ("TFR OFF".to_owned(), false));
    feed.toggle();
    assert!(render(&mut feed, START + 1).contains("STALE"));
    feed.accept(Some(cape()), START + 2);
    assert!(render(&mut feed, START + 2).contains("ACTIVE"));
    assert!(render(&mut feed, START + REFRESH + 31).contains("STALE"));
}
