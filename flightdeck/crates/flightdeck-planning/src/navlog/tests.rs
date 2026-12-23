use super::*;
use crate::aloft::AloftForecast;

const GFS: &[u8] = include_bytes!("../../fixtures/gfs_0p25_2026122300_f012_nyc.grib2");

fn fix(ident: &str, latitude_deg: f64, longitude_deg: f64) -> RouteFix {
    RouteFix {
        ident: ident.to_owned(),
        latitude_deg,
        longitude_deg,
    }
}

/// Newark to Allentown and back to Solberg, long enough for a real cruise.
fn input() -> NavLogInput {
    NavLogInput {
        fixes: vec![
            fix("KEWR", 40.6925, -74.1687),
            fix("SBJ", 40.5830, -74.7417),
            fix("KABE", 40.6521, -75.4408),
        ],
        departure_elevation_ft: 17.0,
        destination_elevation_ft: 393.0,
        cruise_altitude_ft: 4_500.0,
        departure_unix: AloftForecast::from_grib2(GFS).unwrap().valid_unix(),
        performance: PlanningPerformance::from_cruise(120.0, 9.0),
        fuel_on_board_gal: Some(40.0),
        alternate: None,
        reserve_rule: ReserveRule::VfrDay,
    }
}

fn compute(input: &NavLogInput, winds: &AloftSeries) -> Result<NavLog, NavLogError> {
    plan_flight(input, winds).map(|flight| flight.log)
}

fn winds() -> AloftSeries {
    let mut series = AloftSeries::default();
    series.insert(AloftForecast::from_grib2(GFS).unwrap());
    series
}

#[test]
fn the_wind_triangle_agrees_with_hand_worked_cases() {
    // 100 kt north, 20 kt from the west: correct 11.5° left, groundspeed 98.
    let cross = solve_wind_triangle(0.0, 100.0, 20.0, 0.0).unwrap();
    assert!((cross.correction_deg + 11.537).abs() < 0.01);
    assert!((cross.groundspeed_kt - 97.98).abs() < 0.01);
    assert!(cross.headwind_kt.abs() < 1e-9);
    // 30 kt on the nose, then on the tail.
    let head = solve_wind_triangle(90.0, 100.0, -30.0, 0.0).unwrap();
    assert!((head.groundspeed_kt - 70.0).abs() < 1e-9);
    assert!((head.headwind_kt - 30.0).abs() < 1e-9);
    let tail = solve_wind_triangle(270.0, 100.0, -30.0, 0.0).unwrap();
    assert!((tail.groundspeed_kt - 130.0).abs() < 1e-9);
    // More crosswind, or more headwind, than airspeed.
    assert_eq!(solve_wind_triangle(0.0, 40.0, 50.0, 0.0), None);
    assert_eq!(solve_wind_triangle(90.0, 40.0, -50.0, 0.0), None);
}

#[test]
fn still_air_is_reported_as_missing_wind() {
    let log = compute(&input(), &AloftSeries::default()).unwrap();
    assert_eq!(log.wind_coverage, WindCoverage::None);
    assert_eq!(log.winds, None);
    assert_eq!(log.mean_headwind_kt, None);
    assert!(log.legs.iter().all(|leg| leg.wind.is_none()));
    for leg in &log.legs {
        assert!((leg.course_magnetic_deg - leg.heading_magnetic_deg).abs() < 1e-9);
    }
}

#[test]
fn a_southwest_wind_slows_the_westbound_flight_and_turns_it_left() {
    let still = compute(&input(), &AloftSeries::default()).unwrap();
    let log = compute(&input(), &winds()).unwrap();
    assert_eq!(log.wind_coverage, WindCoverage::Full);
    assert!(log.ete_s > still.ete_s);
    assert!(log.mean_headwind_kt.unwrap() > 0.0);
    for leg in &log.legs {
        assert!(
            leg.heading_magnetic_deg < leg.course_magnetic_deg,
            "{leg:?}"
        );
        assert!(leg.groundspeed_kt < leg.true_airspeed_kt, "{leg:?}");
    }
}

#[test]
fn legs_add_up_to_the_totals() {
    let log = compute(&input(), &winds()).unwrap();
    let sum = |read: fn(&NavLogLeg) -> f64| log.legs.iter().map(read).sum::<f64>();
    assert!((sum(|leg| leg.distance_nm) - log.distance_nm).abs() < 1e-6);
    assert!((sum(|leg| leg.ete_s) - log.ete_s).abs() < 1e-6);
    assert!((sum(|leg| leg.fuel_gal) - log.fuel.trip_gal).abs() < 1e-6);
    let last = log.legs.last().unwrap();
    assert_eq!(last.eta_unix, log.arrival_unix);
    assert!((last.fuel_remaining_gal.unwrap() - log.fuel.landing_gal.unwrap()).abs() < 1e-6);
}

