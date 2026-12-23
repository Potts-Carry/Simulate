//! Validation of clearance elements and of the request window.

use serde_json::json;

use super::test_clearances::as_filed;
use super::{
    ClearanceValueError, DepartureClearance, FrequencyKhz, RequestWindowPolicy, SquawkCode,
    WindowPosition,
};

#[test]
fn squawk_accepts_only_four_octal_digits() {
    for good in ["0000", "4271", "7777"] {
        assert_eq!(SquawkCode::new(good).unwrap().as_str(), good);
    }
    for bad in ["", "427", "42711", "4281", "4279", "42 1", "-271", "٤٢٧١"] {
        assert_eq!(
            SquawkCode::new(bad),
            Err(ClearanceValueError::Squawk(bad.to_owned()))
        );
    }
}

#[test]
fn frequencies_are_whole_kilohertz_inside_the_air_bands() {
    for good in [118_000, 121_875, 136_992, 225_000, 399_975] {
        assert_eq!(FrequencyKhz::new(good).unwrap().khz(), good);
    }
    for bad in [0, 117_999, 136_993, 224_999, 399_976] {
        assert_eq!(
            FrequencyKhz::new(bad),
            Err(ClearanceValueError::Frequency(bad))
        );
    }
    assert_eq!(FrequencyKhz::new(118_005).unwrap().to_string(), "118.005");
}

#[test]
fn a_malformed_clearance_does_not_deserialize() {
    let good = serde_json::to_value(as_filed(1)).unwrap();
    assert_eq!(
        serde_json::from_value::<DepartureClearance>(good.clone()).unwrap(),
        as_filed(1)
    );
    for (key, bad) in [
        ("squawk", json!("8000")),
        ("departureFrequencyKhz", json!(99_900)),
        ("departureFrequencyKhz", json!(132.425)),
        ("revision", json!(-1)),
    ] {
        let mut clearance = good.clone();
        clearance[key] = bad;
        assert!(
            serde_json::from_value::<DepartureClearance>(clearance).is_err(),
            "{key}"
        );
    }
}

#[test]
fn a_clearance_must_say_whether_it_is_simulated() {
    let mut unlabelled = serde_json::to_value(as_filed(1)).unwrap();
    unlabelled.as_object_mut().unwrap().remove("isSimulated");
    let refusal = serde_json::from_value::<DepartureClearance>(unlabelled).unwrap_err();
    assert!(refusal.to_string().contains("isSimulated"), "{refusal}");
}

#[test]
fn the_window_runs_from_30_minutes_before_to_105_minutes_after_both_included() {
    let departure = 1_000_000;
    let window = RequestWindowPolicy::default().around(departure);
    let position = |offset_secs| window.position(departure + offset_secs);
    assert_eq!(position(-1801), WindowPosition::Before);
    assert_eq!(position(-1800), WindowPosition::Open);
    assert_eq!(position(0), WindowPosition::Open);
    assert_eq!(position(6300), WindowPosition::Open);
    assert_eq!(position(6301), WindowPosition::Closed);
}
