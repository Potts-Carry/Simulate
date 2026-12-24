use sim_geo::egm96_undulation_m;
use sim_scenery::{
    AuthoritativeWorldSurface, CatalogVerticalDatum, TerrariumTile, TileId, project_to_tile,
    tile_point_to_geodetic,
};

use super::*;
use crate::fixtures::home;

fn sea_db(grazing_deg: f64, state: f64) -> f64 {
    sea_backscatter_db(5.37e9, grazing_deg.to_radians(), state)
}

/// The published formula, evaluated apart from this crate.
#[test]
fn the_sea_echoes_by_the_published_fit() {
    assert!((sea_db(1.0, 3.0) - -48.0943).abs() < 1.0e-3);
    assert!((sea_db(3.0, 5.0) - -36.3985).abs() < 1.0e-3);
    assert!((sea_db(10.0, 3.0) - -40.1945).abs() < 1.0e-3);
}

#[test]
fn a_rougher_sea_echoes_more_until_the_fit_ends() {
    assert!((sea_state_from_wind(10.0) - 4.2208).abs() < 1.0e-3);
    assert_eq!(sea_state_from_wind(-5.0), 0.0);
    assert_eq!(sea_state_from_wind(60.0), 6.0);
    let states = [0.0, 1.0, 3.0, 5.0, 6.0];
    assert!(
        states
            .windows(2)
            .all(|s| sea_db(1.0, s[0]) < sea_db(1.0, s[1]))
    );
    assert_eq!(sea_db(1.0, 6.0), sea_db(1.0, 9.0));
    assert_eq!(sea_db(0.01, 3.0), sea_db(0.1, 3.0));
}

/// From overhead: 0.61 over the mean square slope, 0.0542 in 10 m/s of wind.
#[test]
fn a_sea_struck_from_overhead_glints_and_a_calm_one_glints_brighter() {
    let state = sea_state_from_wind(10.0);
    assert!((sea_db(90.0, state) - 10.51).abs() < 0.05);
    assert!(sea_db(90.0, 1.0) > sea_db(90.0, state) + 3.0);
    // Forty-five degrees off, no facet leans that far.
    assert!(sea_db(45.0, state) < sea_db(90.0, state) - 25.0);
}

#[test]
fn land_echoes_more_the_steeper_it_is_struck() {
    let straight_down = land_backscatter_db(core::f64::consts::FRAC_PI_2);
    assert!((straight_down - -15.0).abs() < 1.0e-12);
    let thirty = land_backscatter_db(30.0_f64.to_radians());
    assert!((thirty - -18.0103).abs() < 1.0e-3);
}

/// One tile, land in its west half and the sea bed in its east half.
fn coast([land_m, bed_m]: [f64; 2]) -> (AuthoritativeWorldSurface, TileId) {
    let tile = project_to_tile(&home(0.0), 10).unwrap().tile;
    let heights = (0..64 * 64)
        .map(|i| if i % 64 < 32 { land_m } else { bed_m })
        .collect();
    let mut world = AuthoritativeWorldSurface::earth(CatalogVerticalDatum::OrthometricMslEgm96);
    let raster = TerrariumTile::from_heights(64, 64, heights).unwrap();
    world.insert_terrarium_tile(tile, raster).unwrap();
    (world, tile)
}

#[test]
fn our_own_elevation_data_tells_land_from_sea_and_from_nothing() {
    let (world, tile) = coast([120.0, -40.0]);
    let terrain = SceneryTerrain(&world);
    let inland = tile_point_to_geodetic(tile, 0.25, 0.5).unwrap();
    let land = terrain.patch(&inland).unwrap().unwrap();
    assert_eq!(land.kind, SurfaceKind::Land);
    let geoid_m = egm96_undulation_m(inland.lat_rad, inland.lon_rad);
    assert!((land.height_m - 120.0 - geoid_m).abs() < 0.1);
    let offshore = tile_point_to_geodetic(tile, 0.75, 0.5).unwrap();
    let sea = terrain.patch(&offshore).unwrap().unwrap();
    assert_eq!(sea.kind, SurfaceKind::Water);
    let geoid_m = egm96_undulation_m(offshore.lat_rad, offshore.lon_rad);
    assert!((sea.height_m - geoid_m).abs() < 0.1, "{sea:?}");
    let next = TileId {
        x: tile.x + 1,
        ..tile
    };
    let unmapped = tile_point_to_geodetic(next, 0.5, 0.5).unwrap();
    assert_eq!(terrain.patch(&unmapped).unwrap(), None);
}
