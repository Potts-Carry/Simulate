use super::*;

#[test]
fn non_turbine_default_throttle_is_0_75_and_turbine_is_1_0() {
    let base = CruisePower {
        target_rpm: None,
        fixed_throttle: None,
        map_hold_inhg: None,
        target_n1_pct: None,
        target_mach: None,
        max_kcas: None,
        governed: false,
        turbine: false,
    };
    assert!((fallback_throttle(&base) - 0.75).abs() < 1e-12);
    assert!(
        (fallback_throttle(&CruisePower {
            turbine: true,
            ..base
        }) - 1.0)
            .abs()
            < 1e-12
    );
    assert!(
        (fallback_throttle(&CruisePower {
            fixed_throttle: Some(0.62),
            ..base
        }) - 0.62)
            .abs()
            < 1e-12
    );
}
