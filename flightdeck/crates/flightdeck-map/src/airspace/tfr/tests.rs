use super::*;
use serde_json::{Value, json};

// FAA Graphic TFR 6/3491, reduced to the published header, schedule and merged vertices.
const CAPE: &str = include_str!("tests/cape.xml");
const START: i64 = 1_797_670_140;
const END: i64 = 1_797_682_560;
const DAY: i64 = 86_400;

fn index(ids: &[&str]) -> String {
    let list: Vec<_> = ids.iter().map(|id| json!({
        "notam_id":id,"facility":"ZMA","type":"SPACE OPERATIONS","mod_abs_time":"202612160158"
    })).collect();
    Value::Array(list).to_string()
}

fn loaded(xml: &str) -> TfrCatalog {
    let mut catalog = TfrCatalog::default()
        .reconcile(&index(&["6/3491"]), START - DAY)
        .unwrap();
    assert!(catalog.supply("6/3491", xml));
    catalog
}

fn features(overlay: TfrOverlay) -> Vec<Value> {
    serde_json::from_str::<Value>(&overlay.geojson).unwrap()["features"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn cape_matches_the_published_band_and_utc_window_at_the_ksc_coast() {
    let catalog = loaded(CAPE);
    let scheduled = catalog.overlay(START - 1, false);
    assert_eq!(scheduled.next_change, Some(START));
    assert_eq!(scheduled.timed_ids, ["6/3491"]);
    let pending = features(scheduled);
    let properties = &pending[0]["properties"];
    assert_eq!(properties["lower_datum"], "sfc");
    assert_eq!(properties["upper_datum"], "fl");
    assert_eq!(properties["upper_ft"], 18000);
    assert_eq!(properties["tfr_status"], "SCHEDULED");
    let active = catalog.hits_at(START, false, 28.6, -80.58);
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].altitude_summary, "Surface to FL180");
    assert_eq!(active[0].local_type, "ACTIVE");
    assert_eq!(active[0].hours, "19 Dec 08:49Z to 12:16Z");
    assert_eq!(catalog.overlay(START, false).next_change, Some(END));
    assert!(catalog.hits_at(START, false, 28.6, -81.1).is_empty());
    assert!(features(catalog.overlay(END, false)).is_empty());
    assert!(catalog.hits_at(END, false, 28.6, -80.58).is_empty());
}

#[test]
fn repeated_issuers_and_later_dates_share_one_physical_footprint() {
    let list = index(&["6/3489", "6/3491", "6/3493"]);
    let mut catalog = TfrCatalog::default().reconcile(&list, START).unwrap();
    assert!(catalog.supply("6/3489", &CAPE.replace("3491", "3489")));
    assert!(catalog.supply("6/3491", CAPE));
    let later = CAPE.replace("3491", "3493").replace("12-19", "12-20");
    assert!(catalog.supply("6/3493", &later));
    let hit = &catalog.hits_at(START, false, 28.6, -80.58)[0];
    assert_eq!(hit.ident, "FDC 6/3489, 6/3491");
    assert_eq!(hit.agency, "ZMA");
    assert!(
        hit.remarks
            .contains("FDC 6/3493, 20 Dec 08:49Z to 12:16Z\n")
    );
    let plotted = features(catalog.overlay(START, false));
    assert_eq!(plotted.len(), 2);
    assert_eq!(plotted[0]["geometry"]["type"], "Polygon");
    assert_eq!(plotted[1]["geometry"]["type"], "Point");
    for key in [
        "ident",
        "lower_ft",
        "upper_ft",
        "lower_datum",
        "upper_datum",
        "tfr_status",
    ] {
        assert!(!plotted[0]["properties"][key].is_null());
        assert_eq!(plotted[1]["properties"][key], plotted[0]["properties"][key]);
    }
    let point = &plotted[1]["geometry"]["coordinates"];
    assert_eq!(
        catalog
            .hits_at(
                START,
                false,
                point[1].as_f64().unwrap(),
                point[0].as_f64().unwrap()
            )
            .len(),
        1
    );
    let next = catalog.overlay(END, false);
    assert_eq!(next.next_change, Some(START + DAY));
    assert_eq!(next.mapped_ids, ["6/3493"]);
    assert_eq!(features(next)[0]["properties"]["tfr_status"], "SCHEDULED");
}

#[test]
fn update_drops_canceled_or_changed_details_and_stale_data_cannot_confirm_activity() {
    let catalog = loaded(CAPE);
    let cache = serde_json::to_string(&catalog).unwrap();
    let saved: TfrCatalog = serde_json::from_str(&cache).unwrap();
    let overlay = saved.overlay(START, true);
    assert!(overlay.timed_ids.is_empty());
    assert_eq!(features(overlay)[0]["properties"]["tfr_status"], "STALE");
    assert_eq!(
        saved.hits_at(START, true, 28.6, -80.58)[0].local_type,
        "STALE"
    );
    let same = saved
        .reconcile(&index(&["6/3491", "6/3490"]), START)
        .unwrap();
    assert_eq!(same.pending().len(), 1);
    assert_eq!(same.pending()[0].path, "/download/detail_6_3490.xml");
    let revised = saved
        .reconcile(&index(&["6/3491"]).replace("0158", "0259"), START)
        .unwrap();
    assert_eq!(revised.pending().len(), 1);
    assert!(features(revised.overlay(START, false)).is_empty());
    let canceled = same.reconcile(&index(&["6/3490"]), START).unwrap();
    assert!(features(canceled.overlay(START, false)).is_empty());
    assert!(saved.reconcile(&index(&["../file"]), START).is_err());
    assert!(saved.reconcile("[]", START).is_err());
}

