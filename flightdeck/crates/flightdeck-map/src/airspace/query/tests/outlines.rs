use super::super::AirspacePoint;
use super::*;

// At z2 the tile spans 90 degrees of longitude, with a 1/64 buffer on each side.
const BUFFER_LON: f64 = 90. / 64.;

#[test]
fn overlap_is_covered_once_and_a_hole_survives() {
    let point = AirspacePoint::new(12.0, -8.0).unwrap();
    let mut left = b_feat(
        "full",
        3000,
        false,
        7000,
        rect_poly(10., -10., 20., BUFFER_LON),
    );
    left.feature_id = Some(23);
    let mut hole = rect_poly(14., -5., 16., -3.).exterior;
    hole.reverse();
    left.volume.polygons[0].interiors.push(hole);
    let mut tiles = point.outline_tiles((2, 1, 1), vec![left]);
    let mut right = b_feat(
        "full",
        3000,
        false,
        7000,
        rect_poly(10., -BUFFER_LON, 20., 10.),
    );
    right.feature_id = Some(23);
    let mut adjacent = b_feat(
        "full",
        3000,
        false,
        7000,
        rect_poly(10., -BUFFER_LON, 20., 18.),
    );
    adjacent.feature_id = Some(43);
    let mut other = adjacent.clone();
    other.feature_id = Some(23);
    other.volume.lower.datum = AltitudeDatum::Agl;
    let next = tiles.next_tile().unwrap();
    assert_eq!(next, (2, 2, 1));
    tiles.extend(next, vec![adjacent, other, right]);
    assert_eq!(tiles.next_tile(), None);
    let features = tiles.finish();
    assert_eq!(features.len(), 1);
    let polygons = &features[0].volume.polygons;
    assert_eq!(polygons.len(), 1);
    assert_eq!(polygons[0].interiors.len(), 1);
    for lon in [-8., 0., 8.] {
        assert!(point_in_polygons(polygons, 12., lon));
    }
    assert!(!point_in_polygons(polygons, 12., 15.));
    assert!(!point_in_polygons(polygons, 15., -4.));
}

#[test]
fn missing_neighbor_preserves_the_band_without_a_false_rim() {
    let point = AirspacePoint::new(12.0, -8.0).unwrap();
    let left = b_feat(
        "full",
        3000,
        false,
        7000,
        rect_poly(10., -10., 20., BUFFER_LON),
    );
    let mut tiles = point.outline_tiles((2, 1, 1), vec![left]);
    tiles.extend(tiles.next_tile().unwrap(), vec![]);
    assert_eq!(tiles.next_tile(), None);
    let hits = point.selected_hits(tiles);
    assert_eq!(hits.len(), 1);
    assert_eq!((hits[0].lower_ft, hits[0].upper_ft), (3000, 7000));
    assert!(hits[0].outline_geojson.is_empty());
}

#[test]
fn inside_the_buffer_is_complete_without_a_neighbor() {
    let point = AirspacePoint::new(12., -8.).unwrap();
    let feature = b_feat("full", 3000, false, 7000, rect_poly(10., -10., 20., 0.5));
    let tiles = point.outline_tiles((2, 1, 1), vec![feature]);
    assert_eq!(tiles.next_tile(), None);
    let hits = point.selected_hits(tiles);
    assert_eq!(hits.len(), 1);
    assert!(!hits[0].outline_geojson.is_empty());
}

#[test]
fn an_incomplete_floor_never_borrows_the_wall_footprint() {
    let point = AirspacePoint::new(12., -8.).unwrap();
    let floor = b_feat(
        "floor",
        3000,
        false,
        4500,
        rect_poly(10., -10., 20., BUFFER_LON),
    );
    let walls = b_feat("walls", 3000, false, 4500, rect_poly(5., -20., 25., -2.));
    let mut tiles = point.outline_tiles((2, 1, 1), vec![floor, walls]);
    tiles.extend(tiles.next_tile().unwrap(), vec![]);
    let hits = point.selected_hits(tiles);
    assert_eq!(hits.len(), 1);
    assert_eq!((hits[0].lower_ft, hits[0].upper_ft), (3000, 7000));
    assert!(hits[0].outline_geojson.is_empty());
}

