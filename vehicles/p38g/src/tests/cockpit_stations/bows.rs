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

#[test]
fn the_three_crosspieces_follow_the_observed_glazing_stations() {
    let assembly = prims();
    for (name, fs, top, x, z) in [
        ("HatchFrames", 139.16, 41.25, 11.78, 32.5),
        ("RearGlazingRibs", 166.25, 35.87, 15.59, 16.35),
        ("RearGlazingRibs", 178.39, 31.41, 13.18, 16.42),
    ] {
        let pts = stations(&assembly, &format!("/Canopy/{name}"));
        // Centre, half shoulder, and both ends. A pair of parallel
        // side rails does not satisfy the crown or shoulder positions.
        for side in [-1., 1.] {
            for bl in [0., 0.5 * x, x] {
                assert!(
                    pts.iter().any(|p| {
                        (p.y - fs).abs() < 0.45
                            && (p.x - side * bl).abs() < 0.29
                            && (if bl == 0. {
                                (p.z - top).abs() < 0.18
                            } else if bl == x {
                                (p.z - z).abs() < 0.3
                            } else {
                                p.z > z + 0.4 * (top - z)
                            })
                    }),
                    "{name} at {fs} BL {}",
                    side * bl
                );
            }
        }
    }
}

#[test]
fn blister_and_mirror_fit_inside_the_drawn_envelope() {
    let assembly = prims();
    let hull = stations(&assembly, "/Canopy/MirrorFairing");
    let apex = hull.iter().map(|v| v.z).fold(f32::NEG_INFINITY, f32::max);
    near(
        "rear view mirror fairing apex",
        apex,
        d::MIRROR_FAIRING_APEX_ABOVE_FRL_IN,
        0.01,
    );
    let plate = stations(&assembly, "/Canopy/MirrorFairing/Reflector");
    let (front, back) = d::MIRROR_FAIRING_FS_IN;
    for p in plate {
        assert!(
            p.y >= front
                && p.y <= back
                && p.z > 41.25
                && p.z < apex
                && p.x.abs() < d::MIRROR_FAIRING_WIDTH_IN / 2.
        );
    }
}
