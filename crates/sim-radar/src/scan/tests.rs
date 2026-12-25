use core::cell::Cell;

use glam::DVec3;
use sim_atmosphere::AtmosphereField;
use sim_rf::{RadarSurface, RfError};
use sim_spacetime::TICKS_PER_SECOND;

use super::*;
use crate::fixtures::{Broken, Rain, Unmapped, dry, from_home_m, home, in_the_east, utc};

fn instant(seconds: f64) -> SimInstant {
    SimInstant::from_ticks_u128((seconds * TICKS_PER_SECOND as f64).round() as u128)
}

/// Hanging still, 10 km up.
fn still(seconds: f64) -> RadarPlatform {
    RadarPlatform {
        at: instant(seconds),
        position: home(10_000.0),
        velocity_ned_m_s: DVec3::ZERO,
        heading_rad: 0.0,
        pitch_rad: 0.0,
        roll_rad: 0.0,
    }
}

fn scene<'a>(
    air: &'a dyn AtmosphereField,
    surface: &'a dyn RadarSurface,
    seconds: f64,
) -> RfScene<'a> {
    RfScene {
        air,
        surface,
        emitters: &[],
        utc: utc().advanced_by(seconds),
    }
}

/// A set reaching out to 20 miles, which keeps the tests short.
fn radar(seed: u64) -> WeatherRadar {
    let mut radar = WeatherRadar::new(RadarSpec::wp3d_lower_fuselage(), seed).unwrap();
    radar.set_controls(RadarControls {
        range_nm: 20.0,
        ..RadarControls::default()
    });
    radar
}

/// Runs `radar` over uniform rain, calling it at each of `times`.
fn sweep(radar: &mut WeatherRadar, times: impl IntoIterator<Item = f64>) -> u32 {
    let air = Rain(|_: &Geodetic| 10.0);
    times
        .into_iter()
        .map(|t| radar.advance(&still(t), scene(&air, &Unmapped, t)).unwrap())
        .sum()
}

/// Fills the scope of `radar` over the same rain.
fn fill(radar: &mut WeatherRadar, at: f64) -> u32 {
    let air = Rain(|_: &Geodetic| 10.0);
    radar
        .fill_scope(&still(at), scene(&air, &Unmapped, at))
        .unwrap()
}

#[test]
fn the_scope_fills_as_the_antenna_turns() {
    let mut radar = radar(1);
    assert_eq!(radar.newest_radial(), None);
    assert_eq!(sweep(&mut radar, [0.0]), 1);
    assert_eq!(sweep(&mut radar, [1.0]), 12);
    assert_eq!(radar.radials().count(), 13);
    assert_eq!(radar.newest_radial().unwrap().azimuth_deg, 12.5);
    assert!(radar.radial_toward(5.0).is_some());
    assert!(radar.radial_toward(-10.0).is_none());
    sweep(&mut radar, [15.0]);
    assert!(radar.radial_toward(-10.0).is_none());
    sweep(&mut radar, [29.95]);
    assert_eq!(radar.radials().count(), 360);
    assert!(radar.radial_toward(-10.0).is_some());
    let first = radar.radial_toward(0.0).unwrap().at;
    sweep(&mut radar, [30.0]);
    let again = radar.radial_toward(0.0).unwrap().at;
    assert_eq!(again.duration_since(first).as_seconds(), 30.0);
}

#[test]
fn the_picture_does_not_depend_on_how_time_is_sliced() {
    let mut fine = radar(1);
    let mut coarse = radar(1);
    let frames = (0..=240).map(|frame| f64::from(frame) / 60.0);
    assert_eq!(sweep(&mut fine, frames), 49);
    sweep(&mut coarse, [0.0, 2.7, 4.0]);
    assert_eq!(fine, coarse);
}

#[test]
fn a_run_repeats_with_its_seed_and_differs_with_another() {
    let mut runs = [radar(1), radar(1), radar(2)];
    for run in &mut runs {
        sweep(run, [0.0, 2.0]);
    }
    assert_eq!(runs[0], runs[1]);
    assert_ne!(
        runs[0].newest_radial().unwrap().gates_dbz,
        runs[2].newest_radial().unwrap().gates_dbz
    );
}

#[test]
fn a_restored_clone_replays_the_same_sweep() {
    let mut radar = radar(1);
    sweep(&mut radar, [0.0, 2.0]);
    let snapshot = radar.clone();
    sweep(&mut radar, [5.0]);
    let mut replay = snapshot;
    sweep(&mut replay, [3.0, 5.0]);
    assert_eq!(radar, replay);
}

