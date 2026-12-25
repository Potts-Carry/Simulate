//! Places of small external parts, checked against positions triangulated from photographs.

use glam::Vec3;

use crate::drawing::{x_to_bl, y_to_fs, z_to_wl};
use crate::{Wp3dLivery, wp3d_airframe_prims, wp3d_mesh_prims};

/// Lowest and highest `(FS, BL, WL)` of a prim, inches.
fn extents_in(path: &str) -> [Vec3; 2] {
    let prims = wp3d_mesh_prims();
    let prim = prims.iter().find(|p| p.prim_path == path);
    assert!(prim.is_some(), "missing {path}");
    prim.into_iter()
        .flat_map(|p| {
            p.vertices.iter().map(|v| {
                let at = p
                    .rest_to_aircraft
                    .transform_point3(Vec3::from(v.position).as_dvec3())
                    .as_vec3();
                Vec3::new(y_to_fs(at.y), x_to_bl(at.x), z_to_wl(at.z))
            })
        })
        .fold(
            [Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)],
            |[lo, hi], p| [lo.min(p), hi.max(p)],
        )
}

fn assert_near(what: &str, model_in: f32, photo_in: f32, tolerance_in: f32) {
    assert!(
        (model_in - photo_in).abs() <= tolerance_in,
        "{what}: model {model_in:.1} in, photographs {photo_in:.1} in +-{tolerance_in:.1}"
    );
}

/// The former spinners were pointed and ended `7 in` further forward.
#[test]
fn spinners_end_in_a_blunt_nose_where_the_photographs_show_it() {
    for (prop, nose_fs) in [
        ("Prop1", 407.0),
        ("Prop2", 401.0),
        ("Prop3", 401.0),
        ("Prop4", 407.0),
    ] {
        let [lo, hi] = extents_in(&format!("/Wp3d/{prop}/SpinnerCone"));
        assert_near(prop, lo.x, nose_fs, 2.0);
        assert_near(prop, hi.y - lo.y, 31.5, 1.0);
    }
}

/// The former pylon hung at `BL -465`, about `62 in` too far inboard.
#[test]
fn cloud_physics_pylon_hangs_under_the_outer_wing() {
    let [lo, hi] = extents_in("/Wp3d/MissionPods/PortCloudPhysicsPylon");
    assert_near("pylon span centre", 0.5 * (lo.y + hi.y), -527.0, 8.0);
    assert_near("pylon low edge", lo.z, 104.0, 8.0);
    assert!(
        hi.z > 130.0,
        "the struts must reach the wing, top at WL {:.1}",
        hi.z
    );
}

/// The former wing carried eight flap-track fairings that no photograph shows.
#[test]
fn no_flap_track_fairings_hang_under_the_wing() {
    let prims = wp3d_mesh_prims();
    assert!(!prims.iter().any(|p| p.prim_path.contains("Canoe")));
}

/// The former boom reached `35 in` further forward and lay on the chord line.
#[test]
fn wingtip_boom_hangs_under_the_port_tip() {
    let [lo, hi] = extents_in("/Wp3d/Probes/PortWingtipGustProbeTip");
    assert_near("boom tip", lo.x, 448.0, 6.0);
    assert_near("boom height", 0.5 * (lo.z + hi.z), 138.5, 3.0);
}

/// The former wing had a fixed panel `50 in` wide behind the inboard nacelle.
#[test]
fn flaps_run_unbroken_from_the_wing_root_to_the_aileron() {
    let [_, inboard] = extents_in("/Wp3d/Wing/FlapInboardRight");
    let [outboard, _] = extents_in("/Wp3d/Wing/FlapOutboardRight");
    assert!((outboard.y - inboard.y).abs() < 1.0);
}

/// The former wires ran from a tall mast at `FS 335`.
#[test]
fn dorsal_wires_start_behind_the_forward_blades() {
    let [lo, hi] = extents_in("/Wp3d/Hardware/DorsalHfWires");
    assert_near("wire foot", lo.x, 447.0, 6.0);
    assert_near("wire top", hi.z, 400.0, 6.0);
}

/// Furthest forward station of an airframe's nose boom, inches.
fn nose_boom_tip_fs(livery: Wp3dLivery) -> f32 {
    wp3d_airframe_prims(livery)
        .iter()
        .filter(|p| p.prim_path.contains("NoseGustProbe"))
        .map(|p| extents_in(&p.prim_path)[0].x)
        .fold(f32::INFINITY, f32::min)
}

/// Both aircraft formerly wore the boom of `N43RF`.
#[test]
fn each_airframe_has_its_own_nose_boom_length() {
    assert_near(
        "N43RF boom tip",
        nose_boom_tip_fs(Wp3dLivery::N43rf),
        14.0,
        5.0,
    );
    assert_near(
        "N42RF boom tip",
        nose_boom_tip_fs(Wp3dLivery::N42rf),
        29.5,
        3.0,
    );
}

/// Both aircraft formerly wore the radiometer pod, which only `N42RF` is photographed with.
#[test]
fn each_airframe_hangs_its_own_pods_under_the_wing_roots() {
    let carried = |livery, path: &str| {
        wp3d_airframe_prims(livery)
            .iter()
            .any(|p| p.prim_path == path)
    };
    let [radiometer, boxed] = ["SfmrPod", "PortRootPod"].map(|n| format!("/Wp3d/MissionPods/{n}"));
    assert!(carried(Wp3dLivery::N42rf, &radiometer) && !carried(Wp3dLivery::N43rf, &radiometer));
    assert!(carried(Wp3dLivery::N43rf, &boxed) && !carried(Wp3dLivery::N42rf, &boxed));

    let [lo, hi] = extents_in(&boxed);
    assert_near("box pod front", lo.x, 568.5, 5.0);
    assert_near("box pod back", hi.x, 613.5, 5.0);
    assert_near("box pod centre", 0.5 * (lo.y + hi.y), -82.0, 2.0);
    assert_near("box pod bottom", lo.z, 67.0, 4.0);
    assert!(
        hi.z > 88.0,
        "the pod must reach the wing, top at WL {:.1}",
        hi.z
    );
}