#[test]
fn the_climb_starts_on_the_runway_and_the_descent_ends_at_the_pattern() {
    let input = input();
    let points = plan_flight(&input, &winds()).unwrap().track;
    assert_eq!(points[0].altitude_ft, 17.0);
    let end = points.last().unwrap();
    assert!((end.altitude_ft - 1_393.0).abs() < 1.0, "{end:?}");
    let log = compute(&input, &winds()).unwrap();
    assert_eq!(log.top_altitude_ft, 4_500.0);
    // 4,483 ft at 500 ft/min is nine minutes.
    let climb_s = log.top_of_climb.at_unix - input.departure_unix;
    assert!((climb_s - 538).abs() < 45, "{climb_s}");
    // 3,107 ft at 500 ft/min is six and a quarter minutes.
    let descent_s = log.arrival_unix - log.top_of_descent.at_unix;
    assert!((descent_s - 373).abs() < 45, "{descent_s}");
}

#[test]
fn a_short_hop_never_reaches_cruise() {
    let input = NavLogInput {
        fixes: vec![
            fix("KEWR", 40.6925, -74.1687),
            fix("N51", 40.5829, -74.7366),
        ],
        destination_elevation_ft: 195.0,
        cruise_altitude_ft: 9_500.0,
        ..input()
    };
    let log = compute(&input, &winds()).unwrap();
    assert!(log.top_altitude_ft < 9_500.0, "{}", log.top_altitude_ft);
    assert!(log.top_altitude_ft > 3_000.0, "{}", log.top_altitude_ft);
    let options = compare_altitudes(&input, &[3_500.0, 9_500.0], &winds());
    assert_eq!(
        options.iter().map(|o| o.reached).collect::<Vec<_>>(),
        [true, false]
    );
    // The higher one never levels off, and its air is still known.
    assert!(options.iter().all(|o| o.temperature_c.is_some()));
}

#[test]
fn fuel_required_is_taxi_trip_alternate_and_the_legal_reserve() {
    let vfr = compute(&input(), &winds()).unwrap().fuel;
    assert!((vfr.reserve_gal - 4.5).abs() < 1e-9);
    assert_eq!(vfr.reserve_citation, "14 CFR 91.151(a)(1)");
    assert!((vfr.required_gal - (vfr.taxi_gal + vfr.trip_gal + 4.5)).abs() < 1e-9);
    assert!((vfr.margin_gal.unwrap() - (40.0 - vfr.required_gal)).abs() < 1e-9);

    let ifr = compute(
        &NavLogInput {
            reserve_rule: ReserveRule::Ifr,
            alternate: Some(fix("KMMU", 40.7994, -74.4149)),
            fuel_on_board_gal: Some(10.0),
            ..input()
        },
        &winds(),
    )
    .unwrap()
    .fuel;
    assert!((ifr.reserve_gal - 6.75).abs() < 1e-9);
    // 47.6 NM eastbound with a tailwind at 9 gal/h.
    let alternate = ifr.alternate_gal.unwrap();
    assert!((2.5..3.7).contains(&alternate), "{alternate}");
    assert!(ifr.margin_gal.unwrap() < 0.0);
}

#[test]
fn unknown_fuel_on_board_is_not_reported_as_empty_tanks() {
    let log = compute(
        &NavLogInput {
            fuel_on_board_gal: None,
            ..input()
        },
        &winds(),
    )
    .unwrap();
    assert_eq!(log.fuel.margin_gal, None);
    assert_eq!(log.fuel.landing_endurance_min, None);
    assert!(log.legs.iter().all(|leg| leg.fuel_remaining_gal.is_none()));
}

#[test]
fn a_route_leaving_the_forecast_is_partly_covered() {
    let mut input = input();
    // The fixture ends at 76° W.
    input.fixes.push(fix("KCLE", 41.4117, -81.8498));
    let log = compute(&input, &winds()).unwrap();
    assert_eq!(log.wind_coverage, WindCoverage::Partial);
    assert_eq!(log.mean_headwind_kt, None);
    assert!(log.winds.is_some());
}

#[test]
fn unusable_input_is_refused_by_name() {
    let one = NavLogInput {
        fixes: vec![fix("KEWR", 40.6925, -74.1687)],
        ..input()
    };
    assert_eq!(compute(&one, &winds()), Err(NavLogError::RouteTooShort));
    let mut slow = input();
    slow.performance.cruise_tas_kt = 0.0;
    assert_eq!(
        compute(&slow, &winds()),
        Err(NavLogError::Performance("cruise true airspeed"))
    );
    let mut balloon = input();
    balloon.performance = PlanningPerformance::from_cruise(12.0, 1.0);
    assert!(matches!(
        compute(&balloon, &winds()),
        Err(NavLogError::NoHeadway { .. })
    ));
}

#[test]
fn the_json_uses_the_names_the_app_decodes() {
    let json = serde_json::to_value(compute(&input(), &winds()).unwrap()).unwrap();
    assert_eq!(json["windCoverage"], "full");
    assert!(json["legs"][0]["headingMagneticDeg"].is_number());
    assert!(json["topOfDescent"]["distanceNm"].is_number());
    assert_eq!(json["climbDescentAssumed"], true);
}
