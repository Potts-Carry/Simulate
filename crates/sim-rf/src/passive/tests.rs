use sim_atmosphere::StandardAtmosphere;
use sim_geo::{Geodetic, UtcTime, geodetic_to_ecef};
use sim_scenery::SceneryError;

use super::*;
use crate::fixtures::{from_home_m, home};
use crate::{Emitter, GroundTrack, RadarSurface, SurfaceKind, SurfacePatch};

const RADAR_HZ: f64 = 5.370e9;

struct Ridge(f64, f64);

impl RadarSurface for Ridge {
    fn patch(&self, position: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        let inside = (self.0..self.1).contains(&from_home_m(position));
        Ok(Some(SurfacePatch {
            height_m: if inside { 500.0 } else { 0.0 },
            kind: SurfaceKind::Land,
        }))
    }
}

const PLAIN: Ridge = Ridge(0.0, 0.0);

fn scene<'a>(land: &'a dyn RadarSurface, emitters: &'a [Emitter], t_s: f64) -> RfScene<'a> {
    RfScene {
        air: &StandardAtmosphere,
        surface: land,
        emitters,
        utc: UtcTime::from_unix_seconds(1_780_000_000.0 + t_s),
    }
}

fn east(km: f64, height_m: f64) -> Antenna {
    let track = GroundTrack::from_bearing(&home(0.0), core::f64::consts::FRAC_PI_2);
    Antenna::Aloft(track.point(km * 1_000.0, height_m))
}

fn radar_jammer(power_dbm: f64) -> Emitter {
    Emitter {
        antenna: Antenna::Mast {
            foot: home(0.0),
            height_m: 10.0,
        },
        band: Band {
            center_hz: RADAR_HZ,
            width_hz: 5.0e6,
        },
        radiated_dbm: power_dbm,
    }
}

fn bearing_error_deg(measured_rad: f64, truth_rad: f64) -> f64 {
    let diff = (measured_rad - truth_rad).rem_euclid(TAU);
    let wrapped = if diff > core::f64::consts::PI {
        diff - TAU
    } else {
        diff
    };
    wrapped.to_degrees().abs()
}

#[test]
fn silent_scene_yields_no_intercepts_or_tracks() {
    let mut rx = PassiveReceiver::new(PassiveSpec::wideband(), 42).unwrap();
    let got = rx
        .listen(&east(5.0, 1_000.0), scene(&PLAIN, &[], 0.0))
        .unwrap();
    assert!(got.is_empty());
    assert!(rx.intercepts().is_empty());
    assert!(rx.tracks().is_empty());
}

#[test]
fn detects_in_band_emitter_and_ignores_hidden_or_out_of_band() {
    let mut rx = PassiveReceiver::new(PassiveSpec::wideband(), 7).unwrap();
    let emitter = radar_jammer(50.0);
    let here = east(10.0, 100.0);
    let found = rx.listen(&here, scene(&PLAIN, &[emitter], 0.0)).unwrap();
    let [intercept] = found else {
        panic!("expected 1 intercept, got {}", found.len());
    };
    assert_eq!(intercept.band, emitter.band);
    assert!(intercept.snr_db > 10.0);
    assert!(bearing_error_deg(intercept.azimuth_rad, 3.0 * core::f64::consts::FRAC_PI_2) < 10.0);
    assert_eq!(rx.tracks().len(), 1);
    assert!(rx.tracks()[0].fix.is_none());

    let hidden = rx
        .listen(&here, scene(&Ridge(4_000.0, 6_000.0), &[emitter], 1.0))
        .unwrap();
    assert!(hidden.is_empty());

    let low_band = Emitter {
        band: Band {
            center_hz: 100.0e6,
            width_hz: 1.0e6,
        },
        ..emitter
    };
    let out_of_band = rx.listen(&here, scene(&PLAIN, &[low_band], 2.0)).unwrap();
    assert!(out_of_band.is_empty());
}

#[test]
fn bearing_error_tightens_with_snr_and_repeats_deterministically() {
    let weak = radar_jammer(40.0);
    let strong = radar_jammer(60.0);
    let here = east(10.0, 1_000.0);
    let run = |seed: u64, emitter: Emitter| {
        let mut rx = PassiveReceiver::new(PassiveSpec::wideband(), seed).unwrap();
        let list = rx.listen(&here, scene(&PLAIN, &[emitter], 0.0)).unwrap();
        list[0]
    };
    assert_eq!(run(99, strong), run(99, strong));
    assert!(run(99, strong).sigma_rad < run(99, weak).sigma_rad);
}

#[test]
fn flying_toward_emitter_gives_no_fix_while_crossing_triangulates() {
    let emitter = radar_jammer(60.0);
    let mut head_on = PassiveReceiver::new(PassiveSpec::wideband(), 12).unwrap();
    for step in 0..20 {
        let km = 20.0 - 0.5 * f64::from(step);
        head_on
            .listen(
                &east(km, 1_000.0),
                scene(&PLAIN, &[emitter], f64::from(step)),
            )
            .unwrap();
    }
    assert_eq!(head_on.tracks().len(), 1);
    assert!(head_on.tracks()[0].fix.is_none());

    let mut crossing = PassiveReceiver::new(PassiveSpec::wideband(), 12).unwrap();
    let east_base =
        GroundTrack::from_bearing(&home(0.0), core::f64::consts::FRAC_PI_2).point(5_000.0, 1_000.0);
    let north_track = GroundTrack::from_bearing(&east_base, 0.0);
    for step in 0..24 {
        let along_m = -4_000.0 + 400.0 * f64::from(step);
        let pos = Antenna::Aloft(north_track.point(along_m, 1_000.0));
        crossing
            .listen(&pos, scene(&PLAIN, &[emitter], f64::from(step)))
            .unwrap();
    }
    let fix = crossing.tracks()[0].fix.expect("expected triangulated fix");
    let err_m = geodetic_to_ecef(&fix.position).distance(geodetic_to_ecef(&home(1_000.0)));
    assert!(
        err_m < fix.accuracy_m.max(800.0),
        "{err_m:.0} m vs {:.0} m",
        fix.accuracy_m
    );
    assert!(fix.span_deg > MIN_SPAN_DEG);
    assert!(fix.samples >= 20);
}

#[test]
fn clock_rewind_resets_history_and_tracks() {
    let emitter = radar_jammer(60.0);
    let mut rx = PassiveReceiver::new(PassiveSpec::wideband(), 5).unwrap();
    let here = east(5.0, 1_000.0);
    rx.listen(&here, scene(&PLAIN, &[emitter], 10.0)).unwrap();
    assert_eq!(rx.tracks().len(), 1);
    rx.listen(&here, scene(&PLAIN, &[], 5.0)).unwrap();
    assert!(rx.tracks().is_empty());
    assert!(rx.intercepts().is_empty());
}
