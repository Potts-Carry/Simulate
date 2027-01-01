//! Pressure checks use simultaneous changes in feet.
use flightdeck_core::fusion::cabin_pressure::{Behaviour::*, Changes, Finding::*, check, learn};

#[test]
fn climb_boundaries_and_reset() {
    assert_eq!(learn(1499., 1499.), Unknown);
    assert_eq!(learn(1500., 1275.), Outside);
    assert_eq!(learn(1500., 901.), Unknown);
    assert_eq!(learn(1500., 900.), Pressurized);
    assert_eq!(learn(0., 0.), Unknown);
}

#[test]
fn each_pressure_scenario_is_isolated() {
    let run = |mode, panel, gps, cabin, seconds, drift| {
        check(
            mode,
            Changes {
                panel,
                gps,
                cabin,
                seconds,
                drift,
            },
        )
    };
    assert_eq!(run(Outside, 1600., 1600., 1600., 120., None), Clear);
    assert_eq!(run(Pressurized, 1600., 1600., 500., 120., None), Clear);
    assert_eq!(run(Outside, 49., 300., 300., 30., None), StaticBlocked);
    assert_eq!(run(Outside, 49., -300., 300., 30., None), Clear);
    assert_eq!(run(Pressurized, 0., 500., 0., 30., None), StaticBlocked);
    assert_eq!(run(Pressurized, -100., 100., 900., 180., None), CabinLeak);
    assert_eq!(run(Pressurized, 0., 0., 899., 180., None), Clear);
    assert_eq!(run(Outside, 0., 0., -250., 3., None), Vent);
    assert_eq!(run(Outside, 10., 0., 10., 180., Some(151.)), OldSetting);
    assert_eq!(run(Outside, 10., 0., 10., 180., Some(-150.)), Clear);
}
#[test]
fn descending_together_is_not_a_vent() {
    assert_eq!(
        check(
            Outside,
            Changes {
                panel: -100.,
                gps: -100.,
                cabin: -101.,
                seconds: 5.,
                drift: None
            }
        ),
        Clear
    );
}

#[test]
fn a_stationary_device_cannot_be_a_vent() {
    assert_eq!(
        check(
            Outside,
            Changes {
                panel: 100.,
                gps: 100.,
                cabin: 0.,
                seconds: 5.,
                drift: None
            }
        ),
        Clear
    );
}
