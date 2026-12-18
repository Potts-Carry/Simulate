use super::*;

#[test]
fn only_active_cycle_has_a_pmtiles_template() {
    let hash = "a".repeat(64);
    let manifest = json!({
        "effective_from_utc":"2026-11-26T09:01:00Z","effective_until_utc":"2026-12-24T09:01:00Z",
        "airspace_pmtiles":{"sha256_hex":hash,"min_zoom":2,"max_zoom":10,"bounds":[-180,-14,180,82]}
    })
    .to_string();
    let source = |time| active_source(&manifest, "null", "https://example.com/efb/", time);
    let from = parse_utc("2026-11-26T09:01:00Z").unwrap().unix_seconds();
    let until = parse_utc("2026-12-24T09:01:00Z").unwrap().unix_seconds();
    assert!(source(from - 1.).is_none());
    let live = source(from).unwrap();
    assert_eq!(
        live["tiles"][0],
        format!("pmtiles://https://example.com/efb/airspace-{hash}.pmtiles/{{z}}/{{x}}/{{y}}")
    );
    assert_eq!(live["maxzoom"], 10);
    assert!(source(until).is_none());
    assert!(active_source("null", "null", "https://example.com/", from).is_none());
}

#[test]
fn prefetched_airspace_switches_only_at_the_same_utc_boundary_as_the_ipad() {
    let edition = |hash: &str, from: &str, until: &str| {
        json!({
            "effective_from_utc":from,"effective_until_utc":until,
            "airspace_pmtiles":{"sha256_hex":hash.repeat(64),"min_zoom":2,"max_zoom":10,
                "bounds":[-180,-14,180,82]}
        })
        .to_string()
    };
    let handoff = "2026-12-24T09:01:00Z";
    let expiry = "2027-01-21T09:01:00Z";
    let current = edition("a", "2026-11-26T09:01:00Z", handoff);
    let next = edition("b", handoff, expiry);
    let start = parse_utc(handoff).unwrap().unix_seconds();
    let end = parse_utc(expiry).unwrap().unix_seconds();
    let source =
        |following: &str, now| active_source(&current, following, "https://example.com/", now);
    for (at, hash) in [(start - 1., "a"), (start, "b"), (end - 1., "b")] {
        let url = source(&next, at).unwrap()["tiles"][0].clone();
        assert!(url.as_str().unwrap().contains(&hash.repeat(64)));
    }
    assert!(source(&next, end).is_none());
    assert!(source(&edition("b", "2026-12-24T09:02:00Z", expiry), end - 1.).is_none());
    assert!(source(&edition("b", "2026-12-24T09:00:00Z", expiry), start).is_none());
    assert!(active_source("null", &next, "https://example.com/", start).is_none());
}
