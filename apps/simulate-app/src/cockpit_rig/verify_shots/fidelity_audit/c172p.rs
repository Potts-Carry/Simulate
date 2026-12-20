//! Close-range, macro hardware, and 3-lighting PBR audits of C172P (`d-ecjb` and `n53295`).

use std::path::Path;
use std::sync::Arc;

use glam::DVec3;
use sim_atmosphere::{WeatherPreset, WindPreset};
use sim_core::AirframeArticulation;
use sim_maplibre::{AtmosphereQuality, BuiltinAirframe, SlotCameraRole, UsdAircraftAsset};
use sim_pack::{DirectoryPackageSource, LoadedSyspack};
use sim_render::{Camera, CameraPose};
use sim_scenario::OperatorViewportMode;

use super::super::{SHOT_SIZE, poll_gpu};
use super::{
    AppSimError, FreeFlightVehicle, Shot, SpawnMode, VerifyHarness, draw_cockpit_look, draw_shot,
    out_dir, settle, shot, spawn,
};
use crate::sky_rig::SkyFrame;

/// Close-up cockpit, canopy, exterior, and macro hardware verification shots in model metres.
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
    shot(
        "macro_pitot_vent_strut",
        [-2.50, 0.14, 0.62],
        [-0.64, -0.46, -0.32],
        38.,
    ),
    shot(
        "macro_fuel_drains_flaps",
        [-1.45, -0.58, 0.59],
        [-0.85, -0.78, -0.42],
        40.,
    ),
    shot(
        "macro_cowl_belly_drains",
        [-0.02, 1.24, -0.78],
        [-0.62, 0.56, -0.26],
        42.,
    ),
    shot(
        "macro_oil_door",
        [0.29, 1.32, 0.30],
        [0.52, 0.16, 0.42],
        30.,
    ),
    shot(
        "macro_fuel_cap",
        [-1.18, 0.12, 0.75],
        [-0.60, 0.76, 0.58],
        40.,
    ),
    shot(
        "macro_trim_tab_tail",
        [0.36, -5.05, -0.18],
        [0.78, -1.05, 0.36],
        34.,
    ),
    shot(
        "macro_tail_root_livery",
        [0., -4.45, 0.15],
        [-2.10, -0.20, 0.22],
        32.,
    ),
    shot(
        "macro_tail_underside",
        [0.16, -4.95, -0.32],
        [0.82, -0.78, -0.34],
        36.,
    ),
];

/// Lighting regime specification for 3-lighting PBR material audits.
struct LightingRegime {
    name: &'static str,
    elevation_deg: f64,
    azimuth_deg: f64,
    weather: WeatherPreset,
}

/// Three real-world PBR lighting regimes: midday (~60 deg), golden hour (~14 deg), overcast shade.
const LIGHTING_REGIMES: &[LightingRegime] = &[
    LightingRegime {
        name: "midday_sun",
        elevation_deg: 60.0,
        azimuth_deg: 140.0,
        weather: WeatherPreset::Clear,
    },
    LightingRegime {
        name: "golden_hour",
        elevation_deg: 14.0,
        azimuth_deg: 115.0,
        weather: WeatherPreset::Clear,
    },
    LightingRegime {
        name: "overcast_shade",
        elevation_deg: 48.0,
        azimuth_deg: 135.0,
        weather: WeatherPreset::Overcast,
    },
];

