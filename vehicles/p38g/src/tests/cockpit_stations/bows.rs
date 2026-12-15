//! Check sections in the aircraft frame. These end profiles are
//! estimates from the orthographic construction grid, not callouts.

use super::{d, near, prims, stations};

#[test]
fn the_bow_shoulders_and_sill_narrow_toward_the_tail() {
    let assembly = prims();
    for (name, fs, top, rail_x, rail_drop, foot) in [
        (
            "Windscreen",
            d::WINDSCREEN_TOP_FRAME_FS_IN,
            40.1,
            12.73,
            8.46,
            17.8,
        ),
        ("Rear", d::HATCH_AFT_FRAME_FS_IN, 39.24, 11.19, 8.09, 16.3),
    ] {
        let glass = stations(&assembly, &format!("/Canopy/Glazing/{name}"));
        let row = glass.iter().filter(|p| (p.y - fs).abs() < 0.005);
        for side in [-1., 1.] {
            for (x, z) in [
                (0., top),
                (rail_x, top - rail_drop),
                (foot, d::SIDE_WINDOW_SILL_IN),
            ] {
                let miss = row
                    .clone()
                    .map(|p| (p.x - side * x).hypot(p.z - z))
                    .fold(f32::INFINITY, f32::min);
                near(name, miss, 0., 0.15);
            }
        }
    }
}
