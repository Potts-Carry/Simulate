use super::*;
use crate::fisb::FisBUplinkDecoder;
use crate::fisb::dlac::encode_dlac_text;
use crate::gdl90::{Gdl90Decoder, Gdl90Message, encode_uat_uplink_frame};
use serde_json::Value;

const NOW_S: i64 = 1_765_000_000;
const NOW_MS: u64 = 5_000;

fn build_unsegmented_apdu(product_id: u16, hour: u8, min: u8, payload: &[u8]) -> Vec<u8> {
    let mut apdu = Vec::with_capacity(4 + payload.len());
    apdu.push(((product_id >> 6) & 0x1f) as u8);
    apdu.push((((product_id & 0x3f) << 2) & 0xfc) as u8);
    apdu.push(((u32::from(hour) << 2) | (u32::from(min) >> 4)) as u8);
    apdu.push(((u32::from(min) & 0x0f) << 4) as u8);
    apdu.extend_from_slice(payload);
    apdu
}

fn build_uplink_432(apdu: &[u8]) -> Vec<u8> {
    let mut uplink = vec![0_u8; 432];
    uplink[6] = 0x20;
    let len = apdu.len();
    uplink[8] = (len >> 1) as u8;
    uplink[9] = ((len & 1) << 7) as u8;
    uplink[10..10 + len].copy_from_slice(apdu);
    uplink
}

fn prop_for(feats: &[Value], icao: &str) -> Value {
    feats
        .iter()
        .find(|f| f["properties"]["station"] == icao)
        .unwrap()["properties"]
        .clone()
}

#[test]
fn awc_and_briefing_fuse_into_geojson_snapshot() {
    let mut coord = AirmassCoordinator::new();
    let metar_json = br#"[{
        "icaoId": "KEWR",
        "obsTime": 1764999600,
        "lat": 40.6925,
        "lon": -74.1687,
        "temp": 14.0,
        "dewp": 6.0,
        "wdir": 270,
        "wspd": 12,
        "visib": "10+",
        "fltCat": "VFR",
        "rawOb": "KEWR 061051Z 27012KT 10SM FEW040 14/06 A3012"
    }]"#;
    assert_eq!(
        coord.ingest_awc_metars_json(metar_json, NOW_S, NOW_MS).ok(),
        Some(1)
    );

    let fallback = parse_metars_json(
        br#"[{"icaoId":"KEWR","obsTime":1764999600,"lat":40.6925,"lon":-74.1687,"fltCat":"IFR","rawOb":"KEWR OLD"}]"#,
    )
    .unwrap_or_default();
    let _ = coord.ingest_briefing_metars(&fallback, NOW_S, NOW_MS + 100);

    let sum = coord.summary();
    assert_eq!(sum.primary_source, "AWC");
    assert!(sum.station_report_count >= 1);

    let geojson: Value = serde_json::from_str(&coord.geojson_snapshot()).unwrap_or_default();
    assert_eq!(geojson["type"], "FeatureCollection");
    assert_eq!(geojson["features"].as_array().map_or(0, Vec::len), 1);
    assert_eq!(
        geojson["features"][0]["properties"]["flight_category"],
        "vfr"
    );
}