#[test]
fn a_clock_set_back_forgets_the_radials_it_undid() {
    let mut radar = radar(1);
    sweep(&mut radar, [0.0, 4.0]);
    assert_eq!(sweep(&mut radar, [2.0]), 0);
    assert_eq!(radar.radials().count(), 25);
    assert_eq!(sweep(&mut radar, [2.5]), 6);
}

#[test]
fn a_filled_scope_lacks_no_bearing_and_sweeps_on() {
    let mut radar = radar(1);
    sweep(&mut radar, [3.0]);
    let painted = radar.newest_radial().cloned();
    assert_eq!(fill(&mut radar, 3.0), 359);
    assert_eq!(radar.radials().count(), 360);
    assert_eq!(radar.newest_radial().cloned(), painted);
    assert_eq!(fill(&mut radar, 3.0), 0);
    assert_eq!(sweep(&mut radar, [3.5]), 6);
}

#[test]
fn a_long_gap_paints_one_turn_and_no_more() {
    let mut radar = radar(1);
    assert_eq!(sweep(&mut radar, [0.0, 1_000.0]), 361);
    let oldest = radar.radials().map(|radial| radial.at).min().unwrap();
    assert!(instant(1_000.0).duration_since(oldest).as_seconds() < 30.0);
}

/// 300 x 10^1.35, less the loss on the way there and back, averaged over a
/// turn of gates to within its own scatter.
#[test]
fn the_set_reads_the_rain_it_looks_at() {
    let mut radar = radar(1);
    sweep(&mut radar, [0.0, 29.95]);
    let range_m = 30.0e3;
    let read: f64 = radar
        .radials()
        .map(|radial| 10.0_f64.powf(f64::from(radial.dbz_at(range_m).unwrap()) * 0.1))
        .sum::<f64>()
        / 360.0;
    let gate_km = 30.375;
    let want = 6_716.16 * 10.0_f64.powf(-0.2 * 0.015_46 * gate_km);
    assert!((read / want - 1.0).abs() < 0.06, "{read} against {want}");
}

#[test]
fn rain_shows_only_on_the_bearing_and_range_it_falls_at() {
    let mut radar = radar(1);
    let air = Rain(|at: &Geodetic| {
        let out = from_home_m(at);
        let east = at.lon_rad > home(0.0).lon_rad;
        if east && (15.0e3..20.0e3).contains(&out) {
            20.0
        } else {
            0.0
        }
    });
    for t in [0.0, 29.95] {
        radar.advance(&still(t), scene(&air, &Unmapped, t)).unwrap();
    }
    let read = |bearing: f64, out: f64| radar.radial_toward(bearing).unwrap().dbz_at(out);
    let echo = read(90.0, 17.5e3).unwrap();
    assert!((35.0..48.0).contains(&echo), "{echo}");
    assert_eq!(read(90.0, 10.0e3), None);
    assert_eq!(read(270.0, 17.5e3), None);
    assert_eq!(read(90.0, -1.0), None);
    assert_eq!(read(90.0, 400.0e3), None);
}

#[test]
fn radials_start_where_the_aircraft_was() {
    let mut radar = radar(1);
    let air = dry();
    let mut platform = still(10.0);
    platform.velocity_ned_m_s = DVec3::new(100.0, 0.0, -5.0);
    radar
        .advance(&still(0.0), scene(&air, &Unmapped, 0.0))
        .unwrap();
    radar
        .advance(&platform, scene(&air, &Unmapped, 10.0))
        .unwrap();
    // Two seconds before the platform's fix.
    let radial = radar.radial_toward(96.5).unwrap();
    assert_eq!(radial.at, instant(8.0));
    assert!((radial.origin.height_m - 9_990.0).abs() < 1.0e-6);
    let south_m = from_home_m(&radial.origin);
    assert!((south_m - 200.0).abs() < 1.0, "{south_m}");
    assert!(radial.origin.lat_rad < platform.position.lat_rad);
}

#[test]
fn knobs_stop_at_their_ends_and_ignore_nonsense() {
    let mut radar = radar(1);
    radar.set_controls(RadarControls {
        transmitting: true,
        tilt_deg: 90.0,
        range_nm: 9_000.0,
        gain_db: -400.0,
    });
    let end = radar.controls();
    assert_eq!((end.tilt_deg, end.gain_db), (10.0, -40.0));
    // 200 pulses a second reach 749.48 km between them.
    assert!((end.range_nm - 404.69).abs() < 0.01, "{}", end.range_nm);
    radar.set_controls(RadarControls {
        transmitting: true,
        tilt_deg: f64::NAN,
        range_nm: f64::INFINITY,
        gain_db: f64::NAN,
    });
    assert_eq!(radar.controls(), end);
}

