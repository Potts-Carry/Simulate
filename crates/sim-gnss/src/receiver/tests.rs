use sim_atmosphere::StandardAtmosphere;
use sim_geo::UtcTime;
use sim_rf::{Band, Emitter, GroundTrack, RadarSurface, SurfaceKind, SurfacePatch};
use sim_scenery::SceneryError;
use sim_spacetime::TICKS_PER_SECOND;

use super::*;
use crate::antenna::L1_HZ;

struct Plain;

impl RadarSurface for Plain {
    fn patch(&self, _position: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        Ok(Some(SurfacePatch {
            height_m: 0.0,
            kind: SurfaceKind::Land,
        }))
    }
}

fn home(height_m: f64) -> Geodetic {
    Geodetic::from_degrees(39.7, -75.5, height_m)
}

/// Milliwatts from a mast `km` north of [`home`], over `width_hz`.
fn jammer(km: f64, radiated_mw: f64, width_hz: f64) -> Emitter {
    let track = GroundTrack::from_bearing(&home(0.0), 0.0);
    Emitter {
        antenna: Antenna::Mast {
            foot: track.point(km * 1_000.0, 0.0),
            height_m: 3.0,
        },
        band: Band {
            center_hz: L1_HZ,
            width_hz,
        },
        radiated_dbm: to_db(radiated_mw),
    }
}

fn clock(seconds: f64) -> UtcTime {
    UtcTime::from_unix_seconds(1.76e9 + seconds)
}

fn listen(set: &mut Receiver, seconds: f64, height_m: f64, emitters: &[Emitter]) {
    listen_leaning(set, seconds, height_m, 0.0, emitters);
}

/// One look at the sky with the antenna leaning `lean_deg` to the south.
fn listen_leaning(
    set: &mut Receiver,
    seconds: f64,
    height_m: f64,
    lean_deg: f64,
    emitters: &[Emitter],
) {
    let scene = RfScene {
        air: &StandardAtmosphere,
        surface: &Plain,
        emitters,
        utc: clock(seconds),
    };
    let ticks = (seconds * TICKS_PER_SECOND as f64).round() as u128;
    let here = home(height_m);
    let (sin, cos) = lean_deg.to_radians().sin_cos();
    let up = LocalFrame::at(&here).ned_to_ecef() * DVec3::new(-sin, 0.0, -cos);
    set.advance(SimInstant::from_ticks_u128(ticks), &here, up, scene)
        .unwrap();
}

/// How many satellites `set` hears.
fn followed(set: &Receiver) -> usize {
    let heard = |one: &&SatelliteInView| one.cn0_db_hz.is_some();
    set.in_view().iter().filter(heard).count()
}

#[test]
fn a_set_under_an_open_sky_has_a_corrected_position_at_once() {
    let mut set = Receiver::default();
    listen(&mut set, 0.0, 1_000.0, &[]);
    let solution = set.solution().unwrap();
    assert!(solution.corrected);
    assert!(solution.accuracy.horizontal_m < 2.0, "{solution:?}");
    assert!(solution.protection.is_some());
    assert_eq!(solution.strain, 1.0);
    assert_eq!(set.noise_rise_db(), 0.0);
    assert!(set.in_view().len() >= 7, "{:?}", set.in_view());
    for one in set.in_view() {
        assert!((36.0..50.0).contains(&one.cn0_db_hz.unwrap()), "{one:?}");
        assert_eq!(one.stage, Stage::Used);
        assert_eq!(one.corrected, one.prn < FIRST_CORRECTOR);
        assert!(one.elevation_rad >= MASK_DEG.to_radians());
    }
}

/// The formula of the textbooks: noise as wide as `width_hz` counts by its density.
#[test]
fn a_jammer_lowers_every_satellite_by_its_density() {
    let mut clear = Receiver::default();
    listen(&mut clear, 0.0, 2_000.0, &[]);
    for (width_hz, counted_hz) in [(1.0e3, 1.5345e6), (5.0e6, 5.0e6), (20.0e6, 20.0e6)] {
        let mut jammed = Receiver::default();
        let one = [jammer(20.0, 10.0, width_hz)];
        listen(&mut jammed, 0.0, 2_000.0, &one);
        let place = home(2_000.0);
        let arrivals = RfScene {
            air: &StandardAtmosphere,
            surface: &Plain,
            emitters: &one,
            utc: clock(0.0),
        }
        .arrivals(&Antenna::Aloft(place), &FRONT_END, -160.0)
        .unwrap();
        // It stands about 6 degrees under the antenna's horizon.
        let below_deg =
            libm::asin(arrivals[0].toward.dot(LocalFrame::at(&place).up())).to_degrees();
        let density_dbm_hz = arrivals[0].power_dbm + gain_db(below_deg) - to_db(counted_hz);
        let rise_db = to_db(1.0 + from_db(density_dbm_hz - NOISE_DBM_HZ));
        assert!((jammed.noise_rise_db() - rise_db).abs() < 1.0e-6);
        assert!(followed(&jammed) >= 4);
        for (before, now) in clear.in_view().iter().zip(jammed.in_view()) {
            if let Some(cn0_db_hz) = now.cn0_db_hz {
                assert!((before.cn0_db_hz.unwrap() - cn0_db_hz - rise_db).abs() < 1.0e-6);
            }
        }
    }
}