/// Representative angles rendered across every PBR lighting regime.
const PBR_VIEWS: &[Shot] = &[
    shot("quarter", [0., -0.774, 0.121], [6.82, 6.58, -0.082], 38.),
    shot(
        "profile_starboard",
        [0., -1.73, 0.078],
        [10.8, 1.4, 0.42],
        25.,
    ),
    shot("tail_root", [0., -4.55, 0.12], [-2.85, -0.85, 0.45], 34.),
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

fn model_to_body(v: DVec3) -> DVec3 {
    DVec3::new(v.y, v.x, -v.z)
}

fn shift_shot(h: &VerifyHarness, s: &Shot) -> Shot {
    let origin = h.flight.model_origin_from_cg_frd_m();
    let shift = DVec3::new(origin.y, origin.x, -origin.z);
    Shot {
        target: (DVec3::from(s.target) + shift).to_array(),
        ..*s
    }
}

fn draw(h: &mut VerifyHarness, s: &Shot, dir: &Path) -> Result<(), AppSimError> {
    let adjusted = shift_shot(h, s);
    draw_shot(h, &adjusted, dir)
}

fn draw_with_lighting(
    h: &mut VerifyHarness,
    s: &Shot,
    regime: &LightingRegime,
    out_file: &Path,
) -> Result<(), AppSimError> {
    let adjusted = shift_shot(h, s);
    let el = regime.elevation_deg.to_radians();
    let az = regime.azimuth_deg.to_radians();
    let sun_model = DVec3::new(-az.sin() * el.cos(), -az.cos() * el.cos(), el.sin());
    let state = h.flight.display_vehicle_state();
    let sun_ecef = (state.attitude * model_to_body(sun_model)).normalize();
    let weather = regime.weather.default_conditions(WindPreset::Breeze, 0.0);
    let sky = SkyFrame::fixed_sun(h.flight.world().body(), sun_ecef)
        .with_weather(weather, AtmosphereQuality::High);
    for _ in 0..30 {
        let cur = h.flight.display_vehicle_state();
        let to_ecef = |v: DVec3| cur.attitude * model_to_body(v);
        let target = cur.position_ecef + to_ecef(DVec3::from(adjusted.target));
        let eye = target + to_ecef(DVec3::from(adjusted.eye));
        let up_model = if DVec3::from(adjusted.eye).normalize().z.abs() > 0.95 {
            DVec3::Y
        } else {
            DVec3::Z
        };
        let cam = Camera {
            pose: CameraPose::looking(eye, target - eye, to_ecef(up_model)),
            fov_y_rad: adjusted.fov_y_deg.to_radians(),
            near_m: 0.05,
        };
        h.rig.invalidate_chart();
        let _globe = h
            .rig
            .prepare_frame(&h.gpu.queue, SHOT_SIZE, &h.flight, &cam, &sky, &[])?;
        poll_gpu(&h.gpu)?;
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    let quads = h.rig.overlay_quads(h.flight.world());
    h.composite_to_png(&quads, out_file)
}

fn render_multi_lighting_pbr(h: &mut VerifyHarness, dir: &Path) -> Result<(), AppSimError> {
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Chase);
    for regime in LIGHTING_REGIMES {
        for view in PBR_VIEWS {
            let file = dir.join(format!("pbr_{}_{}.png", regime.name, view.name));
            draw_with_lighting(h, view, regime, &file)?;
        }
    }
    Ok(())
}

fn prepare_c172p_harness(h: &mut VerifyHarness) -> Result<Arc<UsdAircraftAsset>, AppSimError> {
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
    spawn(h, SpawnMode::Threshold)?;
    settle(h, 30)?;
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
    let model = candidate()?;
    let maps = h.rig.maps_mut().ok_or_else(|| AppSimError::Screenshot {
        detail: "C172P shot missing the aircraft renderer".to_owned(),
    })?;
    maps.truth_mut()
        .set_ownship_livery_asset(Arc::clone(&model))?;
    Ok(model)
}

#[test]
#[ignore = "writes C172P model, macro, and 3-lighting PBR shots into $SIMULATE_VERIFY_OUT"]
fn render_c172p_detail() -> Result<(), AppSimError> {
    let Some(dir) = out_dir()? else {
        return Ok(());
    };
    let mut h = VerifyHarness::new()?.ok_or_else(|| AppSimError::Screenshot {
        detail: "C172P detail shots require an offscreen GPU".to_owned(),
    })?;
    let model = prepare_c172p_harness(&mut h)?;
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
    render_multi_lighting_pbr(&mut h, &dir)?;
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

fn part_pose(
    asset: &UsdAircraftAsset,
    art: &AirframeArticulation,
    suffix: &str,
) -> Result<glam::DMat4, String> {
    let part_index = asset
        .parts()
        .iter()
        .position(|part| part.prim_path.ends_with(suffix))
        .ok_or_else(|| format!("missing part {suffix}"))?;
    let draw = asset
        .evaluate_draws(art, SlotCameraRole::External)
        .into_iter()
        .find(|item| item.part_index == part_index)
        .ok_or_else(|| format!("part {suffix} hidden"))?;
    Ok(draw.part_to_aircraft)
}

#[test]
fn c172p_right_elevator_trim_tab_articulates_in_elevator_frame() -> Result<(), String> {
    let package = sim_pack::builtin_c172p_package().map_err(|e| e.to_string())?;
    for tail in ["d-ecjb", "n53295"] {
        let asset =
            UsdAircraftAsset::from_syspack_livery(&package, tail).map_err(|e| e.to_string())?;
        let neutral = AirframeArticulation::default();
        let el_rest = part_pose(&asset, &neutral, "/Elevator/Surface")?;
        let tab_rest = part_pose(&asset, &neutral, "/Elevator/TrimTab/Surface")?;
        assert!(el_rest.abs_diff_eq(tab_rest, 1e-8), "{tail}: rest mismatch");
        let art = AirframeArticulation {
            elevator_rad: 0.20,
            trim_tab_rad: [0., 0.18, 0.],
            ..neutral
        };
        let el_moved = part_pose(&asset, &art, "/Elevator/Surface")?;
        let tab_moved = part_pose(&asset, &art, "/Elevator/TrimTab/Surface")?;
        assert!(
            !el_moved.abs_diff_eq(tab_moved, 1e-3),
            "{tail}: trim tab did not deflect relative to elevator"
        );
        let tab_part = asset
            .parts()
            .iter()
            .find(|p| p.prim_path.ends_with("/Elevator/TrimTab/Surface"))
            .ok_or("missing Elevator/TrimTab/Surface")?;
        let joint = tab_part
            .control_joints
            .first()
            .ok_or("missing TrimTab sim:control0 joint")?;
        assert!(
            el_moved
                .transform_point3(joint.origin)
                .abs_diff_eq(tab_moved.transform_point3(joint.origin), 1e-6),
            "{tail}: hinge line detached from elevator"
        );
        let te = joint.origin - DVec3::Y * 0.10;
        let dz = (tab_moved.transform_point3(te) - el_moved.transform_point3(te)).z;
        assert!(
            dz > 0.015,
            "{tail}: positive pitch trim should deflect tab TE up: dz={dz}"
        );
    }
    Ok(())
}
