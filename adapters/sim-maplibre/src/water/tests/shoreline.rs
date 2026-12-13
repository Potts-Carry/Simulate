//! Resident geometry, class selection and coastline rasterization regressions.

use sim_scenery::TileId;

use super::{
    build_water_tile_mesh, decode_mvt_water_polygons, earth_radius_m, encode_feature,
    encode_value_str, push_len_field, push_varint_field,
};
use crate::water::{manager::water_radius_m, mvt::WaterPolygon, ocean_mask};

fn coast() -> Vec<u8> {
    let mut water = Vec::new();
    push_len_field(&mut water, 1, b"water");
    push_len_field(&mut water, 3, b"class");
    push_len_field(&mut water, 4, &encode_value_str("ocean"));
    push_len_field(&mut water, 4, &encode_value_str("lake"));
    push_varint_field(&mut water, 5, 4096);
    let sea = [[-64, -64], [3072, -64], [3072, 4160], [-64, 4160]];
    let island = [[512, 512], [512, 1024], [1024, 1024], [1024, 512]];
    let island_b = island.map(|[x, y]| [x + 1024, y + 1024]);
    push_len_field(
        &mut water,
        2,
        &encode_feature(&[0, 0], &[&sea, &island, &island_b]),
    );
    let lake = [[3328, 512], [3840, 512], [3840, 1024], [3328, 1024]];
    push_len_field(&mut water, 2, &encode_feature(&[0, 1], &[&lake]));
    let mut bytes = Vec::new();
    push_len_field(&mut bytes, 3, &water);
    bytes
}

#[test]
fn surface_mask_leaves_islands_and_lakes_at_their_own_height() -> Result<(), &'static str> {
    let tile = TileId {
        zoom: 13,
        x: 1250,
        y: 3200,
    };
    let mask = ocean_mask(&coast(), tile, 13, 64).ok_or("missing ocean")?;
    let water = |x: usize, y: usize| mask.get(y * 64 + x).copied() == Some(true);
    assert!(water(4, 4));
    assert!(!water(12, 12));
    assert!(!water(28, 28));
    assert!(water(18, 18));
    assert!(!water(55, 12));
    assert_eq!(mask.iter().filter(|&&w| w).count(), 48 * 64 - 2 * 8 * 8);
    let child = TileId {
        zoom: 14,
        x: 2501,
        y: 6400,
    };
    let mask = ocean_mask(&coast(), child, 13, 64).ok_or("missing overzoomed mask")?;
    assert_eq!(mask.iter().filter(|&&w| w).count(), 32 * 64);
    Ok(())
}

#[test]
fn triangulation_and_elevation_ranges_cover_two_islands_and_one_lake() -> Result<(), &'static str> {
    let polygons = decode_mvt_water_polygons(&coast());
    let tile = build_water_tile_mesh(13, 1250, 3200, &polygons, &[], earth_radius_m())
        .ok_or("missing mesh")?;
    let [sea, lake] = tile.patches.as_slice() else {
        return Err("expected sea and lake");
    };
    assert!(sea.inland_sample.is_none());
    assert!(lake.inland_sample.is_some());
    assert_eq!(sea.start, 0);
    assert_eq!(sea.end, lake.start);
    assert_eq!(lake.end as usize, tile.indices.len());
    let filled = |x: u32, y: usize| tile.mask_64.get(y).is_some_and(|r| r & (1u64 << x) != 0);
    assert!(!filled(12, 12));
    assert!(!filled(28, 28));
    assert!(filled(18, 18));
    assert!(filled(55, 12));
    Ok(())
}

#[test]
fn small_lakes_have_interior_vertices_for_the_shore_fade() -> Result<(), &'static str> {
    let pond = WaterPolygon {
        ocean: false,
        extent: 4096.0,
        exterior: vec![[100.0, 100.0], [150.0, 100.0], [125.0, 175.0]],
        holes: Vec::new(),
    };
    let tile = build_water_tile_mesh(13, 1250, 3200, &[pond], &[], earth_radius_m())
        .ok_or("missing pond")?;
    assert!(tile.vertices.iter().any(|v| v.shore_dist_m > 5.0));
    Ok(())
}

#[test]
fn high_latitude_water_radius_stays_bounded_in_tile_coordinates() {
    let radius = earth_radius_m();
    assert_eq!(water_radius_m(radius, 0.0), 34_000.0);
    for lat in [62.0_f64, 75.0, -80.0] {
        let tile_m = std::f64::consts::TAU * radius * lat.to_radians().cos() / 8192.0;
        assert!((water_radius_m(radius, lat) / tile_m - 8.0).abs() < 1.0e-6);
    }
}
