//! Close-range checks of a C172P package (`d-ecjb` and `n53295`), clay or lit PBR.

use std::path::Path;
use std::sync::Arc;

use sim_maplibre::{BuiltinAirframe, UsdAircraftAsset};
use sim_pack::{DirectoryPackageSource, LoadedSyspack};
use sim_scenario::OperatorViewportMode;

use super::{
    AppSimError, FreeFlightVehicle, Shot, SpawnMode, VerifyHarness, draw_cockpit_look, draw_shot,
    out_dir, settle, shot, spawn,
};

/// Close-up cockpit, panel, canopy, and exterior verification shots in model metres.
const CLOSE: &[Shot] = &[
    shot("dual_panel", [0., 0.594, 0.107], [0., -0.734, 0.296], 43.),
    shot(
        "six_pack",
        [-0.228, 0.598, 0.215],
        [-0.006, -0.355, 0.087],
        34.,
    ),
    shot(
        "instruments_oblique",
        [-0.256, 0.593, 0.222],
        [-0.226, -0.283, 0.096],
        35.,
    ),
    shot("radios", [0.124, 0.59, 0.161], [-0.046, -0.396, 0.05], 53.),
    shot(
        "lower_controls",
        [0.02, 0.58, -0.06],
        [-0.05, -0.45, 0.08],
        46.,
    ),
    shot("footwell", [-0.13, 0.614, -0.213], [0.11, -0.5, 0.23], 55.),
    shot("rear_bench", [0., -1., -0.115], [0., 0.616, 0.456], 61.),
    shot("door_trim", [-0.491, -0.14, 0.003], [0.81, 0.32, 0.38], 65.),
    shot("nose_fork", [0., 1.28, -0.92], [-0.82, 0.34, 0.02], 44.),
    shot(
        "main_gear",
        [-1.276, -0.371, -0.95],
        [-0.90, -0.29, 0.02],
        43.,
    ),
    shot("cowling", [0., 1.66, -0.11], [-1.45, 1.91, 0.14], 42.),
    shot("nose", [0., 1.98, 0.], [0.10, 1.52, 0.07], 42.),
    shot("doors", [0., -0.40, 0.], [-3.92, -0.97, 0.22], 32.),
    shot("windscreen", [0., 0.689, 0.492], [-0.926, 1.48, 0.619], 34.),
    shot("comm", [0., -0.68, 0.92], [1.21, -1.26, 0.63], 33.),
    shot("vor", [0., -5.33, 1.32], [-0.73, -1.23, 0.72], 32.),
    shot("tail_trim", [0.38, -5.32, -0.20], [0.95, -1.35, 0.42], 34.),
    shot("tail_livery", [0., -4.10, 0.32], [-4.20, -0.10, 0.15], 34.),
    shot("left_wing", [-2.75, 0.15, 0.70], [-0.95, 1.65, -0.25], 38.),
    shot("underwing", [-3.50, -0.15, 0.68], [0.60, -2.35, -1.65], 48.),
    shot("quarter", [0., -0.774, 0.121], [6.82, 6.58, -0.082], 38.),
    shot("profile", [0., -1.73, 0.078], [-12., 0., 0.36], 24.),
    shot(
        "profile_starboard",
        [0., -1.73, 0.078],
        [12., 0., 0.36],
        24.,
    ),
];

fn candidate() -> Result<Arc<UsdAircraftAsset>, AppSimError> {
    let tail = std::env::var("SIMULATE_C172P_TAIL").unwrap_or_else(|_| "d-ecjb".to_owned());
    if let Some(dir) = std::env::var_os("SIMULATE_C172P_PACKAGE") {
        let package = LoadedSyspack::load(&DirectoryPackageSource::new(dir))?;
        assert_eq!(package.manifest().id, "c172p");
        assert_eq!(
            package.instrument_pack(),
            sim_pack::builtin_c172p_package()?.instrument_pack()
        );
        return Ok(Arc::new(UsdAircraftAsset::from_syspack_livery(
            &package, &tail,
        )?));
    }
    if tail == "d-ecjb" {
        return Ok(UsdAircraftAsset::builtin(BuiltinAirframe::DEcjb)?);
    }
    let package = sim_pack::builtin_c172p_package()?;
    Ok(Arc::new(UsdAircraftAsset::from_syspack_livery(
        &package, &tail,
    )?))
}

fn draw(h: &mut VerifyHarness, s: &Shot, dir: &Path) -> Result<(), AppSimError> {
    let origin = h.flight.model_origin_from_cg_frd_m();
    let shift = glam::DVec3::new(origin.y, origin.x, -origin.z);
    let adjusted = Shot {
        target: (glam::DVec3::from(s.target) + shift).to_array(),
        ..*s
    };
    draw_shot(h, &adjusted, dir)
}

#[test]
#[ignore = "writes C172P model verification shots into $SIMULATE_VERIFY_OUT"]
fn render_c172p_detail() -> Result<(), AppSimError> {
    let Some(dir) = out_dir()? else {
        return Ok(());
    };
    let mut h = VerifyHarness::new()?.ok_or_else(|| AppSimError::Screenshot {
        detail: "C172P detail shots require an offscreen GPU".to_owned(),
    })?;
    h.flight.select_vehicle(FreeFlightVehicle::JsbsimC172p)?;
    h.rig
        .supervisor_mut()
        .set_free_aerodrome(sim_scenery::AerodromeId::NewarkKewr);
    h.rig.set_show_instruments(false);
    h.rig.set_show_conformal_hud(false);
    h.rig.set_hide_cockpit_controls(false);
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Chase);
    spawn(&mut h, SpawnMode::Threshold)?;
    settle(&mut h, 30)?;
    // Sync MapRig's ownship_visual to C172p once before installing the candidate/clay override.
    let warm_cam = h.flight.display_camera(OperatorViewportMode::Chase)?;
    let warm_sky = crate::sky_rig::SkyFrame::fixed_sun(
        h.flight.world().body(),
        h.flight.world().sun_direction_ecef(),
    );
    let _ = h.rig.prepare_frame(
        &h.gpu.queue,
        super::SHOT_SIZE,
        &h.flight,
        &warm_cam,
        &warm_sky,
        &[],
    )?;
    let model = candidate()?;
    let maps = h.rig.maps_mut().ok_or_else(|| AppSimError::Screenshot {
        detail: "C172P shot missing the aircraft renderer".to_owned(),
    })?;
    maps.truth_mut()
        .set_ownship_livery_asset(Arc::clone(&model))?;
    for s in CLOSE {
        let mode = match s.name {
            "dual_panel"
            | "six_pack"
            | "instruments_oblique"
            | "radios"
            | "lower_controls"
            | "footwell"
            | "rear_bench"
            | "door_trim" => OperatorViewportMode::Cockpit,
            _ => OperatorViewportMode::Chase,
        };
        h.rig.supervisor_mut().set_viewport_mode(mode);
        draw(&mut h, s, &dir)?;
    }
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Cockpit);
    for (yaw, pitch, name) in [
        (0., -5., "forward"),
        (2., -28., "scan"),
        (0., -52., "controls"),
        (-75., -10., "left"),
        (75., -10., "right"),
        (0., 35., "header"),
    ] {
        draw_cockpit_look(&mut h, yaw, pitch, &dir.join(format!("{name}.png")))?;
    }
    assert!(
        h.rig
            .maps_mut()
            .and_then(|maps| maps.truth_mut().active_ownship_asset())
            .is_some_and(|active| Arc::ptr_eq(&model, &active))
    );
    h.gpu.check_device()?;
    Ok(())
}
