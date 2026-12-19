//! Photorealistic exterior audit for the P-38G-13-LO: neutral-clay geometry check
//! and harsh-sunlight PBR renders across all three catalog liveries (`miss-virginia`,
//! `bare-metal`, `glacier-girl`) with macro close-ups of armament, wheel wells,
//! turbo/radiator, wingtip/pitot/landing-light, and Fowler/aileron control hardware.

use std::path::Path;
use std::sync::Arc;

use sim_maplibre::UsdAircraftAsset;
use sim_scenario::OperatorViewportMode;

use super::{
    AppSimError, FreeFlightVehicle, Shot, SpawnMode, VerifyHarness, draw_shot, out_dir, settle,
    shot, spawn,
};

const MACRO_SHOTS: &[Shot] = &[
    shot(
        "nose_armament",
        [0.0, 3.05, 0.08],
        [-0.95, 1.35, 0.28],
        38.0,
    ),
    shot(
        "main_wheel_well",
        [-2.42, -1.55, -0.15],
        [-0.65, 1.45, -1.15],
        44.0,
    ),
    shot(
        "nose_wheel_well",
        [0.0, 1.65, -0.30],
        [-0.95, 1.35, -0.95],
        44.0,
    ),
    shot(
        "boom_turbo",
        [-2.44, -1.45, 0.50],
        [-1.45, -0.65, 1.25],
        38.0,
    ),
    shot(
        "boom_radiator",
        [-2.44, -3.75, 0.15],
        [-1.95, 0.65, 0.35],
        38.0,
    ),
    shot(
        "wingtip_pitot_light",
        [-6.25, -0.45, 0.45],
        [-1.65, 2.35, -0.75],
        44.0,
    ),
    shot(
        "fowler_aileron",
        [-4.65, -1.35, 0.25],
        [-1.35, -2.15, -0.65],
        42.0,
    ),
    shot(
        "tail_fin",
        [-2.44, -7.25, 0.96],
        [-2.35, 0.35, 0.10],
        38.0,
    ),
];

const LIVERY_SHOTS: &[Shot] = &[
    shot("quarter", [0.0, 0.2, 0.0], [-7.5, 9.5, 1.8], 45.0),
    shot(
        "nose_armament",
        [0.0, 3.05, 0.08],
        [-0.95, 1.35, 0.28],
        38.0,
    ),
    shot(
        "boom_turbo",
        [-2.44, -1.45, 0.50],
        [-1.45, -0.65, 1.25],
        38.0,
    ),
    shot(
        "boom_radiator",
        [-2.44, -3.75, 0.15],
        [-1.95, 0.65, 0.35],
        38.0,
    ),
    shot(
        "tail_fin",
        [-2.44, -7.25, 0.96],
        [-2.35, 0.35, 0.10],
        38.0,
    ),
];

fn install_asset(h: &mut VerifyHarness, asset: Arc<UsdAircraftAsset>) -> Result<(), AppSimError> {
    let maps = h.rig.maps_mut().ok_or_else(|| AppSimError::Screenshot {
        detail: "P-38G audit missing aircraft renderer".to_owned(),
    })?;
    maps.truth_mut().set_ownship_livery_asset(asset)?;
    Ok(())
}

fn render_set(
    h: &mut VerifyHarness,
    prefix: &str,
    shots: &[Shot],
    dir: &Path,
) -> Result<(), AppSimError> {
    for s in shots {
        let named = Shot { name: s.name, ..*s };
        let sub = dir.join(prefix);
        std::fs::create_dir_all(&sub).map_err(|e| AppSimError::Screenshot {
            detail: format!("{}: {e}", sub.display()),
        })?;
        draw_shot(h, &named, &sub)?;
    }
    Ok(())
}

#[test]
#[ignore = "writes P-38G neutral-clay and multi-livery PBR exterior macro shots into $SIMULATE_VERIFY_OUT"]
fn render_p38g_exterior_audit() -> Result<(), AppSimError> {
    let Some(dir) = out_dir()? else {
        return Ok(());
    };
    let mut h = VerifyHarness::new()?.ok_or_else(|| AppSimError::Screenshot {
        detail: "P-38G exterior audit requires an offscreen GPU".to_owned(),
    })?;
    h.flight.select_vehicle(FreeFlightVehicle::JsbsimP38g)?;
    h.rig.set_show_instruments(false);
    h.rig.set_show_conformal_hud(false);
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Chase);
    spawn(&mut h, SpawnMode::Threshold)?;
    h.flight.update_system_controls(|sys| {
        sys.gear_down = true;
        sys.flaps_norm = 0.75;
    });
    settle(&mut h, 30)?;

    // Warm one frame so MapRig binds the P-38G visual slot before overriding assets.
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

    // 1. Neutral clay pass across all macro close-ups + 3/4 overview.
    let clay = Arc::new(UsdAircraftAsset::p38g_clay()?);
    install_asset(&mut h, clay)?;
    render_set(&mut h, "clay", MACRO_SHOTS, &dir)?;
    if let Some(quarter) = LIVERY_SHOTS.first() {
        render_set(&mut h, "clay", std::slice::from_ref(quarter), &dir)?;
    }

    // 2. Miss Virginia (default OD 41 / Neutral Gray 43) across all macro close-ups + overview.
    let mv = UsdAircraftAsset::p38g_shared()?;
    install_asset(&mut h, mv)?;
    render_set(&mut h, "miss_virginia", MACRO_SHOTS, &dir)?;
    if let Some(quarter) = LIVERY_SHOTS.first() {
        render_set(&mut h, "miss_virginia", std::slice::from_ref(quarter), &dir)?;
    }

    // 3. Bare Metal (Alclad 24S-T + matte OD anti-glare) & Glacier Girl (94th FS).
    for (livery_id, folder) in [
        ("bare-metal", "bare_metal"),
        ("glacier-girl", "glacier_girl"),
    ] {
        let asset = Arc::new(UsdAircraftAsset::p38g_livery(livery_id)?);
        install_asset(&mut h, asset)?;
        render_set(&mut h, folder, LIVERY_SHOTS, &dir)?;
    }

    h.gpu.check_device()?;
    Ok(())
}
