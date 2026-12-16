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
        "ignition_b5/print",
        "light_switches/print",
        "oil_dilution/print",
        "dc_amps/print",
        "dc_volts/print",
        "IgnitionMaster",
        "MagnetoLeft",
        "MagnetoRight",
    ] {
        check(&parts, &format!("/P38g/CockpitInterior/SwitchBoxes/{item}"));
    }
}
