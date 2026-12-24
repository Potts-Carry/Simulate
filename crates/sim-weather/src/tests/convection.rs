//! Thunderstorms end at the cloud top that the display draws.

use sim_geo::{Geodetic, UtcTime};

use crate::{ConvectiveCell, StormLifecycle, WeatherPhenomenon, WeatherWorld};

const START_S: f64 = 1_765_000_000.0;

fn storm() -> ConvectiveCell {
    ConvectiveCell {
        center_lat_deg: 39.0,
        center_lon_deg: -75.0,
        reference_utc_s: START_S,
        velocity_ned_m_s: [0.0; 3],
        core_radius_m: 6_500.0,
        base_m: 750.0,
        top_m: 13_200.0,
        peak_updraft_m_s: 25.0,
        peak_downdraft_m_s: 12.0,
        peak_lwc_kg_m3: 0.0018,
        peak_precip_mm_h: 50.0,
        hail_intensity: 0.2,
        lightning_flash_rate_per_min: 20.0,
        lifecycle: StormLifecycle::Mature,
    }
}

#[test]
fn the_air_is_clear_above_the_anvil_and_below_the_highest_turret() {
    let cell = storm();
    let utc = UtcTime::from_unix_seconds(START_S);
    let mut world = WeatherWorld::clear_earth();
    world.is_clear_isa = false;
    world.push_phenomenon(WeatherPhenomenon::ConvectiveCell(cell.clone()));
    // A place 5 km north of the middle of the storm.
    let over = |height_m| Geodetic::from_degrees(39.0 + 5_000.0 / 111_320.0, -75.0, height_m);
    let top_m = cell.cloud_top_m(5_000.0);
    assert!(top_m < cell.top_m - 1_000.0);

    let within = world.sample_air(&over(top_m - 600.0), utc).unwrap().weather;
    let above = world.sample_air(&over(top_m + 300.0), utc).unwrap().weather;
    assert!(within.ice_water_content_kg_m3 > 0.0 && within.precip_rate_mm_h > 1.0);
    assert_eq!(above.ice_water_content_kg_m3, 0.0);
    assert_eq!(above.liquid_water_content_kg_m3, 0.0);
    assert_eq!(above.precip_rate_mm_h, 0.0);
    assert!(above.visibility_m > 4.0 * within.visibility_m);
    // The air over a storm stays rough.
    assert!(above.turbulence_edr > 0.05);

    let layer = WeatherPhenomenon::ConvectiveCell(cell.clone())
        .cloud_layer(&over(3_000.0), utc)
        .unwrap()
        .layer;
    assert!((f64::from(layer.top_m) - top_m).abs() < 25.0);
}

#[test]
fn the_updraft_lifts_a_dome_through_a_level_anvil() {
    let cell = storm();
    let rise = cell.cloud_top_m(0.0) - cell.cloud_top_m(5_000.0);
    assert!((500.0..1_000.0).contains(&rise), "{rise}");
    assert_eq!(cell.cloud_top_m(5_000.0), cell.cloud_top_m(12_000.0));
    assert!(cell.cloud_top_m(0.0) < cell.top_m);
}
