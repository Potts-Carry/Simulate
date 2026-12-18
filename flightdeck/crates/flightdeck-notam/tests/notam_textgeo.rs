//! Integration tests for Item E text geometry extraction, synthetic Q-circle handling,
//! multi-ring `MultiPolygon` projection, and cold-start `redb` cache upgrades.

use flightdeck_notam::{FAA_NMS, NotamCoordinator};
use flightdeck_store::CacheStore;
use serde_json::{Value, json};
use world_core::{DecimalYear, GeodeticPosition};

const CAPE_START: i64 = 1_797_670_140; // 2026-12-19T08:49:00Z

fn foreign_tfr_envelope() -> String {
    json!({
        "as_of_utc": "2026-12-19T08:50:00Z",
        "cursor_utc": "2026-12-19T08:50:00Z",
        "delta": false,
        "stale": false,
        "cache_age_s": 0,
        "source": "faa_nms",
        "sources": ["faa_nms"],
        "coverage": "complete",
        "upstream_status": "ok",
        "items": [
            {
                "nms_id": "NMS_EURO_POLY",
                "notam_id": "W1234/26 EGTT",
                "accountability": "EGUU",
                "location": "EGTT",
                "icao_location": "EGTT",
                "classification": "INTL",
                "keyword": "TFR",
                "severity": "warning",
                "effective_start_utc": "2026-12-19T08:00:00Z",
                "effective_end_utc": "2026-12-19T14:00:00Z",
                "lower_ft": 0,
                "lower_altitude_datum": "sfc",
                "upper_ft": 5000,
                "altitude_datum": "msl",
                "text": "TEMPO RESTRICTED AREA BOUNDED BY 512000N 0001000W - 512500N 0000500E - 511500N 0001500E - 512000N 0001000W",
                "geometry": { "type": "Point", "coordinates": [-0.08, 51.33] },
                "last_updated_utc": "2026-12-19T08:50:00Z"
            },
            {
                "nms_id": "NMS_CN_MULTI",
                "notam_id": "A9901/26 ZBPE",
                "accountability": "ZBBB",
                "location": "ZBPE",
                "icao_location": "ZBPE",
                "classification": "INTL",
                "keyword": "TFR",
                "severity": "warning",
                "effective_start_utc": "2026-12-19T08:00:00Z",
                "effective_end_utc": "2026-12-19T14:00:00Z",
                "lower_ft": 0,
                "lower_altitude_datum": "sfc",
                "upper_ft": 10000,
                "altitude_datum": "msl",
                "text": "TEMPO FLIGHT RESTRICTION AREA 1: 395000N1161000E-395500N1162000E-394500N1162500E-395000N1161000E AREA 2: 400000N1163000E-400500N1164000E-395800N1164200E-400000N1163000E",
                "geometry": { "type": "Point", "coordinates": [116.3, 39.9] },
                "last_updated_utc": "2026-12-19T08:50:00Z"
            },
            {
                "nms_id": "NMS_FR_KM_CIRCLE",
                "notam_id": "L1111/26 LFFF",
                "accountability": "LFFF",
                "location": "LFFF",
                "icao_location": "LFFF",
                "classification": "INTL",
                "keyword": "TFR",
                "severity": "warning",
                "effective_start_utc": "2026-12-19T08:00:00Z",
                "effective_end_utc": "2026-12-19T14:00:00Z",
                "lower_ft": 0,
                "lower_altitude_datum": "sfc",
                "upper_ft": 3000,
                "altitude_datum": "msl",
                "text": "WI CIRCLE RADIUS 5KM CENTRED ON 483000N 0021000E",
                "geometry": { "type": "Point", "coordinates": [2.1, 48.5] },
                "last_updated_utc": "2026-12-19T08:50:00Z"
            }
        ],
        "tombstones": []
    })
    .to_string()
}

