//! Photorealistic exterior audit for the P-38G-13-LO: neutral-clay geometry check,
//! multi-lighting PBR comparison (`midday_sun`, `golden_hour`, `overcast_shade`) across
//! all three catalog liveries (`miss-virginia`, `bare-metal`, `glacier-girl`), and macro
//! close-ups of pitot/lights, fuel caps/walkways, oil/coolant hatches, under-wing service
//! drains/tie-downs/intercooler outlets, nose armament/gun camera, Fowler/aileron hardware,
//! and tail-root fillets/trim tabs.

use std::path::Path;
use std::sync::Arc;

use glam::DVec3;
use sim_atmosphere::{WeatherPreset, WindPreset};
use sim_maplibre::{AtmosphereQuality, UsdAircraftAsset};
use sim_render::{Camera, CameraPose};
use sim_scenario::OperatorViewportMode;

use super::{
    AppSimError, FreeFlightVehicle, SHOT_SIZE, Shot, SpawnMode, VerifyHarness, model_to_body,
    out_dir, poll_gpu, settle, shot, spawn,
};
use crate::sky_rig::SkyFrame;

/// Lighting regime used for multi-lighting PBR validation against reference photographs.
#[derive(Clone, Copy)]
struct LightRegime {
    name: &'static str,
    elevation_deg: f64,
    azimuth_deg: f64,
    weather: WeatherPreset,
}

const MIDDAY_SUN: LightRegime = LightRegime {
    name: "midday_sun",
    elevation_deg: 60.0,
    azimuth_deg: 125.0,
    weather: WeatherPreset::Clear,
};

const LIGHT_REGIMES: &[LightRegime] = &[
    // Overhead tropical sunlight (~60 deg el, Guadalcanal p38_02/p38_03).
    MIDDAY_SUN,
    // Low grazing golden-hour sun (~14 deg el, Glacier Girl dawn p38_10 / 42-68008 Alclad).
    LightRegime {
        name: "golden_hour",
        elevation_deg: 14.0,
        azimuth_deg: 105.0,
        weather: WeatherPreset::Clear,
    },
    // Low backlit diffuse overcast sky to catch flat/plastic paint or dead metallic roll-off.
    LightRegime {
        name: "overcast_shade",
        elevation_deg: 22.0,
        azimuth_deg: -50.0,
        weather: WeatherPreset::Overcast,
    },
];

const MACRO_SHOTS: &[Shot] = &[
    shot(
        "nose_armament",
        [0.0, 3.12, -0.02],
        [-0.82, 1.28, 0.20],
        36.0,
    ),
    shot(
        "wingtip_pitot_light",
        [-5.60, -0.62, 0.25],
        [-1.35, 1.95, -0.62],
        38.0,
    ),
    shot(
        "fuel_caps_walkway",
        [-1.20, -0.35, 0.25],
        [-0.75, -0.95, 1.50],
        38.0,
    ),
    shot(
        "boom_coolant_cap",
        [-2.20, 1.38, 0.34],
        [1.05, 0.85, 0.68],
        34.0,
    ),
    shot(
        "boom_oil_door",
        [-2.44, -0.15, 0.44],
        [-0.75, -0.65, 0.95],
        34.0,
    ),
    shot(
        "underwing_service",
        [-2.45, -0.35, 0.02],
        [-1.25, 2.25, -1.20],
        46.0,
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
        "fowler_aileron",
        [-4.65, -1.35, 0.25],
        [-1.35, -2.15, -0.65],
        42.0,
    ),
    shot(
        "tail_root_and_tabs",
        [-1.85, -7.10, 0.58],
        [-1.95, -1.85, 0.65],
        40.0,
    ),
    shot(
        "tail_root_underside",
        [-2.20, -6.95, 0.36],
        [1.40, 1.60, -0.92],
        38.0,
    ),
];

const LIGHTING_SHOTS: &[Shot] = &[
    shot("quarter", [0.0, 0.2, 0.0], [-7.5, 9.5, 1.8], 45.0),
    shot("rear_quarter", [0.0, -2.2, 0.4], [-8.2, -9.0, 2.6], 44.0),
];

const LIVERY_MACRO_SHOTS: &[Shot] = &[
    shot(
        "fuel_caps_walkway",
        [-1.20, -0.35, 0.25],
        [-0.75, -0.95, 1.50],
        38.0,
    ),
    shot(
        "boom_coolant_cap",
        [-2.20, 1.38, 0.34],
        [1.05, 0.85, 0.68],
        34.0,
    ),
    shot(
        "tail_root_and_tabs",
        [-1.85, -7.10, 0.58],
        [-1.95, -1.85, 0.65],
        40.0,
    ),
];

