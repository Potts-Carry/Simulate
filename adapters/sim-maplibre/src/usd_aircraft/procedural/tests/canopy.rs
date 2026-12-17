use glam::{DVec3, Vec3};
use sim_core::AirframeArticulation;

use crate::{SlotCameraRole, UsdAircraftAsset};

/// The canopy opens as the P-38G's did: the top hatch swings up about its aft
/// frame, lifting its forward edge clear, and each side window winds down past
/// the sill, the other panes staying put.
#[test]
fn p38g_canopy_hatch_swings_up_and_side_windows_wind_down() {
    let p38 = UsdAircraftAsset::p38g().unwrap();
    let mut open = AirframeArticulation::default();
    open.cockpit.canopy = sim_core::CanopyOpening {
        hatch: 1.0,
        side_windows: [1.0, 0.0],
    };
    // Where the vertex of `path` furthest along `toward` goes as the canopy opens.
    let moved = |path: &str, toward: DVec3| {
        let index = p38
            .parts()
            .iter()
            .position(|p| p.prim_path == path)
            .unwrap();
        let vertex = p38.parts()[index]
            .vertices
            .iter()
            .map(|v| Vec3::from_array(v.position).as_dvec3())
            .max_by(|a, b| a.dot(toward).total_cmp(&b.dot(toward)))
            .unwrap();
        let at = |a: &AirframeArticulation| {
            let draws = p38.evaluate_draws(a, SlotCameraRole::External);
            let draw = draws.iter().find(|d| d.part_index == index).unwrap();
            draw.part_to_aircraft.transform_point3(vertex)
        };
        (at(&AirframeArticulation::default()), at(&open))
    };
    let (shut, raised) = moved("/P38g/Canopy/Glazing/Hatch", DVec3::Y);
    assert!(
        raised.z > shut.z + 0.4 && raised.y < shut.y,
        "{shut:?} -> {raised:?}"
    );
    // The hatch's frame goes up with its pane.
    let (frame_shut, frame_raised) = moved("/P38g/Canopy/HatchFrames", DVec3::Y);
    assert!(
        frame_raised.z > frame_shut.z + 0.4,
        "{frame_shut:?} -> {frame_raised:?}"
    );
    for suffix in ["", "/Mount", "/Reflector"] {
        let path = format!("/P38g/Canopy/MirrorFairing{suffix}");
        let (mirror, lifted) = moved(&path, DVec3::Y);
        assert!(
            lifted.z > mirror.z + 0.35 && lifted.y < mirror.y - 0.4,
            "{path}: {mirror:?} -> {lifted:?}"
        );
    }
    let sill = f64::from(sim_p38g::canopy_sill_z(shut.y as f32));
    let (top, wound) = moved("/P38g/Canopy/Glazing/SideWindowLeft", DVec3::Z);
    assert!(
        top.z > sill + 0.1 && wound.z < sill + 0.01,
        "{top:?} -> {wound:?}"
    );
    // Its top edge ends out on the sill, not standing inside the cabin.
    assert!(wound.x < top.x - 0.05 && (wound.y - top.y).abs() < 1e-9);
    for fixed in [
        "Glazing/SideWindowRight",
        "Glazing/Windscreen",
        "Glazing/Rear",
        "RearGlazingRibs",
        "InteriorFrames",
    ] {
        let (a, b) = moved(&format!("/P38g/Canopy/{fixed}"), DVec3::Z);
        assert!(a.abs_diff_eq(b, 1e-9), "{fixed}");
    }
}

// A correct end height can hide the bottom edge sticking through the skin
// part way down. Exercise the same guide transforms used by external views.
#[test]
fn lowered_glass_stays_in_the_window_pockets_on_both_sides() {
    let asset = UsdAircraftAsset::p38g_shared().unwrap();
    let mut state = AirframeArticulation::default();
    let mut expected = std::collections::BTreeSet::new();
    for side in ["Left", "Right"] {
        expected.insert(format!("/P38g/Canopy/Glazing/SideWindow{side}"));
        for name in [
            "Cap",
            "Liner",
            "Bead",
            "Bedding",
            "Fasteners",
            "Field",
            "Stencil",
            "CrossStraps",
            "CrossLiners",
            "CrossHeads",
        ] {
            expected.insert(format!("/P38g/Canopy/Sash{side}/{name}"));
        }
    }
    for step in 1..=40 {
        state.cockpit.canopy.side_windows = [step as f64 / 40.0; 2];
        let draws = asset.evaluate_draws(&state, SlotCameraRole::External);
        let mut remaining = expected.clone();
        for draw in draws {
            let part = &asset.parts()[draw.part_index];
            if !part
                .prim_path
                .starts_with("/P38g/Canopy/Glazing/SideWindow")
                && !part.prim_path.starts_with("/P38g/Canopy/Sash")
            {
                continue;
            }
            assert!(
                remaining.remove(part.prim_path.as_str()),
                "unexpected part {}",
                part.prim_path
            );
            for v in &part.vertices {
                let p = draw
                    .part_to_aircraft
                    .transform_point3(Vec3::from(v.position).as_dvec3())
                    .as_vec3();
                let sill = sim_p38g::canopy_sill_z(p.y);
                if step == 40 {
                    assert!(p.z < sill, "{p} above the sill");
                }
                if p.z < sill {
                    let skin = sim_p38g::gondola_half_width_at(p.y, p.z);
                    assert!(
                        p.x.abs() < skin,
                        "window at {p} outside {skin} at step {step}"
                    );
                }
            }
        }
        assert!(
            remaining.is_empty(),
            "missing parts at step {step} {remaining:?}"
        );
    }
}

