//! Visual-fidelity GPU audit for the Lockheed WP-3D Orion NOAA Hurricane Hunter:
//! neutral clay geometry pass, 3-lighting PBR matrix (`midday_sun`, `golden_hour`,
//! `overcast_shade`) for both classic NOAA liveries (`n43rf` "Miss Piggy" primary,
//! `n42rf` "Kermit" secondary), 10 exterior macro close-ups, and 10 interior shots
//! spanning the 3-crew flight deck and pressurized scientific mission cabin.

mod shots;

use std::path::Path;
use std::sync::Arc;

use glam::DVec3;
use sim_atmosphere::{WeatherPreset, WindPreset};
use sim_core::ControlInputs;
use sim_maplibre::{AtmosphereQuality, UsdAircraftAsset};
use sim_render::{Camera, CameraPose};
use sim_scenario::{OperatorViewportMode, SimTimeScale};

use super::{
    AppSimError, FreeFlightVehicle, SHOT_SIZE, Shot, SpawnMode, VerifyHarness, model_to_body,
    out_dir, poll_gpu, settle, spawn,
};
use crate::sky_rig::SkyFrame;
use shots::{
    CLAY_AIRBORNE_SHOTS, INTERIOR_SHOTS, MACRO_AIRBORNE_SHOTS, MACRO_N42RF_SHOTS,
    MACRO_PARKED_SHOTS, PBR_AIRBORNE_SHOTS, PBR_PARKED_SHOTS,
};

#[derive(Clone, Copy)]
struct LightRegime {
    name: &'static str,
    elevation_deg: f64,
    azimuth_deg: f64,
    weather: WeatherPreset,
}

const MIDDAY_SUN: LightRegime = LightRegime {
    name: "midday_sun",
    elevation_deg: 56.0,
    azimuth_deg: 132.0,
    weather: WeatherPreset::Clear,
};

const LIGHT_REGIMES: &[LightRegime] = &[
    MIDDAY_SUN,
    LightRegime {
        name: "golden_hour",
        elevation_deg: 15.0,
        azimuth_deg: 112.0,
        weather: WeatherPreset::Clear,
    },
    LightRegime {
        name: "overcast_shade",
        elevation_deg: 24.0,
        azimuth_deg: -48.0,
        weather: WeatherPreset::Overcast,
    },
];

/// Light the crew sits in outside a clear midday.
const CABIN_REGIMES: &[LightRegime] = &[
    LightRegime {
        name: "golden_hour",
        elevation_deg: 12.0,
        azimuth_deg: 215.0,
        weather: WeatherPreset::Clear,
    },
    LightRegime {
        name: "overcast",
        elevation_deg: 40.0,
        azimuth_deg: 132.0,
        weather: WeatherPreset::Overcast,
    },
    LightRegime {
        name: "dusk",
        elevation_deg: -3.0,
        azimuth_deg: 215.0,
        weather: WeatherPreset::Clear,
    },
    LightRegime {
        name: "night",
        elevation_deg: -35.0,
        azimuth_deg: 132.0,
        weather: WeatherPreset::Clear,
    },
];

/// Interior shots repeated in every one of [`CABIN_REGIMES`].
const CABIN_LIGHT_SHOTS: [&str; 4] = [
    "cockpit_captain_eye",
    "cockpit_wide_3crew",
    "cabin_doppler_radar_console",
    "cabin_aisle_looking_forward",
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

fn draw_wp3d_shot(
    h: &mut VerifyHarness,
    s: &Shot,
    sky: &SkyFrame<'_>,
    near_m: f64,
    dir: &Path,
) -> Result<(), AppSimError> {
    for _ in 0..10 {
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
            near_m,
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
        detail: "WP-3D audit missing aircraft renderer".to_owned(),
    })?;
    maps.truth_mut().set_ownship_livery_asset(asset)?;
    Ok(())
}

fn render_set(
    h: &mut VerifyHarness,
    folder: &str,
    regime: LightRegime,
    shots: &[Shot],
    near_m: f64,
    dir: &Path,
) -> Result<(), AppSimError> {
    if std::env::var("SIMULATE_AUDIT_SET").is_ok_and(|only| !folder.starts_with(&only)) {
        return Ok(());
    }
    let sub = dir.join(folder);
    std::fs::create_dir_all(&sub).map_err(|e| AppSimError::Screenshot {
        detail: format!("{}: {e}", sub.display()),
    })?;
    let sky = sky_for_regime(h, regime);
    for s in shots {
        draw_wp3d_shot(h, s, &sky, near_m, &sub)?;
    }
    Ok(())
}

fn prepare_airborne(h: &mut VerifyHarness) -> Result<(), AppSimError> {
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Chase);
    spawn(h, SpawnMode::Overhead)?;
    h.flight.update_system_controls(|sys| {
        sys.gear_down = false;
        sys.flaps_norm = 0.0;
    });
    for _ in 0..16 {
        h.flight.advance_by(
            0.05,
            ControlInputs {
                throttle: 0.72,
                ..ControlInputs::default()
            },
            SimTimeScale::RealTime,
        )?;
    }
    Ok(())
}

