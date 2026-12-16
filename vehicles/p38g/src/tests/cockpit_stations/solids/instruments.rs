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