#[test]
fn a_clipped_blanket_does_not_issue_a_continental_query() {
    let point = AirspacePoint::new(12., -8.).unwrap();
    let mut blanket = b_feat(
        "full",
        3000,
        false,
        7000,
        rect_poly(10., -10., 20., BUFFER_LON),
    );
    blanket.is_enroute_blanket = true;
    let tiles = point.outline_tiles((2, 1, 1), vec![blanket]);
    assert_eq!(tiles.next_tile(), None);
    let hits = point.selected_hits(tiles);
    assert!(hits[0].is_enroute_blanket);
    assert!(hits[0].outline_geojson.is_empty());
}

#[test]
fn bundled_mcguire_and_jacksonville_extend_across_both_tile_edges() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../target/ipad-bundle-resources/airspace.pmtiles");
    if !path.exists() {
        return;
    }
    let mut index = AirspacePmTilesIndex::open(&path).unwrap();
    for (ident, lat, lon, west, south, east, north) in [
        (
            "A-220",
            39.945,
            -74.4873333,
            -74.8664,
            39.77085,
            -74.1956,
            40.19586,
        ),
        (
            "W-138E",
            29.8088,
            -80.2038333,
            -80.5,
            29.025,
            -79.7666,
            30.317,
        ),
    ] {
        let hits = index.airspaces_at_point(lat, lon, None);
        let hit = hits.iter().find(|h| h.ident == ident).unwrap();
        let outline: serde_json::Value = serde_json::from_str(&hit.outline_geojson).unwrap();
        let parts = outline["features"][0]["geometry"]["coordinates"]
            .as_array()
            .unwrap();
        assert_eq!(parts.len(), 1);
        let ring = parts[0][0].as_array().unwrap();
        let xs = ring.iter().map(|p| p[0].as_f64().unwrap());
        let ys = ring.iter().map(|p| p[1].as_f64().unwrap());
        for (values, lo, hi) in [
            (xs.collect::<Vec<_>>(), west, east),
            (ys.collect(), south, north),
        ] {
            let min = values.iter().copied().fold(f64::INFINITY, f64::min);
            let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            assert!((min - lo).abs() < 0.001, "{ident} {min} {lo}");
            assert!((max - hi).abs() < 0.001, "{ident} {max} {hi}");
        }
    }
}

#[test]
fn cape_surface_and_open_sectors_share_the_published_boundary() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/ipad-bundle-resources");
    for archive in ["airspace.pmtiles", "nasr-next/airspace.pmtiles"] {
        let file = path.join(archive);
        if !file.exists() {
            continue;
        }
        let mut index = AirspacePmTilesIndex::open(&file).unwrap();
        let hits = index.airspaces_at_point(28.57, -80.65, None);
        let lower = hits.iter().find(|h| h.ident == "R-2932").unwrap();
        let upper = hits.iter().find(|h| h.ident == "R-2933").unwrap();
        assert_eq!(lower.lower_datum, "sfc");
        assert_eq!(lower.upper_datum, "msl");
        assert_eq!(lower.upper_ft, upper.lower_ft);
        assert_ne!(lower.upper_exclusive, upper.lower_exclusive);
        assert_eq!(upper.lower_datum, "msl");
        assert_eq!(upper.upper_datum, "unl");
        let offshore = index.airspaces_at_point(28.56, -80.4, None);
        let warning = offshore.iter().find(|h| h.ident == "W-497A").unwrap();
        for (hit, raised) in [(upper, true), (warning, false)] {
            let geo: serde_json::Value = serde_json::from_str(&hit.outline_geojson).unwrap();
            let p = &geo["features"][0]["properties"];
            assert_eq!(p["source_upper_datum"], "unl");
            assert_eq!(p["has_floor_rim"], raised);
            assert!(hit.altitude_summary.ends_with("to unlimited"));
        }
    }
}