/// Cockpit close-up shots matching the 3 user screenshot angles, an oblique bracket check,
/// and 3 head-shift 6-DoF optical-collimation proof shots (`eye_center`, `eye_right`, `eye_left_clip`).
const COCKPIT_SIGHT_SHOTS: &[Shot] = &[
    shot(
        "cockpit_ring_bead_closeup",
        [-0.078, 0.42, 0.779],
        [-0.004, -0.34, 0.002],
        22.0,
    ),
    shot(
        "cockpit_upper_panel_hood",
        [0.0, 0.62, 0.635],
        [0.0, -0.56, 0.038],
        40.0,
    ),
    shot(
        "cockpit_gunsight_combiner",
        [-0.015, 0.553, 0.755],
        [0.0, -0.36, 0.018],
        28.0,
    ),
    shot(
        "cockpit_gunsight_oblique",
        [-0.01, 0.54, 0.725],
        [0.20, -0.22, 0.065],
        34.0,
    ),
    // 6-DoF parallax proof: all three look straight forward along +Y boresight from design eye y.
    shot("eye_center", [0.0, 0.553, 0.770], [0.0, -0.635, 0.0], 18.0),
    shot("eye_right", [0.024, 0.553, 0.770], [0.0, -0.635, 0.0], 18.0),
    shot(
        "eye_left_clip",
        [-0.046, 0.553, 0.770],
        [0.0, -0.635, 0.0],
        18.0,
    ),
];

fn sky_for_regime(h: &VerifyHarness, regime: LightRegime) -> SkyFrame<'static> {
    let el = regime.elevation_deg.to_radians();
    let az = regime.azimuth_deg.to_radians();
    let model = DVec3::new(-az.sin() * el.cos(), -az.cos() * el.cos(), el.sin());
    let state = h.flight.display_vehicle_state();
    let sun_ecef = (state.attitude * model_to_body(model)).normalize();
    let weather = regime.weather.default_conditions(WindPreset::Calm, 0.0);
    SkyFrame::fixed_sun(h.flight.world().body(), sun_ecef)
        .with_weather(weather, AtmosphereQuality::High)
}

fn draw_lit_shot(
    h: &mut VerifyHarness,
    s: &Shot,
    sky: &SkyFrame<'_>,
    dir: &Path,
) -> Result<(), AppSimError> {
    let far = DVec3::from(s.eye).length() > 100.0;
    for _ in 0..14 {
        let state = h.flight.display_vehicle_state();
        let to_ecef = |v: DVec3| state.attitude * model_to_body(v);
        let origin = state.position_ecef + state.attitude * h.flight.model_origin_from_cg_frd_m();
        let target = origin + to_ecef(DVec3::from(s.target));
        let eye = target + to_ecef(DVec3::from(s.eye));
        let up_model = if DVec3::from(s.eye).normalize().z.abs() > 0.95 {
            DVec3::Y
        } else {
            DVec3::Z
        };
        let cam = Camera {
            pose: CameraPose::looking(eye, target - eye, to_ecef(up_model)),
            fov_y_rad: s.fov_y_deg.to_radians(),
            near_m: if far { 50.0 } else { 0.015 },
        };
        h.rig.invalidate_chart();
        let _globe = h
            .rig
            .prepare_frame(&h.gpu.queue, SHOT_SIZE, &h.flight, &cam, sky, &[])?;
        poll_gpu(&h.gpu)?;
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let quads = h.rig.overlay_quads(h.flight.world());
    h.composite_to_png(&quads, &dir.join(format!("{}.png", s.name)))
}

fn install_asset(h: &mut VerifyHarness, asset: Arc<UsdAircraftAsset>) -> Result<(), AppSimError> {
    let maps = h.rig.maps_mut().ok_or_else(|| AppSimError::Screenshot {
        detail: "P-38G audit missing aircraft renderer".to_owned(),
    })?;
    maps.truth_mut().set_ownship_livery_asset(asset)?;
    Ok(())
}

fn render_lit_set(
    h: &mut VerifyHarness,
    prefix: &str,
    regime: LightRegime,
    shots: &[Shot],
    dir: &Path,
) -> Result<(), AppSimError> {
    let sub = dir.join(prefix);
    std::fs::create_dir_all(&sub).map_err(|e| AppSimError::Screenshot {
        detail: format!("{}: {e}", sub.display()),
    })?;
    let sky = sky_for_regime(h, regime);
    for s in shots {
        draw_lit_shot(h, s, &sky, &sub)?;
    }
    Ok(())
}

fn prepare_harness(h: &mut VerifyHarness) -> Result<(), AppSimError> {
    h.flight.select_vehicle(FreeFlightVehicle::JsbsimP38g)?;
    h.rig.set_show_instruments(false);
    h.rig.set_show_conformal_hud(false);
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Chase);
    spawn(h, SpawnMode::Threshold)?;
    h.flight.update_system_controls(|sys| {
        sys.gear_down = true;
        sys.flaps_norm = 0.75;
    });
    settle(h, 30)?;

    // Warm one frame so MapRig binds the P-38G visual slot before overriding assets.
    let warm_cam = h.flight.display_camera(OperatorViewportMode::Chase)?;
    let warm_sky = SkyFrame::fixed_sun(
        h.flight.world().body(),
        h.flight.world().sun_direction_ecef(),
    );
    let _ = h.rig.prepare_frame(
        &h.gpu.queue,
        SHOT_SIZE,
        &h.flight,
        &warm_cam,
        &warm_sky,
        &[],
    )?;
    Ok(())
}

