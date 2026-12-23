use super::*;

#[test]
fn gunsight_combiner_dispatches_as_optical_reticle_and_other_glass_stays_plain() {
    let p38 = UsdAircraftAsset::p38g_shared().unwrap();
    let find = |suffix: &str| {
        p38.parts()
            .iter()
            .find(|p| p.prim_path.ends_with(suffix))
            .unwrap_or_else(|| panic!("missing {suffix}"))
    };
    let reflector = find("/GunsightReflector");
    let condenser = find("/GunsightCondenser");
    let windscreen = find("/Canopy/Glazing/Windscreen");
    assert_eq!(material_kind(reflector, false, true, false), KIND_GUNSIGHT);
    assert_eq!(material_kind(condenser, false, true, false), 1.0);
    assert_eq!(material_kind(windscreen, false, true, false), 1.0);
}

#[test]
fn propeller_disc_kind_distinguishes_two_three_and_four_blade_discs() {
    let mut part = UsdAircraftAsset::embedded_c172()
        .unwrap()
        .parts()
        .first()
        .cloned()
        .unwrap();
    part.prim_path = "/C172/Powerplant/PropellerDisc".to_owned();
    assert_eq!(material_kind(&part, true, true, false), 2.0);
    part.prim_path = "/P38g/PropDiscLeft".to_owned();
    assert_eq!(material_kind(&part, true, true, false), 3.0);
    part.prim_path = "/Wp3d/PropDisc1".to_owned();
    assert_eq!(material_kind(&part, true, true, false), 3.8);
    part.prim_path = "/Test/4BladeDisc".to_owned();
    assert_eq!(material_kind(&part, true, true, false), 3.8);
}