#[test]
fn foreign_point_tfr_upgrades_to_polygon_or_km_circle_and_multipolygon_projects_all_rings() {
    let mut coord = NotamCoordinator::new();
    coord
        .ingest_nms_json(
            FAA_NMS,
            "layers",
            &foreign_tfr_envelope(),
            None,
            CAPE_START + 60,
        )
        .unwrap();
    let overlay = coord.tfr_overlay(CAPE_START + 120);
    let gj: Value = serde_json::from_str(&overlay.geojson).unwrap();
    let features = gj["features"].as_array().unwrap();
    assert_eq!(features.len(), 4);
    assert_eq!(
        features
            .iter()
            .filter(|f| f["properties"]["ident"] == "A9901/26 ZBPE")
            .count(),
        2
    );

    let hits = coord.hits_at(CAPE_START + 120, 39.83, 116.32);
    assert_eq!(hits.len(), 1);
    let outline: Value = serde_json::from_str(&hits[0].outline_geojson).unwrap();
    assert_eq!(outline["features"][0]["geometry"]["type"], "MultiPolygon");

    let notices = coord.world_notices(CAPE_START + 120);
    let epoch = DecimalYear::from_unix_seconds(CAPE_START + 120);
    let egtt = GeodeticPosition::wgs84(51.33, 0.0, 0.0);
    assert_eq!(notices.tfrs_near(egtt, 50_000.0, epoch).len(), 1);
    let zbpe = GeodeticPosition::wgs84(39.95, 116.45, 0.0);
    assert_eq!(notices.tfrs_near(zbpe, 100_000.0, epoch).len(), 2);
}

fn synthetic_circle_poly_json(lat: f64, lon: f64, radius_nm: f64) -> Value {
    let m_per_deg_lat = 111_132.954;
    let m_per_deg_lon = (111_319.491 * lat.to_radians().cos().abs()).max(1_000.0);
    let r_m = radius_nm * 1852.0;
    let mut ring: Vec<[f64; 2]> = (0..36)
        .map(|idx| {
            let theta = std::f64::consts::TAU * (idx as f64 / 36.0);
            [
                lon + (r_m / m_per_deg_lon) * theta.sin(),
                lat + (r_m / m_per_deg_lat) * theta.cos(),
            ]
        })
        .collect();
    if let Some(first) = ring.first().copied() {
        ring.push(first);
    }
    json!({ "type": "Polygon", "coordinates": [ring] })
}

fn intl_q_tfr_item(
    nms_id: &str,
    notam_id: &str,
    location: &str,
    q_line: &str,
    text: &str,
    geom: Value,
) -> Value {
    json!({
        "nms_id": nms_id,
        "notam_id": notam_id,
        "accountability": location,
        "location": location,
        "icao_location": location,
        "classification": "INTL",
        "keyword": "TFR",
        "severity": "warning",
        "effective_start_utc": "2026-12-19T08:00:00Z",
        "effective_end_utc": "2026-12-19T14:00:00Z",
        "lower_ft": 0,
        "lower_altitude_datum": "sfc",
        "upper_ft": 5000,
        "altitude_datum": "msl",
        "text": text,
        "raw_text": format!("{notam_id} NOTAMN\n{q_line}\nA) {location}\nE) {text}"),
        "geometry": geom,
        "last_updated_utc": "2026-12-19T08:50:00Z"
    })
}

