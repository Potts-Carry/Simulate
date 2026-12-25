use core::cell::Cell;

use sim_atmosphere::AtmosphereField;
use sim_rf::{RadarSurface, RfError};
use sim_spacetime::{TICKS_PER_SECOND, TickSpan};

use super::*;
use crate::fixtures::{Broken, Rain, Unmapped, WIND_M_S, dry, home, in_the_east, utc};

const FORWARD: DVec3 = DVec3::new(120.0, 0.0, 0.0);

/// Coarse in range and turn, which keeps the tests short.
fn spec() -> TailSpec {
    TailSpec {
        gate_m: 300.0,
        gates: 60,
        rays_per_sweep: 60,
        ..TailSpec::wp3d_tail()
    }
}

fn radar(seed: u64) -> TailRadar {
    TailRadar::new(spec(), seed).unwrap()
}

/// Flying north over the test home at 6 km.
fn flying(seconds: f64) -> RadarPlatform {
    let start = home(6_000.0);
    RadarPlatform {
        at: SimInstant::from_ticks_u128((seconds * TICKS_PER_SECOND as f64).round() as u128),
        position: Geodetic {
            lat_rad: start.lat_rad + FORWARD.x * seconds / 6.35e6,
            ..start
        },
        velocity_ned_m_s: FORWARD,
        heading_rad: 0.0,
        pitch_rad: 0.0,
        roll_rad: 0.0,
    }
}

fn own() -> OwnMotion {
    OwnMotion {
        velocity_ned_m_s: FORWARD,
        wind_ned_m_s: DVec3::new(0.0, WIND_M_S, 0.0),
    }
}

fn scene<'a>(air: &'a dyn AtmosphereField, surface: &'a dyn RadarSurface, s: f64) -> RfScene<'a> {
    RfScene {
        air,
        surface,
        emitters: &[],
        utc: utc().advanced_by(s),
    }
}

/// Flies `radar` through even rain, calling it at each of `times`.
fn fly(radar: &mut TailRadar, times: impl IntoIterator<Item = f64>) -> u32 {
    let air = Rain(|_: &Geodetic| 10.0);
    times
        .into_iter()
        .map(|t| {
            radar
                .advance(&flying(t), &own(), scene(&air, &Unmapped, t))
                .unwrap()
        })
        .sum()
}

#[test]
fn the_two_beams_take_turns_a_sweep_at_a_time() {
    let mut radar = radar(1);
    assert!(radar.newest_ray().is_none());
    assert_eq!(fly(&mut radar, [0.0, 5.95]), 60);
    assert!(radar.rays().all(|ray| ray.beam == TailBeam::Fore));
    assert_eq!(fly(&mut radar, [6.0]), 1);
    let first_aft = radar.newest_ray().unwrap();
    assert_eq!(first_aft.beam, TailBeam::Aft);
    assert!(first_aft.direction_ned.x < 0.0);
    assert!(radar.ray_toward(TailBeam::Fore, 3.0).is_some());
    assert_eq!(radar.ray_toward(TailBeam::Aft, 90.0), None);
    fly(&mut radar, [11.95]);
    assert_eq!(radar.rays().count(), 120);
    let right = radar.ray_toward(TailBeam::Fore, 93.0).unwrap();
    assert!(right.direction_ned.y > 0.9 && right.direction_ned.x > 0.3);
    assert_eq!(radar.ray_toward(TailBeam::Fore, f64::NAN), None);
}

#[test]
fn a_run_does_not_depend_on_how_time_is_sliced() {
    let (mut fine, mut coarse) = (radar(1), radar(1));
    fly(&mut fine, (0..=400).map(|n| f64::from(n) / 20.0));
    // One call paints with the flight path of its own moment, so the slices
    // may differ only in how often the set is asked.
    fly(&mut coarse, (0..=200).map(|n| f64::from(n) / 10.0));
    let shape = |radar: &TailRadar| -> Vec<_> {
        let of = |ray: &TailRay| (ray.at, ray.beam, ray.gates.len());
        radar.rays().map(of).collect()
    };
    assert_eq!(shape(&fine), shape(&coarse));
    for (a, b) in fine.rays().zip(coarse.rays()) {
        for (a, b) in a.gates.iter().zip(&b.gates) {
            let (a, b) = (a.speed_m_s().unwrap_or(0.0), b.speed_m_s().unwrap_or(0.0));
            assert!((a - b).abs() < 1.0e-2, "{a} {b}");
        }
    }
}

#[test]
fn a_restored_clone_flies_the_same_run_again() {
    let mut radar = radar(1);
    fly(&mut radar, [0.0, 7.0]);
    let mut kept = radar.clone();
    let rest = [8.0, 13.0, 19.0];
    fly(&mut radar, rest);
    fly(&mut kept, rest);
    assert_eq!(radar, kept);
}

#[test]
fn another_seed_reads_the_same_rain_with_other_noise() {
    let [mut one, mut same, mut other] = [radar(1), radar(1), radar(2)];
    for run in [&mut one, &mut same, &mut other] {
        fly(run, [0.0, 1.0]);
    }
    assert_eq!(one, same);
    let speeds = |radar: &TailRadar| radar.newest_ray().unwrap().gates.clone();
    assert_ne!(speeds(&one), speeds(&other));
}

