use sim_atmosphere::StandardAtmosphere;
use sim_geo::{UtcTime, ecef_to_geodetic, geodetic_to_ecef};
use sim_rf::{RadarSurface, SurfaceKind, SurfacePatch};
use sim_scenery::SceneryError;

use super::*;

/// Sea-level land with a hill 120 m high between 400 and 600 m from the place of launch.
struct Land {
    hill: bool,
}

fn home() -> Geodetic {
    Geodetic::from_degrees(39.2, -75.5, 0.0)
}

fn from_home_m(place: &Geodetic) -> f64 {
    let low = Geodetic {
        height_m: 0.0,
        ..*place
    };
    geodetic_to_ecef(&home()).distance(geodetic_to_ecef(&low))
}

impl RadarSurface for Land {
    fn patch(&self, position: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        let on_hill = self.hill && (400.0..600.0).contains(&from_home_m(position));
        Ok(Some(SurfacePatch {
            height_m: if on_hill { 120.0 } else { 0.0 },
            kind: SurfaceKind::Land,
        }))
    }
}

/// Whether the link is up after 5 s with the drone `km` out and `height_m` high.
fn up(land: &Land, km: f64, height_m: f64) -> bool {
    let local = sim_geo::LocalFrame::at(&home());
    let there = ecef_to_geodetic(geodetic_to_ecef(&home()) + local.north() * km * 1_000.0);
    let drone = Geodetic { height_m, ..there };
    let scene = RfScene {
        air: &StandardAtmosphere,
        surface: land,
        utc: UtcTime::from_unix_seconds(0.0),
    };
    let mut link = Datalink::new(home());
    for _ in 0..50 * EXCHANGE_STEPS {
        link.step(&drone, scene).unwrap();
    }
    link.up()
}

#[test]
fn the_link_reaches_kilometres_over_open_land_and_no_farther() {
    let open = Land { hill: false };
    assert!(up(&open, 0.3, 30.0));
    assert!(up(&open, 3.0, 60.0));
    assert!(!up(&open, 40.0, 60.0));
}

#[test]
fn a_low_drone_loses_the_link_sooner_than_a_high_one() {
    let open = Land { hill: false };
    let reach = |height_m| {
        (1..60)
            .take_while(|km| up(&open, f64::from(*km), height_m))
            .count()
    };
    let (low, high) = (reach(3.0), reach(100.0));
    assert!(high > 2 * low, "{low} km low, {high} km high");
}

/// A free-space radio would carry 70 km. The hill has to take the link away at one.
#[test]
fn a_hill_alone_is_not_the_end_of_a_strong_link() {
    let hill = Land { hill: true };
    let open = Land { hill: false };
    let reach = |land: &Land| {
        (1..60)
            .take_while(|km| up(land, f64::from(*km), 20.0))
            .count()
    };
    let (behind, clear) = (reach(&hill), reach(&open));
    assert!(
        behind < clear,
        "{behind} km behind the hill, {clear} without"
    );
}