fn synthetic_q_circle_envelope() -> String {
    json!({
        "as_of_utc": "2026-12-19T08:50:00Z",
        "cursor_utc": "2026-12-19T08:50:00Z",
        "source": "faa_nms",
        "sources": ["faa_nms"],
        "coverage": "complete",
        "upstream_status": "ok",
        "items": [
            intl_q_tfr_item(
                "PL_NUM",
                "F6033/26 EPTM",
                "EPTM",
                "Q) EPWW/QRTCA/IV/BO /AW/000/020/5142N01955E003",
                "TEMPORARY RESERVED AREA LATERAL LIMITS: 1. 514216N 0195347E 2. 514126N 0195340E 3. 514024N 0195513E 4. 514215N 0195605E 1. 514216N 0195347E",
                synthetic_circle_poly_json(51.7, 19.91, 3.0),
            ),
            intl_q_tfr_item(
                "RO_CORR",
                "D4475/26 LRBB",
                "LRBB",
                "Q) LRBB/QRTCA/IV/BO /W /220/260/4529N02649E139",
                "TEMPORARY RESERVED AREA 5NM EITHER SIDE OF A STRAIGHT LINE CONNECTING: 463000N0235309E-460253N0250514E-465941N0264123E",
                synthetic_circle_poly_json(45.48, 26.82, 139.0),
            ),
            intl_q_tfr_item(
                "BG_HYPH",
                "A1423/26 LBSR",
                "LBSR",
                "Q) LBSR/QRTCA/IV/BO /W /000/020/4340N02603E009",
                "TEMPORARY SEGREGATED AREA WI: 433534N-0255228E- 434100N-0260028E- 434407N-0260622E- 434141N-0261313E- 433534N-0255228E.",
                synthetic_circle_poly_json(43.67, 26.05, 9.0),
            ),
            intl_q_tfr_item(
                "PL_BIG",
                "D9082/26 EPWW",
                "EPWW",
                "Q) EPWW/QRTCA/IV/BO /W /000/095/5200N01900E247",
                "REF AIP SUP 161/26 TEMPORARY RESERVED AREA",
                synthetic_circle_poly_json(52.0, 19.0, 247.0),
            ),
            intl_q_tfr_item(
                "FR_TRIG",
                "R3554/26 LFFF",
                "LFFF",
                "Q) LFFF/QRTTT/IV/BO /W /000/020/4923N00115W048",
                "TRIGGER NOTAM - AIP SUP 250/26.",
                synthetic_circle_poly_json(49.38, -1.25, 48.0),
            ),
            intl_q_tfr_item(
                "DE_DEACT",
                "D4125/26 EDWW",
                "EDWW",
                "Q) EDWW/QRTCD/IV/BO /W /000/020/5446N00856E001",
                "TEMPO RESTRICTED AREA KLIXBUELL DEACTIVATED.",
                synthetic_circle_poly_json(54.76, 8.93, 1.0),
            )
        ],
        "tombstones": []
    })
    .to_string()
}

fn temp_db(label: &str) -> std::path::PathBuf {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!("flightdeck-notam-{label}-{ts}.redb"))
}

#[test]
fn synthetic_q_circles_and_non_active_qcodes_are_filtered_and_upgraded_on_cache_reload() {
    let db_path = temp_db("synthetic_q_reload");
    let store = CacheStore::open(&db_path).unwrap();
    let mut coord = NotamCoordinator::new();
    coord
        .ingest_nms_json(
            FAA_NMS,
            "layers",
            &synthetic_q_circle_envelope(),
            None,
            CAPE_START + 60,
        )
        .unwrap();
    coord.flush_to_cache(&store).unwrap();

    let reloaded = NotamCoordinator::load_from_cache(&store, CAPE_START + 120).unwrap();
    let overlay = reloaded.tfr_overlay(CAPE_START + 120);
    let gj: Value = serde_json::from_str(&overlay.geojson).unwrap();
    let features = gj["features"].as_array().unwrap();

    let idents: Vec<&str> = features
        .iter()
        .filter_map(|f| f["properties"]["ident"].as_str())
        .collect();
    assert_eq!(idents.len(), 3, "got idents: {idents:?}");
    assert!(idents.contains(&"F6033/26 EPTM"));
    assert!(idents.contains(&"D4475/26 LRBB"));
    assert!(idents.contains(&"A1423/26 LBSR"));
    assert!(!idents.contains(&"D9082/26 EPWW"));
    assert!(!idents.contains(&"R3554/26 LFFF"));
    assert!(!idents.contains(&"D4125/26 EDWW"));

    std::fs::remove_file(&db_path).ok();
}

