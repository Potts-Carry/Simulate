use sim_atmosphere::{AtmosphereField, StandardAtmosphere};
use sim_geo::UtcTime;

use super::*;
use crate::fixtures::home;
use crate::to_db;

const RATE: f64 = 42.0;
const LOSS: RainLoss = RainLoss {
    k: 3.0e-4,
    alpha: 1.6,
};

fn air(kind: PrecipitationKind, temperature_k: f64, rate: f64) -> AtmosphereSample {
    let mut air = StandardAtmosphere
        .sample(&home(0.0), UtcTime::from_unix_seconds(0.0))
        .unwrap();
    air.temperature_k = temperature_k;
    air.weather.precip_kind = kind;
    air.weather.precip_rate_mm_h = rate;
    air
}

fn scatter(kind: PrecipitationKind, temperature_k: f64, rate: f64) -> Scatter {
    let air = air(kind, temperature_k, rate);
    Scatter::of_air(&air, &RainReflectivity::HURRICANE, &LOSS)
}

#[test]
fn attenuation_reads_the_itu_table_and_lies_between_its_rows() {
    let row = RainLoss::at(5.5e9).db_km(RATE);
    assert!((row - 0.186_322).abs() < 1.0e-6, "{row}");
    let between = RainLoss::at(5.37e9).db_km(RATE);
    assert!((between - 0.167_826).abs() < 1.0e-6, "{between}");
    assert!(RainLoss::at(5.0e9).db_km(RATE) < between && between < row);
    assert_eq!(RainLoss::at(5.37e9).db_km(0.0), 0.0);
    assert_eq!(RainLoss::at(1.0e9), RainLoss::at(4.0e9));
    assert_eq!(RainLoss::at(35.0e9), RainLoss::at(10.0e9));
}

#[test]
fn hurricane_rain_echoes_by_the_published_power_law() {
    let rain = RainReflectivity::HURRICANE;
    assert_eq!(rain.of_rate(1.0), 300.0);
    assert!((to_db(rain.of_rate(RATE)) - 46.685_08).abs() < 1.0e-4);
    assert_eq!(rain.of_rate(0.0), 0.0);
}

#[test]
fn rain_turned_to_ice_echoes_less_and_no_longer_attenuates() {
    let warm = scatter(PrecipitationKind::Rain, 290.0, RATE);
    let frozen = scatter(PrecipitationKind::Rain, 260.0, RATE);
    let half = scatter(PrecipitationKind::Rain, FREEZING_K - 2.5, RATE);
    assert!(warm.loss_db_km > 0.0);
    assert!((frozen.reflectivity / warm.reflectivity - 0.224).abs() < 1.0e-12);
    assert_eq!(frozen.loss_db_km, 0.0);
    assert!((half.reflectivity / warm.reflectivity - 0.612).abs() < 1.0e-12);
    assert!((half.loss_db_km / warm.loss_db_km - 0.5).abs() < 1.0e-12);
    assert_eq!(scatter(PrecipitationKind::Snow, 290.0, RATE), frozen);
}

#[test]
fn air_without_water_in_it_gives_no_echo() {
    for (kind, rate) in [
        (PrecipitationKind::None, RATE),
        (PrecipitationKind::Dust, RATE),
        (PrecipitationKind::Rain, 0.0),
        (PrecipitationKind::Rain, -1.0),
        (PrecipitationKind::Rain, f64::NAN),
    ] {
        assert_eq!(scatter(kind, 290.0, rate), Scatter::default(), "{kind:?}");
    }
}

#[test]
fn between_two_heights_echo_runs_straight_in_decibels() {
    let at = |reflectivity: f64, loss_db_km: f64| Scatter {
        reflectivity,
        loss_db_km,
    };
    let half = at(1_000.0, 0.4).toward(at(10.0, 0.2), 0.5);
    assert!((half.reflectivity - 100.0).abs() < 1.0e-9);
    assert!((half.loss_db_km - 0.3).abs() < 1.0e-12);
    // Clear air has no decibels to run toward.
    assert_eq!(at(1_000.0, 0.4).toward(at(0.0, 0.0), 0.5), at(500.0, 0.2));
}

#[test]
fn rain_falls_by_the_published_law_and_faster_in_thin_air() {
    // 40 dBZ at sea level, worked out by hand.
    assert!((rain_fall_m_s(1.0e4, 1.225) - 6.965).abs() < 1.0e-3);
    let aloft = rain_fall_m_s(1.0e4, 1.225 / 2.0) / rain_fall_m_s(1.0e4, 1.225);
    assert!((aloft - 2.0_f64.powf(0.4)).abs() < 1.0e-12);
    let falling = |kind, kelvin| fall_speed_m_s(&air(kind, kelvin, RATE), 1.0e4);
    assert!(falling(PrecipitationKind::Rain, 290.0) > 6.0);
    assert_eq!(falling(PrecipitationKind::Rain, 250.0), ICE_FALL_M_S);
    assert_eq!(falling(PrecipitationKind::Snow, 290.0), ICE_FALL_M_S);
}
