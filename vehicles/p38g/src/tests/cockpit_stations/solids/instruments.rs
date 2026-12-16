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
    for name in ["Skin", "Fold", "Heads", "Return"] {
        check(&parts, &format!("/P38g/CockpitInterior/PortLiner/{name}"));
    }
}
