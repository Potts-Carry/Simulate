use super::{check, prims};

#[test]
fn switchbox_lid_and_apron_have_closed_returns_around_the_bores() {
    let parts = prims();
    for item in ["Lid", "Apron"] {
        check(&parts, &format!("/P38g/CockpitInterior/SwitchBoxes/{item}"));
    }
}
