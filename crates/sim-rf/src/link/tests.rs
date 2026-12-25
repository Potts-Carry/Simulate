use sim_atmosphere::StandardAtmosphere;
use sim_geo::UtcTime;
use sim_scenery::SceneryError;

use super::*;
use crate::fixtures::{from_home_m, home};
use crate::{Emitter, RadarSurface, SurfaceKind, SurfacePatch};

const VOR_HZ: f64 = 113.0e6;

/// Land whose height follows the distance from [`home`].
struct Land<F>(F);

impl<F: Fn(f64) -> Option<f64>> RadarSurface for Land<F> {
    fn patch(&self, position: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        Ok(
            (self.0)(from_home_m(position)).map(|height_m| SurfacePatch {
                height_m,
                kind: SurfaceKind::Land,
            }),
        )
    }
}

fn over(land: &dyn RadarSurface) -> RfScene<'_> {
    RfScene {
        air: &StandardAtmosphere,
        surface: land,
        emitters: &[],
        utc: UtcTime::from_unix_seconds(0.0),
    }
}

/// `height_m` over a point `km` east of [`home`].
fn east(km: f64, height_m: f64) -> Antenna {
    let track = GroundTrack::from_bearing(&home(0.0), core::f64::consts::FRAC_PI_2);
    Antenna::Aloft(track.point(km * 1_000.0, height_m))
}

const MAST: fn() -> Antenna = || Antenna::Mast {
    foot: home(0.0),
    height_m: 5.0,
};

/// Terrain loss from a mast 5 m high at [`home`] to `height_m` over a point `km` east.
fn loss_db(land: &dyn RadarSurface, km: f64, height_m: f64) -> f64 {
    terrain_loss_db(over(land), &MAST(), &east(km, height_m), VOR_HZ).unwrap()
}

#[test]
fn free_space_loss_is_the_textbook_figure() {
    // 32.45 dB + 20 log of 100 km + 20 log of 113 MHz.
    let by_hand = 32.45 + 40.0 + 41.06;
    assert!((free_space_loss_db(100_000.0, VOR_HZ) - by_hand).abs() < 0.01);
}

#[test]
fn receiver_noise_is_thermal_noise_and_its_figure() {
    // -174 dBm per hertz.
    assert!((receiver_noise_dbm(1.0, 0.0) + 174.0).abs() < 0.05);
    assert!((receiver_noise_dbm(1.0e6, 10.0) + 104.0).abs() < 0.05);
}

#[test]
fn a_high_aircraft_near_by_is_in_plain_sight() {
    let plain = Land(|_| Some(0.0));
    assert!(loss_db(&plain, 30.0, 3_000.0) < 0.5);
    assert_eq!(loss_db(&plain, 0.01, 3_000.0), 0.0);
}

/// Over a smooth Earth of 4/3 radius the horizon of 500 m lies 92 km out, and that of a
/// 5 m mast another 9.
#[test]
fn the_earth_hides_what_lies_beyond_its_horizon() {
    let plain = Land(|_| Some(0.0));
    let within = loss_db(&plain, 50.0, 500.0);
    let at = loss_db(&plain, 101.0, 500.0);
    let beyond = loss_db(&plain, 180.0, 500.0);
    assert!(
        within < at && at < beyond,
        "{within:.1} {at:.1} {beyond:.1}"
    );
    assert!(beyond > at + 15.0, "{at:.1} dB then {beyond:.1} dB");
}

#[test]
fn a_ridge_shadows_what_lies_low_behind_it() {
    let ridge = Land(|m: f64| {
        Some(if (9_000.0..11_000.0).contains(&m) {
            800.0
        } else {
            0.0
        })
    });
    let plain = Land(|_| Some(0.0));
    let low = loss_db(&ridge, 20.0, 600.0);
    let open = loss_db(&plain, 20.0, 600.0);
    let high = loss_db(&ridge, 20.0, 4_000.0);
    assert!(
        low > open + 15.0,
        "{low:.1} dB behind it, {open:.1} dB without"
    );
    assert!(high < 1.0, "{high:.1} dB over the top of it");
}