#[test]
fn awc_map_stations_fail_closed_for_incomplete_metars() {
    let obs_s = NOW_S - 120;
    let mut coord = AirmassCoordinator::new();
    let awc_json = format!(
        r#"[
          {{"icaoId":"KJFK","lat":40.64,"lon":-73.78,"obsTime":{obs_s},"visib":"10+","clouds":[{{"cover":"VV"}}],"rawOb":"KJFK 141051Z 27012KT 10SM VV///"}},
          {{"icaoId":"KTEB","lat":40.85,"lon":-74.06,"obsTime":{obs_s},"clouds":[{{"cover":"CLR"}}],"rawOb":"KTEB 141051Z 27012KT CLR"}},
          {{"icaoId":"KDOV","lat":39.13,"lon":-75.47,"obsTime":{obs_s},"visib":"1.5","clouds":[{{"cover":"BKN","base":1000}}],"rawOb":"KDOV 141051Z 27012KT 1 1/2SM BR BKN010"}},
          {{"icaoId":"KMMU","lat":40.80,"lon":-74.41,"obsTime":{obs_s},"visib":"10+","rawOb":"KMMU 141051Z 27012KT 10SM SKC"}}
        ]"#
    );
    assert_eq!(
        coord
            .ingest_awc_metars_json(awc_json.as_bytes(), NOW_S, NOW_MS)
            .ok(),
        Some(4)
    );
    let geo: Value = serde_json::from_str(&coord.map_stations_geojson(NOW_S)).unwrap_or_default();
    let feats = geo["features"].as_array().unwrap();
    assert_eq!(prop_for(feats, "KJFK")["flight_cat"], "UNKNOWN");
    assert_eq!(prop_for(feats, "KJFK")["label"], "KJFK UNK");
    assert_eq!(prop_for(feats, "KJFK")["stale"], false);
    assert_eq!(prop_for(feats, "KTEB")["flight_cat"], "UNKNOWN");
    assert_eq!(prop_for(feats, "KTEB")["label"], "KTEB UNK");
    assert_eq!(prop_for(feats, "KDOV")["flight_cat"], "IFR");
    assert_eq!(prop_for(feats, "KMMU")["flight_cat"], "VFR");
}

#[test]
fn fisb_and_leidos_map_stations_fail_closed_on_category_and_missing_age() {
    let mut coord = AirmassCoordinator::new();
    for (icao, lat, lon) in [
        ("KJFK", 40.64, -73.78),
        ("KTEB", 40.85, -74.06),
        ("KDOV", 39.13, -75.47),
        ("KMMU", 40.80, -74.41),
        ("KLGA", 40.78, -73.87),
    ] {
        coord.upsert_station_position(icao, lat, lon);
    }
    let dlac = encode_dlac_text(
        "METAR KJFK 141051Z 27012KT 10SM VV///\x1e\
         METAR KTEB 141051Z 27012KT CLR\x1e\
         METAR KDOV 141051Z 27012KT 1 1/2SM BR BKN010\x1e\
         METAR KMMU 141051Z 27012KT 10SM SKC\x1e\
         METAR KLGA 141051Z 27012KT 10SM SKC RMK VIS 1/2SM BKN002\x1e",
    );
    let apdu = build_unsegmented_apdu(413, 10, 51, &dlac);
    let framed = encode_uat_uplink_frame(&build_uplink_432(&apdu));
    let mut gdl = Gdl90Decoder::new();
    let msgs = gdl.ingest(&framed);
    let Gdl90Message::UatUplink(raw) = &msgs[0] else {
        panic!("expected UatUplink");
    };
    let mut fisb = FisBUplinkDecoder::new();
    let events = fisb.ingest_uplink(raw);
    assert_eq!(coord.ingest_fisb_events(&events, NOW_S, NOW_MS), 5);
    assert_eq!(coord.summary().primary_source, "FIS-B");

    let geo: Value = serde_json::from_str(&coord.map_stations_geojson(NOW_S)).unwrap_or_default();
    let feats = geo["features"].as_array().unwrap();
    assert_eq!(prop_for(feats, "KJFK")["flight_cat"], "UNKNOWN");
    assert_eq!(prop_for(feats, "KTEB")["flight_cat"], "UNKNOWN");
    assert_eq!(prop_for(feats, "KDOV")["flight_cat"], "IFR");
    assert_eq!(prop_for(feats, "KMMU")["flight_cat"], "VFR");
    assert_eq!(prop_for(feats, "KLGA")["flight_cat"], "VFR");

    let mut leidos_coord = AirmassCoordinator::new();
    let leidos_json = r#"{"metars":[{"station":"KN51","lat":40.6,"lon":-74.9,"rawText":"KN51 10SM VV///"}],"advisories":[]}"#;
    assert_eq!(
        leidos_coord.ingest_leidos_weather_json(leidos_json, NOW_S, NOW_MS),
        1
    );
    let lgeo: Value =
        serde_json::from_str(&leidos_coord.map_stations_geojson(NOW_S)).unwrap_or_default();
    let lprops = &lgeo["features"][0]["properties"];
    assert_eq!(lprops["flight_cat"], "UNKNOWN");
    assert_eq!(lprops["stale"], true);
    assert!(lprops["age_s"].is_null());
}
