use sim_geo::Geodetic;
use sim_rf::{RadarSurface, SurfaceKind, SurfacePatch, to_db};
use sim_scenery::SceneryError;
use sim_spacetime::TICKS_PER_SECOND;

use super::*;
use crate::fixtures::{Hills, Unmapped, dry, home, utc};

/// Echo range with the wheels on the ground.
const ZERO_M: f64 = 3.0;

/// The antenna `height_m` over the ellipsoid, rolled `roll_deg`, `reading` thirtieths of a
/// second into the run.
fn banked(height_m: f64, roll_deg: f64, reading: u64) -> RadarPlatform {
    RadarPlatform {
        at: SimInstant::from_ticks_u128(u128::from(reading * TICKS_PER_SECOND / 30)),
        position: home(height_m),
        velocity_ned_m_s: DVec3::ZERO,
        heading_rad: 0.0,
        pitch_rad: 0.0,
        roll_rad: roll_deg.to_radians(),
    }
}

fn altimeter() -> RadioAltimeter {
    RadioAltimeter::new(AltimeterSpec::pulsed_a4(ZERO_M), 7).unwrap()
}

fn over(surface: &dyn RadarSurface) -> RfScene<'_> {
    RfScene {
        air: &StillAir,
        surface,
        emitters: &[],
        utc: utc(),
    }
}

/// Dry air with the test wind.
struct StillAir;

impl sim_atmosphere::AtmosphereField for StillAir {
    fn sample(
        &self,
        position: &Geodetic,
        utc: sim_geo::UtcTime,
    ) -> Result<sim_atmosphere::AtmosphereSample, sim_atmosphere::AtmosphereError> {
        dry().sample(position, utc)
    }
}

/// The first height read from `height_m` over `surface`, rolled `roll_deg`.
fn read(surface: &dyn RadarSurface, height_m: f64, roll_deg: f64) -> Option<f64> {
    let mut altimeter = altimeter();
    altimeter
        .advance(&banked(height_m, roll_deg, 1), over(surface))
        .unwrap();
    altimeter.height_m()
}

/// Echo of the first pulse length of range over `surface`, dB over the receiver's limit.
fn margin_db(surface: &dyn RadarSurface, height_m: f64, roll_deg: f64) -> f64 {
    let spec = AltimeterSpec::pulsed_a4(ZERO_M);
    let echoes = echoes(&spec, &banked(height_m, roll_deg, 1), over(surface)).unwrap();
    let nearest = echoes.first().unwrap().near_m;
    let power: f64 = echoes
        .iter()
        .map(|echo| echo.power_between_w(nearest, nearest + spec.pulse_reach_m()))
        .sum();
    to_db(power) + 30.0 - spec.sensitivity_dbm
}

const PLAIN: Hills<fn(f64) -> f64> = Hills(|_| 0.0);

#[test]
fn over_a_plain_it_reads_the_height_of_the_wheels() {
    for height_m in [5.0, 33.0, 153.0, 603.0, 1_503.0] {
        let read = read(&PLAIN, height_m, 0.0).unwrap();
        let truth = height_m - ZERO_M;
        // The table's own accuracy: half a metre, or two per cent.
        assert!(
            (read - truth).abs() < (0.02 * truth).max(0.45),
            "{read:.2} m from {truth} m"
        );
    }
}

/// The radar equation by hand for flat ground lit one pulse deep: 100 W, two gains of
/// 13 dB less four halves of 6 dB cable, 6.97 cm, -15 dB of ground.
#[test]
fn the_echo_of_a_plain_is_what_the_radar_equation_gives() {
    let height_m = 1_524.0;
    let ring_m2 = TAU * height_m * AltimeterSpec::pulsed_a4(ZERO_M).pulse_reach_m();
    let by_hand = 50.0 + 26.0 - 12.0 + 20.0 * libm::log10(0.0697) - 15.0 - 32.98
        + to_db(ring_m2 / height_m.powi(4))
        + 95.0;
    let modelled = margin_db(&PLAIN, height_m, 0.0);
    // The beam falls off by 1.6 dB at the rim of the disc one pulse lights, 9 degrees out.
    assert!(
        (0.0..1.6).contains(&(by_hand - modelled)),
        "{modelled:.1} dB against {by_hand:.1} dB"
    );
    assert!(modelled > 10.0);
}

#[test]
fn above_its_scale_it_reads_nothing() {
    assert!(read(&PLAIN, 1_520.0, 0.0).is_some());
    assert_eq!(read(&PLAIN, 1_560.0, 0.0), None);
}

#[test]
fn it_reads_true_in_an_ordinary_bank_and_long_in_a_steep_one() {
    let level = read(&PLAIN, 153.0, 0.0).unwrap();
    let banked = read(&PLAIN, 153.0, 40.0).unwrap();
    assert!((banked - level).abs() < 1.0, "{banked:.1} m at 40 degrees");
    // With less echo to spare, the first ground it hears lies out where the beam points.
    let steep = read(&PLAIN, 903.0, 50.0).unwrap();
    assert!(
        (1_000.0..1_400.0).contains(&steep),
        "{steep:.0} m from 900 m"
    );
    // Farther over, all the ground in the beam is too far away.
    assert_eq!(read(&PLAIN, 903.0, 65.0), None);
}

