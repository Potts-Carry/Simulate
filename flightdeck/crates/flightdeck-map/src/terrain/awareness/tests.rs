use super::*;

#[test]
fn terrain_is_a_caution_within_1000_ft_and_a_warning_within_100_ft() {
    let limits = HazardElevations::at(3_000.0, false);
    for (below_ft, expected) in [
        (1_010.0, TerrainHazard::Clear),
        (990.0, TerrainHazard::Caution),
        (110.0, TerrainHazard::Caution),
        (90.0, TerrainHazard::Warning),
        (-500.0, TerrainHazard::Warning),
    ] {
        assert_eq!(
            limits.hazard(3_000.0 - below_ft * 0.3048),
            expected,
            "{below_ft} ft"
        );
    }
}

#[test]
fn near_the_ground_only_what_rises_above_the_aircraft_is_a_hazard() {
    let limits = HazardElevations::at(10.0, true);
    assert_eq!(limits.hazard(5.0), TerrainHazard::Clear);
    assert_eq!(limits.hazard(60.0), TerrainHazard::Clear);
    assert_eq!(limits.hazard(80.0), TerrainHazard::Caution);
    assert_eq!(limits.hazard(170.0), TerrainHazard::Warning);
}

#[test]
fn an_unknown_ground_elevation_does_not_hide_a_hazard() {
    assert!(is_ground_inhibited(40.0, Some(0.0)));
    assert!(!is_ground_inhibited(50.0, Some(0.0)));
    assert!(!is_ground_inhibited(40.0, None));
    assert!(!is_ground_inhibited(40.0, Some(f64::NAN)));
    assert!(!is_ground_inhibited(f64::NAN, Some(0.0)));
}
