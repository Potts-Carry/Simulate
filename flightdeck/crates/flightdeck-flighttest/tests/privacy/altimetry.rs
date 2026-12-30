use super::{AIR, Test, Track, json};

#[test]
fn app_state_drops_setting_and_silent_findings() -> Test {
    let mut r = Track::depart();
    r.row(
        "app_state",
        &json!({"flight_phase":AIR,"baro_setting_hpa":1020.67,
        "baro_standard":false,"cabin_behaviour":"Outside","cabin_finding":"StaticBlocked"})
        .to_string(),
    );
    r.land();
    r.run(&[0., 60.], None)
}

pub(super) fn check(text: &str) {
    for denied in [
        "baro_setting_hpa",
        "baro_standard",
        "1020.67",
        "cabin_behaviour",
        "cabin_finding",
        "StaticBlocked",
    ] {
        assert!(!text.contains(denied), "redacted export leaked {denied}");
    }
}
