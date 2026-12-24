use sim_atmosphere::StandardAtmosphere;
use sim_geo::{Geodetic, UtcTime};
use sim_scenery::SceneryError;

use super::*;
use crate::fixtures::{from_home_m, home};
use crate::{GroundTrack, LinkBudget, RadarSurface, SurfaceKind, SurfacePatch, receiver_noise_dbm};

const L1_HZ: f64 = 1_575.42e6;
const CHANNEL: Band = Band {
    center_hz: L1_HZ,
    width_hz: 2.0e6,
};

/// Flat land with a ridge 400 m high from `.0` to `.1` metres off [`home`].
struct Ridge(f64, f64);

impl RadarSurface for Ridge {
    fn patch(&self, position: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        let inside = (self.0..self.1).contains(&from_home_m(position));
        Ok(Some(SurfacePatch {
            height_m: if inside { 400.0 } else { 0.0 },
            kind: SurfaceKind::Land,
        }))
    }
}

const PLAIN: Ridge = Ridge(0.0, 0.0);

fn over<'a>(land: &'a dyn RadarSurface, emitters: &'a [Emitter]) -> RfScene<'a> {
    RfScene {
        air: &StandardAtmosphere,
        surface: land,
        emitters,
        utc: UtcTime::from_unix_seconds(0.0),
    }
}

/// `height_m` over a point `km` east of [`home`].
fn east(km: f64, height_m: f64) -> Antenna {
    let track = GroundTrack::from_bearing(&home(0.0), core::f64::consts::FRAC_PI_2);
    Antenna::Aloft(track.point(km * 1_000.0, height_m))
}

/// One watt on L1 from a mast at [`home`].
fn watt(width_hz: f64) -> Emitter {
    Emitter {
        antenna: Antenna::Mast {
            foot: home(0.0),
            height_m: 10.0,
        },
        band: Band {
            center_hz: L1_HZ,
            width_hz,
        },
        radiated_dbm: 30.0,
    }
}

#[test]
fn a_receiver_lets_in_the_share_of_a_wave_that_lies_in_its_band() {
    let share = |center_mhz: f64, width_mhz: f64| {
        let band = Band {
            center_hz: center_mhz * 1.0e6,
            width_hz: width_mhz * 1.0e6,
        };
        band.share_within(&CHANNEL)
    };
    let near = |got: f64, want: f64| assert!((got - want).abs() < 1.0e-6, "{got} not {want}");
    near(share(1_575.42, 0.0), 1.0);
    near(share(1_575.42, 1.0), 1.0);
    near(share(1_575.42, 20.0), 0.1);
    near(share(1_576.42, 2.0), 0.5);
    near(share(1_578.0, 0.0), 0.0);
    near(share(1_600.0, 10.0), 0.0);
}

#[test]
fn a_wave_comes_in_from_its_transmitter_with_what_the_path_left_of_it() {
    let one = [watt(1.0e6)];
    let here = east(10.0, 1_000.0);
    let waves = over(&PLAIN, &one)
        .arrivals(&here, &CHANNEL, -110.0)
        .unwrap();
    let [wave] = waves.as_slice() else {
        panic!("{} waves", waves.len());
    };
    // 32.45 dB + 20 log of 10.05 km + 20 log of 1575.42 MHz.
    let by_hand = 30.0 - (32.45 + 20.04 + 63.95);
    assert!(
        (wave.power_dbm - by_hand).abs() < 0.5,
        "{:.1} dBm",
        wave.power_dbm
    );
    let place = geodetic_to_ecef(&here.position());
    let mast = geodetic_to_ecef(&home(10.0));
    assert!(wave.toward.distance((mast - place).normalize()) < 1.0e-9);
}

#[test]
fn a_ridge_keeps_a_wave_away() {
    let one = [watt(1.0e6)];
    let here = east(10.0, 100.0);
    let level = |land: &Ridge| {
        let waves = over(land, &one).arrivals(&here, &CHANNEL, -200.0).unwrap();
        waves.first().map(|wave| wave.power_dbm).unwrap()
    };
    let (open, hidden) = (level(&PLAIN), level(&Ridge(4_000.0, 6_000.0)));
    assert!(
        hidden < open - 25.0,
        "{open:.1} dBm open, {hidden:.1} dBm hidden"
    );
}

#[test]
fn nothing_comes_in_from_another_band() {
    let other = Emitter {
        band: Band {
            center_hz: 915.0e6,
            width_hz: 26.0e6,
        },
        ..watt(0.0)
    };
    let there = [other];
    let scene = over(&PLAIN, &there);
    let here = east(1.0, 300.0);
    assert!(scene.arrivals(&here, &CHANNEL, -110.0).unwrap().is_empty());
}

#[test]
fn the_antenna_weighs_the_waves_by_where_they_come_from() {
    let two = [
        watt(0.0),
        Emitter {
            antenna: east(40.0, 1_000.0),
            ..watt(0.0)
        },
    ];
    let here = east(20.0, 1_000.0);
    let scene = over(&PLAIN, &two);
    let sum = |gain: &dyn Fn(DVec3) -> f64| {
        scene
            .interference_mw(&here, &CHANNEL, -110.0, 0.0, gain)
            .unwrap()
    };
    let waves = scene.arrivals(&here, &CHANNEL, -110.0).unwrap();
    let west = waves.first().unwrap();
    let all = sum(&|_| 0.0);
    let half = sum(&|toward| {
        if toward.dot(west.toward) > 0.9 {
            0.0
        } else {
            -300.0
        }
    });
    assert!((to_db(half) - west.power_dbm).abs() < 1.0e-6);
    assert!(
        (to_db(all / half) - 3.0).abs() < 0.3,
        "{:.2} dB",
        to_db(all / half)
    );
}

/// A receiver open to 1 MHz with a noise figure of 10 dB, which needs 10 dB over it all.
const LINK: LinkBudget = LinkBudget {
    frequency_hz: L1_HZ,
    radiated_dbm: 50.0,
    weakest_dbm: -94.0,
    bandwidth_hz: 1.0e6,
    lead_db: 10.0,
};

#[test]
fn a_link_loses_what_others_add_to_its_noise() {
    let noise_dbm = receiver_noise_dbm(LINK.bandwidth_hz, 10.0);
    assert!((LINK.weakest_dbm - LINK.lead_db - noise_dbm).abs() < 0.1);
    let (from, to) = (east(1.0, 3_000.0), east(30.0, 3_000.0));
    let margin = |emitters: &[Emitter]| {
        LINK.margin_db(over(&PLAIN, emitters), &from, &to, 10.0)
            .unwrap()
    };
    let quiet = margin(&[]);
    // At 30.2 km a wave of 30 dBm has 126 dB less: these stand 10 dB under, at, and 30 dB
    // over the noise.
    let jammer = |over_noise_db: f64| Emitter {
        radiated_dbm: noise_dbm + 126.0 + over_noise_db,
        ..watt(0.0)
    };
    let cost = |over_noise_db| quiet - margin(&[jammer(over_noise_db)]);
    assert!((cost(-10.0) - 0.41).abs() < 0.1, "{:.2} dB", cost(-10.0));
    assert!((cost(0.0) - 3.0).abs() < 0.4, "{:.2} dB", cost(0.0));
    assert!((cost(30.0) - 30.0).abs() < 0.7, "{:.2} dB", cost(30.0));
}