fn orient(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn segments_properly_intersect(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let o1 = orient(a, b, c);
    let o2 = orient(a, b, d);
    let o3 = orient(c, d, a);
    let o4 = orient(c, d, b);
    ((o1 > 1e-12 && o2 < -1e-12) || (o1 < -1e-12 && o2 > 1e-12))
        && ((o3 > 1e-12 && o4 < -1e-12) || (o3 < -1e-12 && o4 > 1e-12))
}

fn ring_has_self_intersection(ring: &[[f64; 2]]) -> bool {
    let pts = if ring.len() > 1 && ring.first() == ring.last() {
        ring.get(..ring.len().saturating_sub(1)).unwrap_or(ring)
    } else {
        ring
    };
    let n = pts.len();
    for i in 0..n {
        let a = pts.get(i).copied();
        let b = pts.get(i.saturating_add(1) % n).copied();
        for j in (i.saturating_add(2))..n {
            if i == 0 && j.saturating_add(1) == n {
                continue;
            }
            let c = pts.get(j).copied();
            let d = pts.get(j.saturating_add(1) % n).copied();
            if let (Some(a), Some(b), Some(c), Some(d)) = (a, b, c, d)
                && segments_properly_intersect(a, b, c, d)
            {
                return true;
            }
        }
    }
    false
}

#[test]
fn corridor_buffers_have_no_self_intersections_on_korh_and_s_curves() {
    let env = json!({
        "as_of_utc": "2026-12-19T08:50:00Z",
        "cursor_utc": "2026-12-19T08:50:00Z",
        "source": "faa_nms",
        "sources": ["faa_nms"],
        "coverage": "complete",
        "upstream_status": "ok",
        "items": [
            intl_q_tfr_item(
                "KORH_6_7006",
                "FDC 6/7006",
                "ZDC",
                "Q) KZDC/QRTCA/IV/BO /W /000/180/4217N07150W010",
                "MA..AIRSPACE WORCESTER, MA..WI AN AREA DEFINED AS 1.75NM EITHER SIDE OF A LINE FM 422003N0714132W (GDM142020.6) TO 421743N0715121W (GDM163017.5) TO 421219N0715707W (PUT356015.8) SFC-FL180",
                json!({ "type": "Point", "coordinates": [-71.85, 42.29] }),
            ),
            intl_q_tfr_item(
                "RO_S_CURVE",
                "D4475/26 LRBB",
                "LRBB",
                "Q) LRBB/QRTCA/IV/BO /W /220/260/4529N02649E139",
                "TEMPORARY RESERVED AREA 5NM EITHER SIDE OF A STRAIGHT LINE CONNECTING: 463000N0235309E-460253N0250514E-465941N0264123E-453645N0273050E",
                json!({ "type": "Point", "coordinates": [26.82, 45.48] }),
            ),
            intl_q_tfr_item(
                "RO_LRSV_HAIRPIN",
                "D4477/26 LRBB",
                "LRBB",
                "Q) LRBB/QRTCA/IV/BO /W /220/260/4546N02657E142",
                "TEMPORARY RESERVED AREA ACTIVATED. MIL FLT WILL TAKE PLACE INTO AN AREA BOUNDED BY 5NM EITHER SIDE OF A STRAIGHT LINE CONNECTING THE FLW POINT OF COORD: 463000N0235309E-470004N0242344E-471609N0250821E-473053N0255235E 474020N0262139E-475706N0255730E-464310N0270226E-461722N0272019E 452459N0275540E-450738N0282855E-445933N0284411E-442446N0293646E",
                json!({ "type": "Point", "coordinates": [26.95, 45.77] }),
            )
        ],
        "tombstones": []
    })
    .to_string();

    let mut coord = NotamCoordinator::new();
    coord
        .ingest_nms_json(FAA_NMS, "layers", &env, None, CAPE_START + 60)
        .unwrap();
    let overlay = coord.tfr_overlay(CAPE_START + 120);
    let gj: Value = serde_json::from_str(&overlay.geojson).unwrap();
    let features = gj["features"].as_array().unwrap();
    assert_eq!(features.len(), 3);
    for feat in features {
        let ident = feat["properties"]["ident"].as_str().unwrap_or("?");
        let coords = feat["geometry"]["coordinates"][0].as_array().unwrap();
        let ring: Vec<[f64; 2]> = coords
            .iter()
            .filter_map(|p| Some([p.get(0)?.as_f64()?, p.get(1)?.as_f64()?]))
            .collect();
        assert!(
            !ring_has_self_intersection(&ring),
            "self-intersection detected in corridor {ident}"
        );
    }
}
