use super::{check, prims};

#[test]
fn the_electrical_box_has_solid_sheets_handles_and_instrument_glasses() {
    let parts = prims();
    check(&parts, "/P38g/CockpitInterior/SwitchBoxes");
    check(&parts, "/P38g/CockpitInterior/PanelMount");
    check(&parts, "/P38g/CockpitInterior/PanelMount/Studs");
    for item in [
        "Lid",
        "Rims",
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