#[test]
fn even_wind_comes_back_out_of_the_two_beams() {
    let mut radar = radar(3);
    fly(&mut radar, (0..=60).map(f64::from));
    let winds: Vec<_> = radar.winds().flat_map(|sheet| &sheet.winds).collect();
    assert!(winds.len() > 100, "{} winds", winds.len());
    let mean = |of: fn(&WindEstimate) -> f64| {
        winds.iter().map(|wind| of(wind)).sum::<f64>() / winds.len() as f64
    };
    let (north, east) = (mean(|w| w.north_m_s), mean(|w| w.east_m_s));
    assert!(north.abs() < 0.3, "{north}");
    assert!((east - WIND_M_S).abs() < 0.3, "{east}");
}

/// Ground speed misread by a metre a second goes straight into the wind.
#[test]
fn the_set_believes_what_the_aircraft_tells_it_of_its_own_flight() {
    let mut radar = radar(3);
    let air = Rain(|_: &Geodetic| 10.0);
    let slow = OwnMotion {
        velocity_ned_m_s: FORWARD - DVec3::X * 4.0,
        ..own()
    };
    for t in (0..=60).map(f64::from) {
        radar
            .advance(&flying(t), &slow, scene(&air, &Unmapped, t))
            .unwrap();
    }
    let winds: Vec<_> = radar.winds().flat_map(|sheet| &sheet.winds).collect();
    let north = winds.iter().map(|w| w.north_m_s).sum::<f64>() / winds.len() as f64;
    assert!((north + 4.0).abs() < 0.4, "{north}");
}

#[test]
fn clear_air_shows_nothing() {
    let mut radar = radar(1);
    let air = dry();
    radar
        .advance(&flying(0.0), &own(), scene(&air, &Unmapped, 0.0))
        .unwrap();
    let painted = radar
        .advance(&flying(6.0), &own(), scene(&air, &Unmapped, 6.0))
        .unwrap();
    assert_eq!(painted, 60);
    let gates = radar.rays().flat_map(|ray| &ray.gates);
    let false_alarms = gates.filter(|gate| gate.dbz().is_some()).count();
    assert!(false_alarms < 20, "{false_alarms}");
    assert_eq!(radar.winds().count(), 0);
}

#[test]
fn switching_off_clears_the_set_and_stops_it() {
    let mut radar = radar(1);
    fly(&mut radar, (0..=30).map(f64::from));
    assert!(radar.winds().count() > 0);
    let on = radar.controls();
    radar.set_controls(TailControls {
        transmitting: false,
        ..on
    });
    assert_eq!(radar.rays().count() + radar.winds().count(), 0);
    assert_eq!(fly(&mut radar, [31.0]), 0);
    radar.set_controls(on);
    assert_eq!(fly(&mut radar, [32.0]), 1);
}

#[test]
fn a_long_gap_repaints_two_sweeps_and_a_clock_run_back_starts_afresh() {
    let mut radar = radar(1);
    fly(&mut radar, [0.0]);
    assert_eq!(fly(&mut radar, [600.0]), 120);
    assert_eq!(fly(&mut radar, [30.0]), 1);
    assert_eq!(radar.rays().count(), 1);
}

#[test]
fn an_error_keeps_what_was_painted_before_it() {
    let mut radar = radar(1);
    let air = Rain(|_: &Geodetic| 10.0);
    let sea = Broken {
        reads: Cell::new(400),
    };
    radar
        .advance(&flying(0.0), &own(), scene(&air, &Unmapped, 0.0))
        .unwrap();
    let failed = radar.advance(&flying(3.0), &own(), scene(&air, &sea, 3.0));
    assert!(matches!(
        failed,
        Err(RadarError::Rf(RfError::Surface { .. }))
    ));
    let kept = radar.rays().count();
    assert!(kept > 1 && kept < 31, "{kept}");
    assert_eq!(fly(&mut radar, [3.0]), 31 - kept as u32);
}

#[test]
fn an_aircraft_that_is_nowhere_is_refused() {
    let mut radar = radar(1);
    let air = dry();
    let lost = RadarPlatform {
        pitch_rad: f64::NAN,
        ..flying(0.0)
    };
    let refused = radar.advance(&lost, &own(), scene(&air, &Unmapped, 0.0));
    assert!(matches!(refused, Err(RadarError::NonFinitePlatform { .. })));
    let odd = TailSpec {
        sweep_period: TickSpan::ZERO,
        ..spec()
    };
    assert!(TailRadar::new(odd, 1).is_err());
}

/// The wave has no one speed, so it covers the rain and says nothing about the wind. The nose
/// points where the beam tilted forward comes to look straight at the mast.
#[test]
fn a_transmitter_blots_out_the_wind_in_its_direction() {
    let mut radar = radar(1);
    let air = Rain(|_: &Geodetic| 10.0);
    let one = [in_the_east(radar.spec().set.frequency_hz, 90.0)];
    for t in [0.0, 5.95] {
        let scene = RfScene {
            emitters: &one,
            ..scene(&air, &Unmapped, t)
        };
        let turned = RadarPlatform {
            heading_rad: 20.0f64.to_radians(),
            ..flying(t)
        };
        radar.advance(&turned, &own(), scene).unwrap();
    }
    let blind = |ray: &&TailRay| {
        let speeds = ray.gates.iter().filter(|gate| gate.speed_m_s().is_some());
        speeds.count() < ray.gates.len() / 4
    };
    let blinded: Vec<_> = radar.rays().filter(blind).collect();
    assert!((1..=3).contains(&blinded.len()), "{} rays", blinded.len());
    for ray in blinded {
        assert!(ray.direction_ned.y > 0.98, "{}", ray.direction_ned);
        assert!(ray.gates.iter().all(|gate| gate.dbz().is_some()));
    }
}
