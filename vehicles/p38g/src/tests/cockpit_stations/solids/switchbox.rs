use super::{check, prims};

#[test]
fn the_electrical_box_has_solid_sheets_handles_and_instrument_glasses() {
    let parts = prims();
    check(&parts, "/P38g/CockpitInterior/SwitchBoxes");
    for item in [
        "Lid",
        "Apron",
        "CoverGlass",
        "Plated",
        "Dials",
        "Graduations",
        "Toggles",
    ] {
        check(&parts, &format!("/P38g/CockpitInterior/SwitchBoxes/{item}"));
    }
}
