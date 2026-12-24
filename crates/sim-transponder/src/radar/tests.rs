use super::*;
use crate::stage::{after, beside, radar};

const DOVER: [u8; 4] = *b"DOV\0";

fn look_at(radar: &Radar, away: [f64; 2], height_m: f64, at: SimInstant) -> Option<Look> {
    let there = beside(&radar.foot, away, height_m);
    radar.look(geodetic_to_ecef(&there), height_m, at)
}

#[test]
fn the_list_is_the_whole_country_sorted_by_airport() {
    assert_eq!(radars().len(), 292);
    assert!(radars().is_sorted_by_key(|radar| radar.ident));
    let dover = radar(DOVER);
    assert_eq!(dover.name(), "DOV");
    assert!((dover.foot.lat_deg() - 39.13).abs() < 0.01);
    assert!((dover.foot.lon_deg() + 75.466).abs() < 0.01);
}

#[test]
fn the_beam_comes_by_once_a_turn_and_clockwise() {
    let dover = radar(DOVER);
    let turn = |away, ms| look_at(dover, away, 1_000.0, after(ms)).unwrap().turn;
    let north = [30_000.0, 0.0];
    let due = |away| {
        let first = turn(away, 0);
        (0..4_800).find(|ms| turn(away, *ms) > first).unwrap()
    };
    assert_eq!(turn(north, 48_000) - turn(north, 0), 10);
    let quarter = (due([0.0, 30_000.0]) as i64 - due(north) as i64).rem_euclid(4_800);
    assert!(
        (quarter - 1_200).abs() < 15,
        "{quarter} ms from north to east"
    );
}

#[test]
fn the_beam_leaves_out_what_is_below_and_overhead() {
    let gain = |away, up_m| {
        look_at(radar(DOVER), [away, 0.0], up_m, after(0))
            .unwrap()
            .gain_db
    };
    assert_eq!(gain(10_000.0, 3_000.0), 0.0);
    // Half a degree up: table 5-1 of ATC-42 takes 5 dB off.
    assert!((gain_db(0.5) + 5.0).abs() < 1e-12);
    assert!(gain(200.0, 3_000.0) < -80.0);
}

#[test]
fn an_aircraft_far_below_the_horizon_is_not_looked_for() {
    let away = |km: f64| [0.0, km * 1_000.0];
    assert!(look_at(radar(DOVER), away(150.0), 1_000.0, after(0)).is_some());
    assert!(look_at(radar(DOVER), away(250.0), 1_000.0, after(0)).is_none());
}