#[test]
fn a_set_that_does_not_transmit_shows_nothing() {
    let mut radar = radar(1);
    sweep(&mut radar, [0.0, 2.0]);
    radar.set_controls(RadarControls {
        transmitting: false,
        ..radar.controls()
    });
    assert_eq!(radar.radials().count(), 0);
    assert_eq!(sweep(&mut radar, [3.0]), 0);
}

#[test]
fn the_mount_holds_the_beam_level_until_it_runs_out_of_travel() {
    let radar = radar(1);
    let bank = |degrees: f64| RadarPlatform {
        heading_rad: 1.0,
        roll_rad: degrees.to_radians(),
        ..still(0.0)
    };
    let right = 1.0 + core::f64::consts::FRAC_PI_2;
    let elevation = |platform: &RadarPlatform, bearing| radar.elevation_deg(platform, bearing);
    assert!(elevation(&bank(9.0), right).abs() < 1.0e-12);
    assert!((elevation(&bank(25.0), right) + 15.0).abs() < 1.0e-9);
    assert!((elevation(&bank(25.0), right + core::f64::consts::PI) - 15.0).abs() < 1.0e-9);
    let climb = RadarPlatform {
        pitch_rad: 14.0_f64.to_radians(),
        ..bank(0.0)
    };
    assert!((elevation(&climb, 1.0) - 4.0).abs() < 1.0e-9);
}

#[test]
fn a_platform_that_is_not_a_number_is_named_and_paints_nothing() {
    let mut radar = radar(1);
    let mut platform = still(0.0);
    platform.roll_rad = f64::NAN;
    let air = dry();
    let refused = radar.advance(&platform, scene(&air, &Unmapped, 0.0));
    assert!(matches!(
        refused,
        Err(RadarError::NonFinitePlatform { field: "roll" })
    ));
    assert_eq!(radar.radials().count(), 0);
}

#[test]
fn a_failure_keeps_the_radials_painted_before_it() {
    let mut radar = radar(1);
    let air = dry();
    // Twenty miles are 50 gates: enough ground for four radials.
    let ground = Broken {
        reads: Cell::new(220),
    };
    radar
        .advance(&still(0.0), scene(&air, &ground, 0.0))
        .unwrap();
    let failed = radar.advance(&still(1.0), scene(&air, &ground, 1.0));
    assert!(matches!(
        failed,
        Err(RadarError::Rf(RfError::Surface { .. }))
    ));
    assert_eq!(radar.radials().count(), 4);
    assert_eq!(sweep(&mut radar, [1.0]), 9);
}

/// Radio networks of a watt at 5 GHz draw such lines on real weather radars. The set takes the
/// wave for echo and corrects it for range, so it brightens by 6 dB with every doubling. The
/// aircraft is low, with the mast in its beam.
#[test]
fn a_transmitter_draws_a_line_toward_itself() {
    let mut radar = radar(1);
    let air = dry();
    let network = [in_the_east(radar.spec().set.frequency_hz, 30.0)];
    for t in [0.0, 29.95] {
        let scene = RfScene {
            emitters: &network,
            ..scene(&air, &Unmapped, t)
        };
        let low = RadarPlatform {
            position: home(1_000.0),
            ..still(t)
        };
        radar.advance(&low, scene).unwrap();
    }
    let lit = |bearing: f64| {
        let gates = &radar.radial_toward(bearing).unwrap().gates_dbz;
        gates.iter().flatten().count() as f64 / gates.len() as f64
    };
    assert_eq!(lit(90.0), 1.0);
    for bearing in [0.0, 70.0, 110.0, 270.0] {
        assert!(lit(bearing) < 0.1, "{} at {bearing}", lit(bearing));
    }
    let near = |out_m: f64| {
        let gates = &radar.radial_toward(90.0).unwrap();
        let mean = (-8..=8).map(|n| gates.dbz_at(out_m + 400.0 * f64::from(n)).unwrap());
        mean.sum::<f32>() / 17.0
    };
    let brighter = near(30.0e3) - near(15.0e3);
    assert!((brighter - 6.0).abs() < 1.5, "{brighter} dB");
}