#[test]
#[ignore = "writes P-38G neutral-clay, multi-lighting PBR, and macro close-up audit PNGs into $SIMULATE_VERIFY_OUT"]
fn render_p38g_exterior_audit() -> Result<(), AppSimError> {
    let Some(dir) = out_dir()? else {
        return Ok(());
    };
    let mut h = VerifyHarness::new()?.ok_or_else(|| AppSimError::Screenshot {
        detail: "P-38G exterior audit requires an offscreen GPU".to_owned(),
    })?;
    prepare_harness(&mut h)?;

    // 1. Neutral clay pass across all macro close-ups + overview.
    let clay = Arc::new(UsdAircraftAsset::p38g_clay()?);
    install_asset(&mut h, clay)?;
    render_lit_set(&mut h, "clay", MIDDAY_SUN, MACRO_SHOTS, &dir)?;
    render_lit_set(&mut h, "clay", MIDDAY_SUN, LIGHTING_SHOTS, &dir)?;

    // 2. Miss Virginia (default OD 41 / Neutral Gray 43): all macros + 3-lighting matrix.
    let mv = UsdAircraftAsset::p38g_shared()?;
    install_asset(&mut h, mv)?;
    render_lit_set(&mut h, "miss_virginia", MIDDAY_SUN, MACRO_SHOTS, &dir)?;
    for &regime in LIGHT_REGIMES {
        let folder = format!("miss_virginia/{}", regime.name);
        render_lit_set(&mut h, &folder, regime, LIGHTING_SHOTS, &dir)?;
    }

    // 3. Bare Metal (Alclad 24S-T) & Glacier Girl (94th FS): 3-lighting matrix + key macros.
    for (livery_id, folder) in [
        ("bare-metal", "bare_metal"),
        ("glacier-girl", "glacier_girl"),
    ] {
        let asset = Arc::new(UsdAircraftAsset::p38g_livery(livery_id)?);
        install_asset(&mut h, asset)?;
        render_lit_set(&mut h, folder, MIDDAY_SUN, LIVERY_MACRO_SHOTS, &dir)?;
        for &regime in LIGHT_REGIMES {
            let sub = format!("{folder}/{}", regime.name);
            render_lit_set(&mut h, &sub, regime, LIGHTING_SHOTS, &dir)?;
        }
    }

    h.gpu.check_device()?;
    Ok(())
}

#[test]
#[ignore = "writes P-38G cockpit gunsight, ring/bead, and upper-hood audit closeups into $SIMULATE_VERIFY_OUT"]
fn render_p38g_cockpit_sight_audit() -> Result<(), AppSimError> {
    let Some(dir) = out_dir()? else {
        return Ok(());
    };
    let mut h = VerifyHarness::new()?.ok_or_else(|| AppSimError::Screenshot {
        detail: "P-38G cockpit sight audit requires an offscreen GPU".to_owned(),
    })?;
    prepare_harness(&mut h)?;
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Cockpit);
    let mv = UsdAircraftAsset::p38g_shared()?;
    install_asset(&mut h, mv)?;
    render_lit_set(
        &mut h,
        "cockpit_sight",
        MIDDAY_SUN,
        COCKPIT_SIGHT_SHOTS,
        &dir,
    )?;
    // Also verify the live interactive OperatorViewportMode::Cockpit seated pilot camera.
    let sky = sky_for_regime(&h, MIDDAY_SUN);
    for _ in 0..14 {
        let cam = h.flight.display_camera(OperatorViewportMode::Cockpit)?;
        h.rig.invalidate_chart();
        let _globe = h
            .rig
            .prepare_frame(&h.gpu.queue, SHOT_SIZE, &h.flight, &cam, &sky, &[])?;
        poll_gpu(&h.gpu)?;
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let quads = h.rig.overlay_quads(h.flight.world());
    h.composite_to_png(&quads, &dir.join("cockpit_sight/cockpit_pilot_eye.png"))?;
    h.gpu.check_device()?;
    Ok(())
}