/// Charts and terrain data disagree by metres; no antenna is buried for it.
#[test]
fn the_mast_stands_on_the_ground_that_is_there() {
    let (sea, plateau) = (Land(|_| Some(0.0)), Land(|_| Some(40.0)));
    let (low, high) = (loss_db(&sea, 80.0, 500.0), loss_db(&plateau, 80.0, 540.0));
    assert!((low - high).abs() < 0.2, "{low:.1} dB, {high:.1} dB");
}

#[test]
fn ground_nobody_has_data_for_hides_nothing_but_the_horizon() {
    let nowhere = Land(|_| None);
    let plain = Land(|_| Some(0.0));
    assert!(loss_db(&nowhere, 30.0, 3_000.0) < 0.5);
    let (blind, seen) = (
        loss_db(&nowhere, 180.0, 500.0),
        loss_db(&plain, 180.0, 500.0),
    );
    assert!((blind - seen).abs() < 0.1, "{blind:.1} dB, {seen:.1} dB");
}

/// From 300 m the horizon lies 71 km away, so two aircraft there lose each other at 142 km.
#[test]
fn two_aircraft_see_each_other_over_both_their_horizons() {
    const SQUITTER_HZ: f64 = 1.09e9;
    let plain = Land(|_| Some(0.0));
    let loss = |land: &dyn RadarSurface, km, height_m| {
        let own = Antenna::Aloft(home(300.0));
        let there = east(km, height_m);
        let out = terrain_loss_db(over(land), &own, &there, SQUITTER_HZ).unwrap();
        let back = terrain_loss_db(over(land), &there, &own, SQUITTER_HZ).unwrap();
        assert!((out - back).abs() < 0.5, "{out:.2} dB out, {back:.2} back");
        out
    };
    assert!(loss(&plain, 60.0, 300.0) < 1.0);
    assert!(loss(&plain, 250.0, 300.0) > 40.0);
    let ridge = Land(|m: f64| Some(if (9e3..11e3).contains(&m) { 800.0 } else { 0.0 }));
    assert!(loss(&ridge, 20.0, 300.0) > 25.0);
    assert!(loss(&ridge, 20.0, 3_000.0) < 1.0);
}

#[test]
fn a_link_has_to_spare_what_its_path_leaves_it() {
    let link = LinkBudget {
        frequency_hz: 1.0e9,
        radiated_dbm: 50.0,
        weakest_dbm: -80.0,
        bandwidth_hz: 1.0e6,
        lead_db: 10.0,
    };
    let plain = Land(|_| Some(0.0));
    let margin = |to: &Antenna, hopeless_db| {
        link.margin_db(over(&plain), &MAST(), to, hopeless_db)
            .unwrap()
    };
    // 130 dB to spend, 122.4 of it on 20 log(4 pi 31.6 km / 0.3 m).
    let near = margin(&east(31.6, 3_000.0), 10.0);
    assert!((near - 7.6).abs() < 0.6, "{near:.2} dB");
    let below = east(300.0, 100.0);
    let (blind, looked) = (margin(&below, 10.0), margin(&below, 30.0));
    assert!((blind + 12.0).abs() < 0.1, "{blind:.2} dB in empty space");
    assert!(looked < blind - 40.0, "{looked:.2} dB");
}

#[test]
fn an_exchange_suffers_where_the_noise_is_worse() {
    let budget = LinkBudget {
        frequency_hz: 1.0e9,
        radiated_dbm: 50.0,
        weakest_dbm: -80.0,
        bandwidth_hz: 1.0e6,
        lead_db: 10.0,
    };
    let plain = Land(|_| Some(0.0));
    let here = Antenna::Aloft(home(500.0));
    let there = Antenna::Aloft(GroundTrack::from_bearing(&home(0.0), 0.0).point(20_000.0, 500.0));
    let near_here = [Emitter {
        antenna: Antenna::Mast {
            foot: home(0.0),
            height_m: 10.0,
        },
        band: Band {
            center_hz: 1.0e9,
            width_hz: 1.0e5,
        },
        radiated_dbm: 10.0,
    }];
    let scene = RfScene {
        emitters: &near_here,
        ..over(&plain)
    };
    let one_way = |from: &Antenna, to: &Antenna| budget.margin_db(scene, from, to, 99.0).unwrap();
    let both = budget
        .exchange_margin_db(scene, &there, &here, 99.0)
        .unwrap();
    assert!((both - one_way(&there, &here)).abs() < 1.0e-9);
    assert!(both < one_way(&here, &there) - 10.0);
}
