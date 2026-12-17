use super::{check, prims};

#[test]
fn the_glass_and_rolled_rims_close_around_each_dial() {
    let parts = prims();
    for name in [
        "Board",
        "Binding",
        "Mounts",
        "Ferrules",
        "SelectorIndex",
        "WarningLenses",
        "Bezels",
        "CoverGlass",
        "Clock/Brass",
        "Screws",
        "Slots",
    ] {
        check(
            &parts,
            &format!("/P38g/CockpitInterior/InstrumentPanel/{name}"),
        );
    }
}

#[test]
fn the_hood_has_a_lining_and_the_eyelets_have_a_return() {
    let parts = prims();
    for name in ["Sheet", "Hem", "Binding", "Seam", "SnapHeads"] {
        check(
            &parts,
            &format!("/P38g/CockpitInterior/InstrumentHood/{name}"),
        );
    }
}

#[test]
fn the_left_liner_has_two_faces_around_the_mounting_slots() {
    let parts = prims();
    for name in [
        "Skin", "Fold", "Heads", "Return", "Vent", "Catch", "Throat", "Arrow",
    ] {
        check(&parts, &format!("/P38g/CockpitInterior/PortLiner/{name}"));
    }
}

#[test]
fn the_port_lighting_box_and_its_cable_are_closed_solids() {
    let parts = prims();
    for name in [
        "LightingCases",
        "SwitchCaps",
        "ElectricalEnclosures",
        "PortLamp/Trim",
        "PortLamp/Lead",
    ] {
        check(&parts, &format!("/P38g/CockpitInterior/{name}"));
    }
}

#[test]
fn both_tank_selectors_have_enclosed_castings_on_their_shelf() {
    let parts = prims();
    for suffix in [
        "",
        "/Plates",
        "/Scales",
        "/Pointers",
        "/Collars",
        "/Fasteners",
        "/Boost",
        "/Hoses",
        "/Returns",
    ] {
        check(
            &parts,
            &format!("/P38g/CockpitInterior/FuelSelectors{suffix}"),
        );
    }
}