#[test]
fn reject_mismatched_incomplete_or_unsupported_graphics() {
    let mut catalog = TfrCatalog::default()
        .reconcile(&index(&["6/3490"]), START)
        .unwrap();
    assert!(!catalog.supply("6/3490", CAPE));
    assert!(!catalog.supply("6/3490", "<unexpected/>"));
    assert_eq!(catalog.pending().len(), 1);
    for xml in [
        CAPE.replace("abdMergedArea", "aseShapes"),
        CAPE.replace(
            "</TfrNot>",
            "<TFRAreaGroup><aseTFRArea/></TFRAreaGroup></TfrNot>",
        ),
        CAPE.replacen("GRC", "ARC", 1),
        CAPE.replacen("WGE", "???", 1),
        CAPE.replacen("28.85444444N", "98.85444444N", 1),
        CAPE.replacen("28.85444444N", "28.75444444N", 1),
        CAPE.replace(">FL<", ">M<"),
        CAPE.replace(">FL<", ">FT<")
            .replace(">180<", ">0<")
            .replace(">ALT<", ">HEI<"),
    ] {
        let overlay = loaded(&xml).overlay(START, false);
        assert_eq!(overlay.listed, 1);
        assert_eq!(overlay.pending, 0);
        assert!(overlay.mapped_ids.is_empty());
    }
}

#[test]
fn altitude_reference_and_exclusion_are_preserved_in_the_inspector() {
    for (code, amount, unit, expected) in [
        ("ALT", "18000", "FT", "below 18,000 ft MSL"),
        ("HEI", "400", "FT", "below 400 ft AGL"),
        ("ALT", "600", "FL", "below FL600"),
        ("ALT", "999", "FL", "below FL999"),
        ("UNL", "0", "FT", "unlimited"),
    ] {
        let xml = CAPE
            .replace(">ALT<", &format!(">{code}<"))
            .replace(">180<", &format!(">{amount}<"))
            .replace(">FL<", &format!(">{unit}<"))
            .replacen("INCLUDE", "EXCLUDE", 1);
        let hit = &loaded(&xml).hits_at(START, false, 28.6, -80.58)[0];
        assert_eq!(hit.altitude_summary, format!("Surface to {expected}"));
    }
}

#[test]
fn recurring_nights_belong_to_the_start_weekday_and_clip_to_area_bounds() {
    // Saturday 14Z through Sunday 02Z. The overall validity lasts more than a week.
    let xml=CAPE.replace("2026-12-19T12:16:00","2026-12-27T01:00:00")
        .replace("<isScheduledTfrArea>FALSE","<dayCode>Saturday</dayCode><isScheduledTfrArea>TRUE")
        .replace("<isTimeSeparate>FALSE", "<startTime>2026-12-19T14:00:00</startTime><endTime>2026-12-27T02:00:00</endTime><isTimeSeparate>TRUE");
    let catalog = loaded(&xml);
    let saturday = START + 5 * 3600 + 11 * 60;
    let sunday = saturday + 12 * 3600;
    assert_eq!(catalog.overlay(START, false).next_change, Some(saturday));
    assert_eq!(catalog.overlay(sunday - 1, false).next_change, Some(sunday));
    assert_eq!(
        catalog.overlay(sunday, false).next_change,
        Some(saturday + 7 * DAY)
    );
    assert_eq!(
        catalog.overlay(saturday + 7 * DAY, false).next_change,
        Some(sunday + 7 * DAY - 3600)
    );
    assert!(features(catalog.overlay(sunday + 7 * DAY - 3600, false)).is_empty());
}

#[test]
fn missing_dates_require_a_notam_validity_pair_or_explicit_confirmation() {
    let xml = CAPE
        .replace("<dateEffective>2026-12-19T08:49:00</dateEffective>", "")
        .replace("<dateExpire>2026-12-19T12:16:00</dateExpire>", "");
    let unknown = loaded(&xml).hits_at(START, false, 28.6, -80.58);
    assert_eq!(unknown[0].local_type, "CHECK NOTAM");
    assert!(loaded(&xml).overlay(START, false).timed_ids.is_empty());
    let perm = xml.replace(
        "</Not>",
        "<txtDescrUSNS>!FDC 6/3491 ... 2612190849-PERM END PART 2 OF 2</txtDescrUSNS></Not>",
    );
    let catalog = loaded(&perm);
    assert_eq!(catalog.overlay(START - 1, false).next_change, Some(START));
    assert_eq!(
        catalog.hits_at(END, false, 28.6, -80.58)[0].local_type,
        "ACTIVE"
    );
    assert_eq!(catalog.overlay(START, false).next_change, None);
    assert_eq!(
        catalog.hits_at(END, false, 28.6, -80.58)[0].hours,
        "19 Dec 08:49Z until further notice"
    );
}
