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

/// The brightness along the front seam in Z-4986 spans the box.
/// Inverse projection of the rim ellipses gives about five degrees
/// to the horizontal and a 57 mm setback from the ignition centre.
#[test]
fn the_switch_boxes_hang_under_the_right_of_the_board() {
    let contract = p38g_cockpit_contract();
    let board = contract.main_instrument_panel;
    let [_, board_y, board_z] = board.center_m;
    let parts = fitting_prims();
    let (lo, hi) = bounds(&parts, "/P38g/CockpitInterior/SwitchBoxes");
    let (edge, rear) = bounds(&parts, "/P38g/CockpitInterior/SwitchBoxes/Lid");
    let (hem, fold) = bounds(&parts, "/P38g/CockpitInterior/SwitchBoxes/Apron");
    let (_, caps) = bounds(&parts, "/P38g/CockpitInterior/SwitchBoxes/Toggles");
    assert!((rear.z - 0.148).abs() < 0.002 && caps.z < board_z - 0.17);
    assert!((rear.x - edge.x - 0.508).abs() < 0.001);
    assert!((rear.y - 0.825).abs() < 0.002 && rear.y < board_y - 0.016);
    assert!((edge.y - 0.701).abs() < 0.002 && (edge.z - fold.z).abs() < 0.001);
    assert!((hem.y - 0.685).abs() < 0.002 && (hem.z - 0.067).abs() < 0.002);
    // The paired paddle surround stands proud of the lower row.
    assert!((lo.y - 0.648).abs() < 0.003, "aft return {lo}");
    assert!(lo.z > contract.floor_z_m[0] + 0.2, "bottom {} m", lo.z);
    assert!(lo.x < -0.1 && hi.x > 0.35 && rear.x <= 0.5 * board.width_m);
    assert!(hi.y < board_y - 0.016);
}

/// The N-3B gunsight cradle stands cleanly on top of the inner armor-glass shelf at the
/// sight's station, clearing both the instrument hood hem and the board's crown, while the
/// rounded combiner glass sits tilted ~45 deg inside the yoke above the cradle.
#[test]
fn the_gunsight_frame_stands_at_the_sights_station_over_the_coaming() {
    let contract = p38g_cockpit_contract();
    let mount = contract.reflector_gunsight_mount;
    let prims = fitting_prims();
    let (lo, hi) = bounds(&prims, "/P38g/CockpitInterior/GunsightFrame");
    assert!((0.5 * (lo.y + hi.y) - mount.center_m[1]).abs() < 0.02);
    assert!((lo.x + hi.x).abs() < 1e-3);
    assert!(
        hi.x - lo.x < 0.15,
        "compact N-3B cradle should not span the windscreen ({:.3} m)",
        hi.x - lo.x
    );
    let board = contract.main_instrument_panel;
    let crown = board.center_m[2] + 0.5 * board.height_m;
    assert!(
        lo.z > crown + 0.05,
        "cradle foot {:.4} m too close to panel crown {crown:.4} m",
        lo.z
    );
    // Must stay strictly above InstrumentHood/Hem crown (`z = 0.6525 m`).
    assert!(
        lo.z > 0.654,
        "cradle foot {:.4} m intersects InstrumentHood/Hem",
        lo.z
    );
    let (glass_lo, glass_hi) = bounds(&prims, mount.prim_path);
    assert!(glass_lo.z > lo.z && glass_hi.z > hi.z + 0.06);
    // Combiner plate tilted ~45 deg spans nearly equal depth (`dy`) and height (`dz`).
    let combiner_span_y = glass_hi.y - glass_lo.y;
    let combiner_span_z = glass_hi.z - glass_lo.z;
    assert!(
        combiner_span_y > 0.055 && combiner_span_z > 0.055,
        "combiner glass should be tilted ~45 deg, got dy={combiner_span_y:.4} dz={combiner_span_z:.4}"
    );
    for extra in [
        "/P38g/CockpitInterior/GunsightFittings",
        "/P38g/CockpitInterior/GunsightCondenser",
    ] {
        assert!(
            prims
                .iter()
                .any(|p| p.prim_path == extra && !p.vertices.is_empty()),
            "missing {extra}"
        );
    }
    // Combiner glass must not include the horizontal condenser lens (`z >= 0.736`).
    assert!(
        glass_lo.z >= 0.736,
        "combiner glass should exclude lower condenser lens (lo.z={:.4})",
        glass_lo.z
    );
}
