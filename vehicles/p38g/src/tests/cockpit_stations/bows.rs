//! Check sections in the aircraft frame. These end profiles are
//! estimates from the orthographic construction grid, not callouts.

use super::{INCH_M, Vec3, d, min_by, near, prims, stations};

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
        ("RearGlazingRibs", 178.24, 31.47, 13.40, 16.38),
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

/// The hatch's own frame rises with it: a prim authored about the hatch pane's hinge,
/// with the same hinge axis, holding the rails and end members between the fixed bows.
#[test]
fn the_hatch_carries_its_own_frame() {
    let prims = prims();
    let find = |path: &str| {
        prims
            .iter()
            .find(|p| p.prim_path == path)
            .unwrap_or_else(|| panic!("no {path}"))
    };
    let (pane, frame) = (
        find("/P38g/Canopy/Glazing/Hatch"),
        find("/P38g/Canopy/HatchFrames"),
    );
    for moving in [
        frame,
        find("/P38g/Canopy/HatchFrames/Retainer"),
        find("/P38g/Canopy/HatchFrames/Heads"),
        find("/P38g/Canopy/HatchFrames/StayClip"),
    ] {
        assert_eq!(moving.rest_to_aircraft, pane.rest_to_aircraft);
        assert_eq!(moving.custom_hinge_axis, pane.custom_hinge_axis);
        assert_eq!(moving.control_joints, pane.control_joints);
    }
    let members = stations(&prims, "/P38g/Canopy/HatchFrames");
    assert!(min_by(&members, |p| p.y) > d::WINDSCREEN_TOP_FRAME_FS_IN);
    // Only the two rotating hinge sleeves straddle the aft station.
    let pivot = frame.rest_to_aircraft.w_axis.truncate().as_vec3();
    for point in members.iter().filter(|v| v.y >= d::HATCH_AFT_FRAME_FS_IN) {
        let delta = Vec3::new(0., d::fs_to_y(point.y), d::frl_to_z(point.z)) - pivot;
        assert!(
            (0.046..0.068).contains(&(point.x.abs() * INCH_M)) && delta.length() <= 0.0081,
            "{point}"
        );
    }
    for side in [-1., 1.] {
        assert!(
            members
                .iter()
                .any(|p| side * p.x > 0. && (p.y - d::HATCH_AFT_FRAME_FS_IN) * INCH_M > 0.0078)
        );
    }
    // The fixed frame keeps both bows from sill to sill.
    let fixed = stations(&prims, "/P38g/Canopy/InteriorFrames");
    for bow in [d::WINDSCREEN_TOP_FRAME_FS_IN, d::HATCH_AFT_FRAME_FS_IN] {
        let low = min_by(
            &fixed
                .iter()
                .copied()
                .filter(|p| (p.y - bow).abs() < 0.6)
                .collect::<Vec<_>>(),
            |p| p.z,
        );
        assert!(
            low < d::SIDE_WINDOW_SILL_IN + 1.5,
            "bow at {bow} ends at {low}"
        );
    }
}

/// Positions in mm from the two Youngerman window views, using a
/// common pitch on both legs. The H side view constrains the slopes.
/// The envelope includes the inside tails as well as the heads.
#[test]
fn both_diagonals_and_their_fasteners_follow_the_winding_light() {
    let parts = prims();
    let find = |path: &str| parts.iter().find(|p| p.prim_path == path).unwrap();
    for (name, side) in [("Left", -1.), ("Right", 1.)] {
        let glass = find(&format!("/P38g/Canopy/Glazing/SideWindow{name}"));
        let base = format!("/P38g/Canopy/Sash{name}");
        for end in ["CrossHeads", "CrossStraps", "CrossLiners"] {
            let mesh = find(&format!("{base}/{end}"));
            assert_eq!(mesh.control_joints, glass.control_joints);
            assert_eq!(mesh.rest_to_aircraft, glass.rest_to_aircraft);
        }
        let heads = find(&format!("{base}/CrossHeads"));
        let mut covered = vec![false; heads.vertices.len()];
        for (pitch, width, height) in [
            (-3., 330., 646.),
            (-2., 362., 589.),
            (-1., 390., 531.),
            (0., 414., 472.),
            (1., 432., 413.),
            (2., 447., 352.),
            (-2., 431., 367.),
            (-1., 424., 420.),
            (1., 399., 524.),
            (2., 382., 575.),
            (3., 362., 625.),
        ] {
            let y = d::fs_to_y(140. - 3.25 * pitch) * 1000.;
            let target = Vec3::new(side * width, y, height);
            let mut min = Vec3::splat(f32::INFINITY);
            let mut max = -min;
            for (v, hit) in heads.vertices.iter().zip(&mut covered) {
                let p = Vec3::from(v.position) * 1000.;
                if p.distance(target) < 7. {
                    min = min.min(p);
                    max = max.max(p);
                    *hit = true;
                }
            }
            let centre = (min + max) * 0.5;
            let size = max - min;
            assert!(centre.distance(target) < 2.5, "{name} {target} at {centre}");
            assert!((centre.y - y).abs() < 0.1 && (6.0..8.1).contains(&size.y));
        }
        assert!(covered.into_iter().all(|hit| hit));
    }
}