fn prepare_parked(h: &mut VerifyHarness, flaps_norm: f64) -> Result<(), AppSimError> {
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Chase);
    spawn(h, SpawnMode::Threshold)?;
    h.flight.update_system_controls(|sys| {
        sys.gear_down = true;
        sys.flaps_norm = flaps_norm;
        sys.wheel_brake_norm = 1.0;
    });
    settle(h, 24)
}

fn warm_wp3d_harness(h: &mut VerifyHarness) -> Result<(), AppSimError> {
    h.flight.select_vehicle(FreeFlightVehicle::JsbsimWp3d)?;
    h.rig.set_show_instruments(false);
    h.rig.set_show_conformal_hud(false);
    prepare_airborne(h)?;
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

/// Draws the clay, livery, and macro sets, in flight and parked.
fn render_exterior_sets(
    h: &mut VerifyHarness,
    n43rf: &Arc<UsdAircraftAsset>,
    dir: &Path,
) -> Result<(), AppSimError> {
    let clay = Arc::new(UsdAircraftAsset::wp3d_clay()?);
    let n42rf = Arc::new(UsdAircraftAsset::wp3d_livery("n42rf")?);

    // 1. Airborne: neutral clay, 3-lighting PBR for n43rf & n42rf, and airborne macros.
    install_asset(h, Arc::clone(&clay))?;
    render_set(h, "clay", MIDDAY_SUN, CLAY_AIRBORNE_SHOTS, 0.25, dir)?;

    for (folder, asset) in [("n43rf", Arc::clone(n43rf)), ("n42rf", Arc::clone(&n42rf))] {
        install_asset(h, asset)?;
        for &regime in LIGHT_REGIMES {
            let sub = format!("{folder}/{}", regime.name);
            render_set(h, &sub, regime, PBR_AIRBORNE_SHOTS, 0.25, dir)?;
        }
    }
    render_set(h, "macros", MIDDAY_SUN, MACRO_N42RF_SHOTS, 0.05, dir)?;
    install_asset(h, Arc::clone(n43rf))?;
    render_set(h, "macros", MIDDAY_SUN, MACRO_AIRBORNE_SHOTS, 0.05, dir)?;

    // 2. Parked on gear (flaps extended for Fowler flap & gear bay macros + 3-light parked).
    prepare_parked(h, 0.75)?;
    install_asset(h, Arc::clone(n43rf))?;
    render_set(h, "macros", MIDDAY_SUN, MACRO_PARKED_SHOTS, 0.05, dir)?;
    for (folder, asset) in [("n43rf", Arc::clone(n43rf)), ("n42rf", Arc::clone(&n42rf))] {
        install_asset(h, asset)?;
        for &regime in LIGHT_REGIMES {
            let sub = format!("{folder}/{}", regime.name);
            render_set(h, &sub, regime, PBR_PARKED_SHOTS, 0.20, dir)?;
        }
    }
    Ok(())
}

#[test]
#[ignore = "writes WP-3D clay, 3-light PBR, exterior macro, and interior audit PNGs into $SIMULATE_VERIFY_OUT"]
fn render_wp3d_fidelity_audit_shots() -> Result<(), AppSimError> {
    let Some(dir) = out_dir()? else {
        return Ok(());
    };
    let mut h = VerifyHarness::new()?.ok_or_else(|| AppSimError::Screenshot {
        detail: "WP-3D fidelity audit requires an offscreen GPU".to_owned(),
    })?;
    warm_wp3d_harness(&mut h)?;

    let n43rf = UsdAircraftAsset::wp3d_shared()?;
    // The clay and N42RF models take long to load, and the interior set draws neither.
    if std::env::var("SIMULATE_AUDIT_SET").is_ok_and(|only| only.starts_with("interior")) {
        prepare_parked(&mut h, 0.75)?;
    } else {
        render_exterior_sets(&mut h, &n43rf, &dir)?;
    }

    // 3. Interior audit shots (SlotCameraRole::CockpitInterior, engines running, live dials).
    install_asset(&mut h, n43rf)?;
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Cockpit);
    render_set(&mut h, "interior", MIDDAY_SUN, INTERIOR_SHOTS, 0.02, &dir)?;
    let lit: Vec<Shot> = INTERIOR_SHOTS
        .iter()
        .filter(|s| CABIN_LIGHT_SHOTS.contains(&s.name))
        .copied()
        .collect();
    for &regime in CABIN_REGIMES {
        let sub = format!("interior_light/{}", regime.name);
        render_set(&mut h, &sub, regime, &lit, 0.02, &dir)?;
    }

    h.gpu.check_device()?;
    Ok(())
}
