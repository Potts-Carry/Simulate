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