#[test]
fn losing_the_position_is_quick_and_getting_it_back_takes_seconds() {
    let mut set = Receiver::default();
    let one = [jammer(0.5, 100.0, 10.0e6)];
    listen(&mut set, 0.0, 300.0, &[]);
    assert!(set.solution().is_some());
    listen(&mut set, 5.0, 300.0, &one);
    assert_eq!(set.solution(), None);
    assert_eq!(followed(&set), 0);
    assert!(set.in_view().iter().all(|one| one.stage == Stage::Sought));
    listen(&mut set, 6.0, 300.0, &[]);
    assert_eq!(set.solution(), None, "it only starts to look for them");
    listen(&mut set, 15.9, 300.0, &[]);
    assert_eq!(set.solution(), None);
    listen(&mut set, 16.0, 300.0, &[]);
    assert_eq!(set.solution().unwrap().strain, 1.0);
}

#[test]
fn interference_that_leaves_the_satellites_strains_the_position() {
    let mut set = Receiver::default();
    listen(&mut set, 0.0, 2_000.0, &[]);
    let mut rises = Vec::new();
    for km in [30.0, 20.0, 12.0, 8.0] {
        listen(&mut set, 1.0, 2_000.0, &[jammer(km, 10.0, 10.0e6)]);
        let strain = set.solution().map(|s| s.strain);
        rises.push((km, set.noise_rise_db(), strain, followed(&set)));
    }
    let strains: Vec<f64> = rises.iter().filter_map(|r| r.2).collect();
    assert!(strains.len() >= 2, "{rises:?}");
    assert!(strains.is_sorted() && strains[0] > 1.0, "{rises:?}");
}

/// Distances published for such jammers near the ground. The strongest that Mitch and others
/// measured (ION GNSS 2011, tables 2 to 4), 642 mW over 12 MHz, denies a position 3.8 to 6.1 km
/// away; the antenna's back toward it costs the aircraft some of that. One for a cigarette
/// lighter takes the position away within about 200 m, as GPS World's tests in cars found.
#[test]
fn jammers_reach_as_far_as_the_measured_ones() {
    let reach_km = |radiated_mw: f64, width_hz: f64| {
        let denied = |km: f64| {
            let mut set = Receiver::default();
            listen(&mut set, 0.0, 30.0, &[]);
            listen(&mut set, 1.0, 30.0, &[jammer(km, radiated_mw, width_hz)]);
            set.solution().is_none()
        };
        let steps = (1..400).map(|n| 0.05 * f64::from(n));
        steps.take_while(|&km| denied(km)).last().unwrap()
    };
    let strong = reach_km(642.0, 12.0e6);
    let small = reach_km(23.0, 57.0e6);
    assert!((2.0..6.1).contains(&strong), "{strong} km");
    assert!((0.1..0.5).contains(&small), "{small} km");
}

#[test]
fn an_antenna_turned_away_hears_a_low_satellite_less() {
    let faintest = |lean_deg: f64| {
        let mut set = Receiver::default();
        listen_leaning(&mut set, 0.0, 1_000.0, 0.0, &[]);
        listen_leaning(&mut set, 1.0, 1_000.0, lean_deg, &[]);
        let ratios = set.in_view().iter().filter_map(|one| one.cn0_db_hz);
        ratios.fold(f64::INFINITY, f64::min)
    };
    let (level, leaning) = (faintest(0.0), faintest(60.0));
    assert!(leaning < level - 3.0, "{leaning} against {level}");
}

#[test]
fn a_clock_set_back_does_not_shorten_the_search() {
    let mut set = Receiver::default();
    let one = [jammer(0.5, 100.0, 10.0e6)];
    listen(&mut set, 100.0, 300.0, &one);
    listen(&mut set, 101.0, 300.0, &[]);
    listen(&mut set, 50.0, 300.0, &[]);
    listen(&mut set, 59.0, 300.0, &[]);
    assert_eq!(set.solution(), None);
    listen(&mut set, 60.0, 300.0, &[]);
    assert!(set.solution().is_some());
}

/// A satellite sends the data a position needs in 30 seconds, and the set keeps them when it
/// loses the signal.
#[test]
fn a_rising_satellite_serves_once_its_data_are_in() {
    let mut set = Receiver::default();
    listen(&mut set, 0.0, 1_000.0, &[]);
    let first: Vec<u8> = set.in_view().iter().map(|one| one.prn).collect();
    let mut stages = Vec::new();
    let mut seconds = 0.0;
    while seconds < 7_200.0 && stages.last() != Some(&Stage::Used) {
        seconds += 5.0;
        listen(&mut set, seconds, 1_000.0, &[]);
        let risen = set.in_view().iter().find(|one| !first.contains(&one.prn));
        stages.extend(risen.map(|one| one.stage));
    }
    let lasts = |stage| stages.iter().filter(|s| **s == stage).count();
    assert_eq!(lasts(Stage::Collecting), 6, "30 seconds: {stages:?}");
    assert!(lasts(Stage::Sought) >= 2 && stages.is_sorted_by_key(|s| *s as u8));
}

#[test]
fn the_outlook_is_what_an_undisturbed_set_finds() {
    let mut set = Receiver::default();
    listen(&mut set, 0.0, 1_000.0, &[]);
    let (sky, solution) = outlook(&home(1_000.0), clock(0.0));
    assert_eq!(sky, set.in_view());
    assert_eq!(solution.as_ref(), set.solution());
}
