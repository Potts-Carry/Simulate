//! Resident geometry, class selection and coastline rasterization regressions.

use sim_scenery::TileId;

use super::{
    build_water_tile_mesh, earth_radius_m, encode_feature, encode_value_str, push_len_field,
    push_varint_field,
};
use crate::water::{
    manager::water_radius_m,
    mvt::{DecodedMvtWater, WaterPolygon, decode_mvt_water_tile, decode_surface},
    ocean_mask,
};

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
    let mask = ocean_mask(&coast(), tile, 13, 64)
        .ok_or("missing ocean")?
        .mask;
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
    let mask = ocean_mask(&coast(), child, 13, 64)
        .ok_or("missing overzoomed mask")?
        .mask;
    assert_eq!(mask.iter().filter(|&&w| w).count(), 32 * 64);
    Ok(())
}

#[test]
fn triangulation_and_elevation_ranges_cover_two_islands_and_one_lake() -> Result<(), &'static str> {
    let data = decode_mvt_water_tile(&coast());
    let tile =
        build_water_tile_mesh(13, 1250, 3200, &data, earth_radius_m()).ok_or("missing mesh")?;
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
    assert_eq!(tile.surfaces.get(18 * 64 + 18), Some(&0));
    assert_eq!(tile.surfaces.get(12 * 64 + 55), Some(&1));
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
    let tile = build_water_tile_mesh(
        13,
        1250,
        3200,
        &DecodedMvtWater {
            polygons: vec![pond],
            ..Default::default()
        },
        earth_radius_m(),
    )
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

#[test]
fn shore_channels_follow_land_use_and_overzoomed_sand() -> Result<(), &'static str> {
    let mut bytes = coast();
    for (name, class) in [
        ("landuse", "industrial"),
        ("landcover", "sand"),
        ("landcover", "wood"),
    ] {
        let mut layer = Vec::new();
        push_len_field(&mut layer, 1, name.as_bytes());
        push_len_field(&mut layer, 3, b"class");
        push_len_field(&mut layer, 4, &encode_value_str(class));
        push_varint_field(&mut layer, 5, 1024);
        let patch = [[768, 4], [802, 4], [802, 400], [768, 400]];
        push_len_field(&mut layer, 2, &encode_feature(&[0, 0], &[&patch]));
        push_len_field(&mut bytes, 3, &layer);
    }
    let drape = decode_surface(&bytes, false);
    assert_eq!(drape.sand.len(), 1);
    assert!(drape.ports.is_empty() && drape.wood.is_empty());
    let data = decode_mvt_water_tile(&bytes);
    assert_eq!(
        (data.sand.len(), data.wood.len(), data.ports.len()),
        (1, 1, 1)
    );
    let tile = build_water_tile_mesh(13, 1250, 3200, &data, earth_radius_m()).ok_or("mesh")?;
    for channel in [0., 1., 2., 3.] {
        assert!(
            tile.shoreline
                .iter()
                .any(|[[_, _, _, a], [_, _, _, b]]| *a == channel && *b == channel)
        );
    }
    // The rendered terrain must see the same beach in the child
    // that starts exactly at the waterline, with no ocean texels in it.
    let dry = TileId {
        zoom: 15,
        x: 5003,
        y: 12800,
    };
    let map = ocean_mask(&bytes, dry, 13, 64).ok_or("dry coastal child")?;
    assert!(!map.mask.iter().any(|v| *v));
    let mut dem =
        sim_scenery::TerrariumTile::from_heights(64, 64, vec![38.; 64 * 64]).map_err(|_| "DEM")?;
    assert!(map.apply(&mut dem, 16.0));
    assert!(dem.texel(1, 16).is_some_and(|h| h < 2.0));
    assert!(dem.texel(56, 16).is_some_and(|h| h == 38.0));
    Ok(())
}

#[test]
fn reflection_selection_wraps_at_the_dateline_and_drops_evicted_water() {
    use crate::water::{OsmWaterMask, WATER_TILE_ZOOM};
    let mut mask = OsmWaterMask::default();
    let half = 1_u32 << (WATER_TILE_ZOOM - 1);
    mask.insert_tile(WATER_TILE_ZOOM, 0, half, [u64::MAX; 64]);
    let found = mask.nearest_surface(0.0, 179.99999);
    assert_eq!(found, Some(((0, half), 0)));
    assert!(mask.nearest_surface(0.0, 179.95).is_none());
    mask.remove_tile(WATER_TILE_ZOOM, 0, half);
    assert!(mask.nearest_surface(0.0, 179.99999).is_none());
}
