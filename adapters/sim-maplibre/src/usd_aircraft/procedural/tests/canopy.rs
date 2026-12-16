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
