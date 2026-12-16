//! Landmarks independent of the camera solution. Work on the exported
//! surfaces so a displaced subassembly cannot pass on its design origin.

use super::super::Z4986_CAMERA;
use super::{DVec2, DVec3, project, wing_cameras};
use sim_p38g::{P38MeshPrim, p38g_mesh_prims};

fn midpoint(parts: &[P38MeshPrim], suffix: &str, select: impl Fn(DVec3) -> bool) -> DVec3 {
    let part = parts
        .iter()
        .find(|p| p.prim_path.ends_with(suffix))
        .unwrap();
    let positions = part.vertices.iter().map(|v| {
        part.rest_to_aircraft
            .transform_point3(DVec3::from(v.position.map(f64::from)))
    });
    let (min, max) = positions.filter(|&v| select(v)).fold(
        (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)),
        |(lo, hi), v| (lo.min(v), hi.max(v)),
    );
    let c = min.midpoint(max);
    assert!(c.is_finite(), "empty region on {suffix}");
    c
}

fn front(p: DVec3, uv: [f64; 2], limit: f64) {
    let result = project(&Z4986_CAMERA, [788, 619], p);
    assert!(
        result.distance(DVec2::from(uv)) <= limit,
        "Z-4986 at {p} gave {result}, measured {uv:?}"
    );
}

fn wings(p: DVec3, seen: [[f64; 2]; 2], limit: f64) {
    for ((name, size, camera), uv) in wing_cameras().into_iter().zip(seen) {
        let result = project(&camera, size, p);
        assert!(
            result.distance(DVec2::from(uv)) <= limit,
            "{name} at {p} gave {result}, measured {uv:?}"
        );
    }
}

#[test]
fn both_electrical_meters_ears_and_lower_box_register_in_place() {
    let parts = p38g_mesh_prims();
    for (i, (dial, ear, pins)) in [
        ([580., 361.], [394.5, 305.], [[110.5, 432.5], [356., 463.]]),
        ([626., 359.], [439.5, 305.], [[134., 425.], [379.5, 467.5]]),
    ]
    .into_iter()
    .enumerate()
    {
        let crystal = midpoint(&parts, "/SwitchBoxes/CoverGlass", |v| {
            (v.x > 0.297) == (i == 1)
        });
        let stud = midpoint(&parts, "/PanelMount/Studs", |v| {
            v.z > 0.23 && (v.x > 0.) == (i == 1)
        });
        let pin = midpoint(&parts, "/SwitchBoxes/Plated", |v| {
            v.y < 0.636 && v.z > 0.1 && (v.x > -0.0855) == (i == 1)
        });
        front(crystal, dial, 1.8);
        front(stud, ear, 2.3);
        wings(pin, pins, 3.6);
    }
    let cover = midpoint(&parts, "/SwitchBoxes/Plated", |v| {
        v.z < 0.060 && v.x > 0. && v.y < 0.655
    });
    wings(cover, [[209., 434.], [464., 529.]], 2.5);
    let title = midpoint(&parts, "/Placards/MainSwitchBox", |_| true);
    front(title, [496., 386.], 1.8);
}

fn points(state: &sim_core::AirframeArticulation, suffix: &str) -> Vec<DVec3> {
    let asset = sim_maplibre::UsdAircraftAsset::p38g_shared().unwrap();
    let draws = asset.evaluate_draws(state, sim_maplibre::SlotCameraRole::PilotEye);
    let draw = draws
        .iter()
        .find(|d| asset.parts()[d.part_index].prim_path.ends_with(suffix))
        .unwrap();
    asset.parts()[draw.part_index]
        .vertices
        .iter()
        .map(|v| {
            draw.part_to_aircraft
                .transform_point3(DVec3::from(v.position.map(f64::from)))
        })
        .collect()
}

// A world-aligned bounding box changes centre when its contents
// pitch. The same vertices must carry each landmark in every pose.
fn centre(vertices: impl Iterator<Item = DVec3>) -> DVec3 {
    let (sum, count) = vertices.fold((DVec3::ZERO, 0_usize), |(sum, count), p| {
        (sum + p, count + 1)
    });
    assert!(count > 0);
    sum / count as f64
}

fn trim_marks(state: &sim_core::AirframeArticulation) -> [DVec3; 4] {
    let knob = points(state, "/AileronTab");
    let hub = centre(knob.iter().copied());
    let dial = points(state, "/AileronTab/Studs");
    let upper = centre(dial.iter().copied().filter(|v| v.z > hub.z + 0.029));
    let starboard = centre(dial.iter().copied().filter(|v| v.x > hub.x + 0.034));
    let needle = points(state, "/AileronTab/Pointer");
    let arrow = needle
        .iter()
        .max_by(|a, b| a.distance(hub).total_cmp(&b.distance(hub)))
        .unwrap();
    [hub, upper, starboard, *arrow]
}

#[test]
fn trim_follows_the_column_but_rotates_inside_its_own_cover() {
    let mut state = sim_core::AirframeArticulation::default();
    for (i, (name, size, camera)) in wing_cameras().into_iter().enumerate() {
        super::super::wing_controls(&mut state, i == 1);
        let marks = trim_marks(&state);
        for (k, obs) in [
            [[342.5, 284.3], [540.1, 431.3]],
            [[334.5, 259.6], [530.7, 398.1]],
            [[365.8, 285.6], [571.2, 450.7]],
            [[342.7, 259.5], [541.8, 403.]],
        ]
        .into_iter()
        .enumerate()
        {
            let px = project(&camera, size, marks[k]);
            assert!(
                px.distance(obs[i].into()) < 3.7,
                "{name} trim mark {k}: {px} vs {:?}",
                obs[i]
            );
        }
    }
    let forward = trim_marks(&state);
    super::super::front_controls(&mut state);
    let aft = trim_marks(&state);
    assert!(aft[0].y < forward[0].y - 0.24);
    for k in [1, 2, 3] {
        let distance = aft[k].distance(aft[0]);
        assert!((distance - forward[k].distance(forward[0])).abs() < 1e-5);
    }
    for value in [-1., 1.] {
        state.cockpit.trim_norm = [value, 0., 0.];
        let rotated = trim_marks(&state);
        assert!(rotated[3].distance(aft[3]) > 0.038);
        assert!(rotated[1].distance(aft[1]) < 1e-6);
        assert!(rotated[2].distance(aft[2]) < 1e-6);
        assert!(rotated[0].distance(aft[0]) < 0.0015);
    }
}

#[test]
fn the_mouth_branch_and_ferrule_fit_the_exposed_duct_in_z4986() {
    let parts = p38g_mesh_prims();
    let landmark = |select: fn(DVec3) -> bool| midpoint(&parts, "/Demister/Rims", select);
    front(landmark(|p| p.x < 0.100), [469., 86.], 1.8);
    front(landmark(|p| p.x > 0.221 && p.x < 0.280), [604., 187.], 2.0);
    front(landmark(|p| p.z > 0.384 && p.z < 0.420), [639., 254.], 1.8);
}
