use glam::Vec3;

use super::fitting_prims;
use crate::cockpit_reservation::p38g_cockpit_contract;
use crate::mesh::P38MeshPrim;

fn bounds(prims: &[P38MeshPrim], path: &str) -> (Vec3, Vec3) {
    let prim = prims
        .iter()
        .find(|p| p.prim_path == path)
        .unwrap_or_else(|| panic!("no prim {path}"));
    prim.vertices.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(lo, hi), v| {
            let p = prim
                .rest_to_aircraft
                .transform_point3(Vec3::from(v.position).as_dvec3())
                .as_vec3();
            (lo.min(p), hi.max(p))
        },
    )
}

/// The seam in Z-4986 reaches almost to the right edge. The lower tier
/// stands closer to the pilot than the slanting top face.
#[test]
fn the_switch_boxes_hang_under_the_right_of_the_board() {
    let contract = p38g_cockpit_contract();
    let board = contract.main_instrument_panel;
    let [_, board_y, board_z] = board.center_m;
    let (lo, hi) = bounds(&fitting_prims(), "/P38g/CockpitInterior/SwitchBoxes");
    assert!(hi.z < board_z - 0.17, "top {} m", hi.z);
    assert!((hi.z - 0.189).abs() < 0.004);
    // The paired paddle surround stands proud of the lower row.
    assert!((lo.y - 0.648).abs() < 0.003, "aft return {lo}");
    let parts = fitting_prims();
    let face_y = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/SwitchBoxes"))
        .unwrap()
        .vertices
        .iter()
        .map(|v| Vec3::from(v.position))
        .filter(|v| v.x > 0.30 && v.z < 0.1)
        .map(|v| v.y)
        .fold(f32::INFINITY, f32::min);
    assert!((face_y - 0.705).abs() < 0.003, "lower tier Y {face_y}");
    assert!(lo.z > contract.floor_z_m[0] + 0.2, "bottom {} m", lo.z);
    assert!(lo.x < -0.1 && hi.x > 0.35 && hi.x <= 0.5 * board.width_m);
    assert!(hi.y < board_y - 0.016 && face_y > board_y - 0.16);
}

/// The sight's frame stands at the gunsight's station, across the centreline,
/// above the sill and the board's crown, with the reflector over its bar.
#[test]
fn the_gunsight_frame_stands_at_the_sights_station_over_the_coaming() {
    let contract = p38g_cockpit_contract();
    let mount = contract.reflector_gunsight_mount;
    let prims = fitting_prims();
    let (lo, hi) = bounds(&prims, "/P38g/CockpitInterior/GunsightFrame");
    assert!((0.5 * (lo.y + hi.y) - mount.center_m[1]).abs() < 0.02);
    assert!((lo.x + hi.x).abs() < 1e-3 && hi.x - lo.x > 0.3);
    let board = contract.main_instrument_panel;
    let crown = board.center_m[2] + 0.5 * board.height_m;
    assert!(
        lo.z > crown,
        "frame foot {} m under the crown {crown} m",
        lo.z
    );
    let (glass_lo, glass_hi) = bounds(&prims, mount.prim_path);
    assert!(glass_lo.z > lo.z && glass_hi.z < hi.z + 0.08);
}
