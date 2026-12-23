use core::f64::consts::FRAC_PI_2;

use sim_spacetime::TICKS_PER_SECOND;

use super::*;

fn seconds(at: u64) -> SimInstant {
    SimInstant::from_ticks_u128(u128::from(at) * u128::from(TICKS_PER_SECOND))
}

/// A box over the sea near 26 N, `east` boxes along.
fn place(east: i32) -> Box3 {
    Box3 {
        layer: 3,
        north: 1_445,
        east: -3_790 + east,
    }
}

/// Ten gates looking down `bearing_deg` at a level wind of `(north, east)`.
fn look(place: Box3, bearing_deg: f64, (north, east): (f64, f64)) -> Look {
    let (sin, cos) = bearing_deg.to_radians().sin_cos();
    Look {
        place,
        direction: Vec3::new(cos as f32, sin as f32, 0.0) * 10.0,
        speed: ((cos * north + sin * east) * 10.0) as f32,
        gates: 10,
    }
}

const GALE: (f64, f64) = (-31.0, 22.0);

fn winds(log: &WindLog) -> Vec<Vec<WindEstimate>> {
    log.sheets().map(|sheet| sheet.winds.clone()).collect()
}

fn reads_gale(wind: &WindEstimate) -> bool {
    (wind.north_m_s - GALE.0).abs() < 1.0e-4 && (wind.east_m_s - GALE.1).abs() < 1.0e-4
}

#[test]
fn two_looks_at_one_place_give_the_wind_there() {
    let mut log = WindLog::default();
    let seen = |bearing| (0..5).map(|n| look(place(n), bearing, GALE)).collect();
    log.add_sweep(TailBeam::Fore, seconds(6), seen(70.0));
    assert_eq!(winds(&log), Vec::<Vec<_>>::new());
    log.add_sweep(TailBeam::Aft, seconds(12), seen(110.0));
    let winds = winds(&log);
    assert_eq!(winds.len(), 1);
    assert_eq!(winds[0].len(), 5);
    assert!(winds[0].iter().all(reads_gale));
    let middle = winds[0][0].position;
    assert_eq!(Box3::around(&middle), place(0));
    assert_eq!(middle.height_m, 3_500.0);
}

#[test]
fn looks_that_nearly_line_up_tell_nothing() {
    let mut log = WindLog::default();
    log.add_sweep(TailBeam::Fore, seconds(6), vec![look(place(0), 80.0, GALE)]);
    log.add_sweep(
        TailBeam::Aft,
        seconds(12),
        vec![look(place(0), 100.0, GALE)],
    );
    assert_eq!(log.sheets().count(), 0);
}

#[test]
fn one_beam_alone_and_looks_long_apart_are_not_paired() {
    let mut log = WindLog::default();
    let seen = |bearing| vec![look(place(0), bearing, GALE)];
    log.add_sweep(TailBeam::Fore, seconds(6), seen(60.0));
    log.add_sweep(TailBeam::Fore, seconds(18), seen(120.0));
    assert_eq!(log.sheets().count(), 0);
    log.add_sweep(TailBeam::Aft, seconds(619), seen(120.0));
    assert_eq!(log.sheets().count(), 0);
}

#[test]
fn the_newest_look_of_the_other_beam_is_used() {
    let mut log = WindLog::default();
    log.add_sweep(
        TailBeam::Fore,
        seconds(6),
        vec![look(place(0), 60.0, (9.0, 9.0))],
    );
    log.add_sweep(
        TailBeam::Fore,
        seconds(18),
        vec![look(place(0), 60.0, GALE)],
    );
    log.add_sweep(
        TailBeam::Aft,
        seconds(24),
        vec![look(place(0), 120.0, GALE)],
    );
    assert!(winds(&log).concat().iter().all(reads_gale));
    assert_eq!(winds(&log).concat().len(), 1);
}

#[test]
fn a_few_stray_gates_make_no_look() {
    let mut log = WindLog::default();
    let stray = Look {
        gates: 2,
        ..look(place(0), 60.0, GALE)
    };
    log.add_sweep(TailBeam::Fore, seconds(6), vec![stray]);
    log.add_sweep(
        TailBeam::Aft,
        seconds(12),
        vec![look(place(0), 120.0, GALE)],
    );
    assert_eq!(log.sheets().count(), 0);
}

#[test]
fn old_winds_are_dropped() {
    let mut log = WindLog::default();
    log.add_sweep(TailBeam::Fore, seconds(6), vec![look(place(0), 60.0, GALE)]);
    log.add_sweep(
        TailBeam::Aft,
        seconds(12),
        vec![look(place(0), 120.0, GALE)],
    );
    log.add_sweep(TailBeam::Fore, seconds(1_812), Vec::new());
    assert_eq!(log.sheets().count(), 1);
    log.add_sweep(TailBeam::Aft, seconds(1_813), Vec::new());
    assert_eq!(log.sheets().count(), 0);
}

#[test]
fn boxes_are_as_wide_as_they_are_long_away_from_the_equator() {
    let here = Geodetic::from_degrees(26.0, -76.0, 2_500.0);
    let middle = Box3::around(&here).middle();
    let east = Box3 {
        east: Box3::around(&here).east + 1,
        ..Box3::around(&here)
    };
    let wide_m = (east.middle().lon_rad - middle.lon_rad) * EARTH_M * middle.lat_rad.cos();
    assert!((wide_m - SQUARE_M).abs() < 1.0e-6);
    assert!((middle.lat_rad - here.lat_rad).abs() * EARTH_M <= SQUARE_M / 2.0);
    assert!(middle.lat_rad.abs() < FRAC_PI_2);
}
