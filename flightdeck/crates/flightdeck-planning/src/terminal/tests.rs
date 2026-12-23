use super::*;

const METAR: &[u8] = include_bytes!("../../fixtures/metar.json");
const TAF: &[u8] = include_bytes!("../../fixtures/taf.json");
/// 2026-12-23 00:00Z.
const DAY: i64 = 1_797_984_000;

fn newark() -> StationForecast {
    parse_forecasts(TAF).unwrap().remove(0)
}

fn on_the_24th(hour: i64, minute: i64) -> i64 {
    DAY + 86_400 + hour * 3_600 + minute * 60
}

#[test]
fn observations_read_wind_ceiling_and_altimeter() {
    let stations = parse_observations(METAR).unwrap();
    let newark = stations.iter().find(|s| s.station == "KEWR").unwrap();
    assert_eq!(newark.conditions.wind_from_deg, Some(10.0));
    assert_eq!(newark.conditions.wind_kt, Some(6.0));
    assert_eq!(newark.conditions.visibility_sm, Some(10.0));
    assert!(newark.conditions.visibility_or_more);
    // BKN040 BKN060: the lower layer is the ceiling.
    assert_eq!(newark.conditions.ceiling_ft, Some(4_000));
    assert_eq!(newark.conditions.category(), Some(FlightCategory::Vfr));
    assert!((newark.altimeter_in_hg.unwrap() - 30.33).abs() < 0.01);
}

#[test]
fn calm_wind_has_no_direction() {
    let stations = parse_observations(METAR).unwrap();
    let caldwell = stations.iter().find(|s| s.station == "KCDW").unwrap();
    assert_eq!(caldwell.conditions.wind_kt, Some(0.0));
    assert_eq!(caldwell.conditions.wind_from_deg, None);
}

#[test]
fn the_forecast_is_read_at_the_arrival_time() {
    let taf = newark();
    assert_eq!(taf.issued_unix, Some(DAY + 8 * 3_600 + 55 * 60));
    let morning = taf.at(DAY + 14 * 3_600).unwrap();
    assert_eq!(morning.prevailing.ceiling_ft, Some(3_000));
    assert_eq!(morning.category, Some(FlightCategory::Mvfr));
    let night = taf.at(on_the_24th(6, 0)).unwrap();
    // 3SM RA BKN009.
    assert_eq!(night.category, Some(FlightCategory::Ifr));
    assert_eq!(night.prevailing.weather.as_deref(), Some("rain"));
}

#[test]
fn a_probable_group_is_shown_next_to_the_prevailing_conditions() {
    // PROB30 2403/2405 5SM -RA BKN010 over BKN015.
    let expected = newark().at(on_the_24th(4, 0)).unwrap();
    assert_eq!(expected.prevailing.ceiling_ft, Some(1_500));
    let [variation] = expected.variations.as_slice() else {
        panic!("{:?}", expected.variations);
    };
    assert_eq!(variation.probability_pct, Some(30));
    assert_eq!(variation.conditions.ceiling_ft, Some(1_000));
    // The group names no wind, so the prevailing wind stays.
    assert_eq!(variation.conditions.gust_kt, Some(26.0));
    let after = newark().at(on_the_24th(5, 0)).unwrap();
    assert!(after.variations.is_empty());
}

#[test]
fn outside_its_validity_a_forecast_says_nothing() {
    let taf = newark();
    assert_eq!(taf.at(taf.valid_to_unix), None);
    assert_eq!(taf.at(taf.valid_from_unix - 1), None);
}

#[test]
fn a_gradual_change_is_a_variation_until_it_completes() {
    let period = |kind, from_unix, complete_unix, ceiling_ft| ForecastPeriod {
        kind,
        from_unix,
        to_unix: 10_000,
        complete_unix,
        probability_pct: None,
        conditions: Conditions {
            visibility_sm: (kind == PeriodKind::Prevailing).then_some(6.0),
            ceiling_ft: Some(ceiling_ft),
            sky_reported: true,
            ..Conditions::default()
        },
    };
    let taf = StationForecast {
        valid_from_unix: 0,
        valid_to_unix: 10_000,
        periods: vec![
            period(PeriodKind::Prevailing, 0, None, 5_000),
            period(PeriodKind::Becoming, 2_000, Some(4_000), 800),
        ],
        ..newark()
    };
    let during = taf.at(3_000).unwrap();
    assert_eq!(during.category, Some(FlightCategory::Vfr));
    assert_eq!(during.worst_category, Some(FlightCategory::Ifr));
    let after = taf.at(4_000).unwrap();
    assert_eq!(after.category, Some(FlightCategory::Ifr));
    assert_eq!(after.prevailing.visibility_sm, Some(6.0));
}

#[test]
fn missing_sky_condition_or_visibility_has_no_category() {
    let mut conditions = Conditions {
        visibility_sm: Some(10.0),
        ..Conditions::default()
    };
    assert_eq!(conditions.category(), None);
    conditions.sky_reported = true;
    assert_eq!(conditions.category(), Some(FlightCategory::Vfr));
    conditions.visibility_sm = None;
    assert_eq!(conditions.category(), None);
}

#[test]
fn an_error_page_is_not_an_empty_list() {
    assert!(parse_observations(b"<html>").is_err());
    assert_eq!(parse_observations(b"[]").unwrap(), vec![]);
    // The API sends no body at all when nothing matches.
    assert_eq!(parse_observations(b"").unwrap(), vec![]);
}
