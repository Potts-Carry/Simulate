use super::*;
use crate::error::AloftError;

const GFS: &[u8] = include_bytes!("../../fixtures/gfs_0p25_2026122300_f012_nyc.grib2");
const NEWARK: (f64, f64) = (40.6925, -74.1687);

fn series() -> AloftSeries {
    let mut series = AloftSeries::default();
    series.insert(AloftForecast::from_grib2(GFS).unwrap());
    series
}

fn valid_unix() -> i64 {
    AloftForecast::from_grib2(GFS).unwrap().valid_unix()
}

/// Reference values from an independent decoder of NOAA model data (Open-Meteo) for the same
/// place and hour at 850 hPa: 221° at 33.9 kt, 5.3 °C, height 1,559 m.
#[test]
fn newark_at_850_hpa_agrees_with_an_independent_decoder() {
    let air = series()
        .sample(
            NEWARK.0,
            NEWARK.1,
            SampleAltitude::Msl(1_559.0 * 3.280_84),
            valid_unix(),
        )
        .unwrap();
    assert!((air.from_true_deg() - 221.0).abs() < 8.0, "{air:?}");
    assert!((air.speed_kt() - 33.9).abs() < 3.0, "{air:?}");
    assert!((air.temperature_c - 5.3).abs() < 1.5, "{air:?}");
}

#[test]
fn outside_the_forecast_there_is_no_wind_rather_than_calm() {
    let series = series();
    let at = valid_unix();
    let cruise = SampleAltitude::Msl(6_000.0);
    assert!(series.sample(NEWARK.0, NEWARK.1, cruise, at).is_some());
    // Los Angeles, above the top level, and the next day.
    assert_eq!(series.sample(33.94, -118.4, cruise, at), None);
    assert_eq!(
        series.sample(NEWARK.0, NEWARK.1, SampleAltitude::Msl(60_000.0), at),
        None
    );
    assert_eq!(series.sample(NEWARK.0, NEWARK.1, cruise, at + 86_400), None);
    assert_eq!(
        AloftSeries::default().sample(NEWARK.0, NEWARK.1, cruise, at),
        None
    );
}

#[test]
fn msl_and_pressure_altitude_agree_near_the_standard_atmosphere() {
    let series = series();
    let msl = series
        .sample(
            NEWARK.0,
            NEWARK.1,
            SampleAltitude::Msl(18_000.0),
            valid_unix(),
        )
        .unwrap();
    let flight_level = series
        .sample(
            NEWARK.0,
            NEWARK.1,
            SampleAltitude::as_flown(18_000.0),
            valid_unix(),
        )
        .unwrap();
    assert!((msl.speed_kt() - flight_level.speed_kt()).abs() < 6.0);
    assert!((msl.temperature_c - flight_level.temperature_c).abs() < 3.0);
}

#[test]
fn the_freezing_level_sits_where_the_temperature_crosses_zero() {
    let series = series();
    let at = valid_unix();
    let feet = series.freezing_level_ft(NEWARK.0, NEWARK.1, at).unwrap();
    let air = series
        .sample(NEWARK.0, NEWARK.1, SampleAltitude::Msl(feet), at)
        .unwrap();
    assert!(air.temperature_c.abs() < 2.5, "{feet} ft {air:?}");
}

#[test]
fn winds_between_two_hours_are_interpolated_by_component() {
    let a = AloftPoint {
        east_kt: 10.0,
        north_kt: 0.0,
        temperature_c: 4.0,
        relative_humidity_pct: Some(40.0),
    };
    let b = AloftPoint {
        east_kt: -10.0,
        north_kt: 20.0,
        temperature_c: 8.0,
        relative_humidity_pct: None,
    };
    let mid = AloftPoint::blend(a, b, 0.5);
    assert_eq!((mid.east_kt, mid.north_kt), (0.0, 10.0));
    // Moving north, so blowing from the south.
    assert_eq!(mid.from_true_deg(), 180.0);
    assert_eq!(mid.relative_humidity_pct, None);
}

#[test]
fn wind_from_due_north_reads_360() {
    let north = AloftPoint {
        east_kt: 0.0,
        north_kt: -12.0,
        temperature_c: 0.0,
        relative_humidity_pct: None,
    };
    assert_eq!(north.from_true_deg(), 360.0);
}

#[test]
fn bytes_without_wind_are_refused() {
    assert_eq!(
        AloftForecast::from_grib2(&[]),
        Err(AloftError::NoWindLevels)
    );
}