/// One right-hand stay in 53021AC. Both terminal poses locate its
/// ball at the same point on the moving cheek. During the lift the
/// ball must come out of the clip and travel inboard of the rail.
#[test]
fn the_hatch_stay_pivots_clear_and_returns_to_its_clip() {
    let asset = UsdAircraftAsset::p38g_shared().unwrap();
    let mut state = AirframeArticulation::default();
    let origin = DVec3::new(0.273, 0.291, 0.721);
    let mut dock = DVec3::ZERO;
    for step in 0..=32 {
        state.cockpit.canopy.hatch = step as f64 / 32.;
        let draws = asset.evaluate_draws(&state, SlotCameraRole::External);
        let item = |suffix: &str| {
            draws
                .iter()
                .find(|d| asset.parts()[d.part_index].prim_path.ends_with(suffix))
                .unwrap()
        };
        let rod = item("/HatchStay/Rod");
        let clip = item("/HatchFrames/StayClip");
        let frame = rod.part_to_aircraft;
        assert!(frame.transform_point3(origin).distance(origin) < 0.00001);
        let points = asset.parts()[rod.part_index]
            .vertices
            .iter()
            .map(|v| Vec3::from(v.position).as_dvec3())
            .filter(|v| v.distance(origin) > 0.5786);
        let (lo, hi) = points.fold(
            (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)),
            |(lo, hi), v| (lo.min(v), hi.max(v)),
        );
        let tip = frame.transform_point3(lo.midpoint(hi));
        assert!((tip.distance(origin) - 0.58316).abs() < 0.0001);
        let local = clip.part_to_aircraft.inverse().transform_point3(tip);
        match step {
            0 => {
                assert!(tip.distance(DVec3::new(0.263, -0.29125, 0.690)) < 0.001);
                dock = local;
            }
            16 => assert!(tip.x < 0.19 && local.distance(dock) > 0.12),
            32 => {
                assert!(local.distance(dock) < 0.00005);
                assert!(tip.distance(DVec3::new(0.263, -0.1772, 1.0686)) < 0.003);
            }
            _ => assert!(local.distance(dock) > 0.012),
        }
    }
}

#[test]
fn each_window_crank_follows_only_its_own_glass() {
    let asset = UsdAircraftAsset::p38g_shared().unwrap();
    for side in ["Left", "Right"] {
        let part = |name| {
            let path = format!("/P38g/CockpitInterior/Window{side}/{name}");
            asset
                .parts()
                .iter()
                .position(|p| p.prim_path == path)
                .unwrap()
        };
        let grip = part("Grip");
        let bearing = part("Bearing");
        let vertex = DVec3::from(asset.parts()[grip].vertices[0].position.map(f64::from));
        let mut state = AirframeArticulation::default();
        let mut positions = Vec::new();
        for openings in [[0., 0.], [1. / 6., 0.], [1. / 6., 1. / 6.], [0., 1. / 6.]] {
            state.cockpit.canopy.side_windows = openings;
            let draws = asset.evaluate_draws(&state, SlotCameraRole::CockpitInterior);
            let pose = |i| {
                draws
                    .iter()
                    .find(|d| d.part_index == i)
                    .unwrap()
                    .part_to_aircraft
            };
            assert!(pose(bearing).abs_diff_eq(asset.parts()[bearing].rest_to_aircraft, 1e-9));
            assert!(pose(grip).abs_diff_eq(pose(part("Arm")), 1e-9));
            positions.push(pose(grip).transform_point3(vertex));
        }
        let [a, b, c, d]: [DVec3; 4] = positions.try_into().unwrap();
        let (other, moved) = if side == "Left" { (d, b) } else { (b, d) };
        assert!(other.abs_diff_eq(a, 1e-9));
        assert!(moved.abs_diff_eq(c, 1e-9));
        assert!((a.x - moved.x).abs() < 1e-8);
        assert!((0.092..0.125).contains(&a.distance(moved)));
    }
}