#[test]
fn it_tracks_the_nearest_ground_not_the_ground_below() {
    // A plateau 150 m high rises 60 m away on every side.
    let pit = Hills(|distance_m: f64| if distance_m < 60.0 { 0.0 } else { 150.0 });
    let read = read(&pit, 303.0, 0.0).unwrap();
    assert!((150.0..=190.0).contains(&read), "{read:.1} m");
}

struct Sea;

impl RadarSurface for Sea {
    fn patch(&self, _position: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        Ok(Some(SurfacePatch {
            height_m: 0.0,
            kind: SurfaceKind::Water,
        }))
    }
}

#[test]
fn a_wind_blown_sea_echoes_louder_than_land() {
    assert!(margin_db(&Sea, 1_000.0, 0.0) > margin_db(&PLAIN, 1_000.0, 0.0) + 10.0);
    let read = read(&Sea, 1_003.0, 0.0).unwrap();
    assert!((read - 1_000.0).abs() < 2.0, "{read:.1} m");
}

#[test]
fn a_lost_echo_is_held_for_a_second_then_dropped() {
    let mut altimeter = altimeter();
    let reading = |altimeter: &mut RadioAltimeter, surface: &dyn RadarSurface, n| {
        altimeter
            .advance(&banked(303.0, 0.0, n), over(surface))
            .unwrap();
        altimeter.height_m()
    };
    let held = reading(&mut altimeter, &PLAIN, 1).unwrap();
    assert_eq!(reading(&mut altimeter, &Unmapped, 2), Some(held));
    assert_eq!(reading(&mut altimeter, &Unmapped, 31), Some(held));
    assert_eq!(reading(&mut altimeter, &Unmapped, 32), None);
    assert!(reading(&mut altimeter, &PLAIN, 33).is_some());
}

#[test]
fn readings_repeat_and_differ_from_one_to_the_next() {
    let run = |readings: &[u64]| {
        let mut altimeter = altimeter();
        let mut heights = Vec::new();
        for &n in readings {
            altimeter
                .advance(&banked(1_403.0, 0.0, n), over(&PLAIN))
                .unwrap();
            heights.push(altimeter.height_m().unwrap());
        }
        heights
    };
    let all = run(&[1, 2, 3]);
    assert_eq!(all, run(&[1, 2, 3]));
    assert_eq!(all.last(), run(&[3]).last());
    assert!(all.windows(2).all(|pair| pair[0] != pair[1]));
}

#[test]
fn figures_the_model_cannot_use_are_refused() {
    let good = AltimeterSpec::pulsed_a4(ZERO_M);
    assert!(good.validate().is_ok());
    for bad in [
        AltimeterSpec {
            beamwidth_deg: 4.0,
            ..good
        },
        AltimeterSpec {
            peak_power_w: 0.0,
            ..good
        },
        AltimeterSpec {
            zero_range_m: -1.0,
            ..good
        },
        AltimeterSpec {
            sensitivity_dbm: f64::NAN,
            ..good
        },
    ] {
        assert!(RadioAltimeter::new(bad, 1).is_err());
    }
    let adrift = RadarPlatform {
        roll_rad: f64::NAN,
        ..banked(300.0, 0.0, 1)
    };
    assert!(altimeter().advance(&adrift, over(&PLAIN)).is_err());
}

#[test]
fn in_band_interference_drops_the_height_track_after_memory() {
    let emit = |center_hz: f64| {
        [sim_rf::Emitter {
            antenna: Antenna::Mast {
                foot: home(0.0),
                height_m: 3.0,
            },
            band: sim_rf::Band {
                center_hz,
                width_hz: 10.0e6,
            },
            radiated_dbm: 60.0,
        }]
    };
    let in_band = emit(4.300e9);
    let out_of_band = emit(1.575_42e9);
    let mut alt = altimeter();
    alt.advance(&banked(303.0, 0.0, 1), over(&PLAIN)).unwrap();
    let held = alt.height_m().unwrap();
    let with_in = RfScene {
        emitters: &in_band,
        ..over(&PLAIN)
    };
    alt.advance(&banked(303.0, 0.0, 2), with_in).unwrap();
    assert_eq!(alt.height_m(), Some(held));
    alt.advance(&banked(303.0, 0.0, 32), with_in).unwrap();
    assert_eq!(alt.height_m(), None);
    let with_out = RfScene {
        emitters: &out_of_band,
        ..over(&PLAIN)
    };
    alt.advance(&banked(303.0, 0.0, 33), with_out).unwrap();
    assert!(alt.height_m().is_some());
}
