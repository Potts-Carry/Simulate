//! GPU render runner for WP-3D Orion photograph matching: renders each photo's solved
//! camera pose in the matching classic NOAA livery (`n43rf` / `n42rf`), gear/prop state,
//! and sun angle, writing `*_pair.png`, `*_overlay.png`, `*_diff.png`, `*_model.png`,
//! and `solutions.json` into `$SIMULATE_VERIFY_OUT`.

use std::path::PathBuf;
use std::sync::Arc;

use glam::{DMat3, DQuat, DVec3};
use sim_core::ControlInputs;
use sim_geo::{LocalFrame, ecef_to_geodetic};
use sim_maplibre::UsdAircraftAsset;
use sim_render::{Camera, CameraPose};
use sim_scenario::{OperatorViewportMode, SimTimeScale};
use sim_scenery::{AerodromeId, OsmAerodromeDiagram};

use super::super::photomatch::PinholePose;
use super::super::vehicle_views::capture_camera_lit;
use super::super::{SHOT_SIZE, VerifyHarness};
use super::compose::{Framing, out_path, write_comparisons};
use super::landmarks::wp3d_landmarks;
use super::{PhotoCategory, Wp3dMatch, match_wp3d_photo, wp3d_photos};
use crate::error::AppSimError;
use crate::esc_menu::SpawnMode;
use crate::flight::Flight;
use crate::sky_rig::SkyFrame;
use crate::vehicles::FreeFlightVehicle;

const DEFAULT_SUN_DEG: (f64, f64) = (-35.0, 52.0);
const PHOTO_SHUTTER_S: f64 = 1.0 / 500.0;
const GEAR_SETTLE_STEPS: usize = 160;
/// Longest time given to the propellers to run down after the fuel is cut, in steps of `0.05 s`.
const RUN_DOWN_STEPS: usize = 4_800;
/// Airport of the parked photographs: flat ground, where no terrain stands before the camera.
const PARKED_AIRPORT: &str = "KEDW";
const MIN_EYE_ABOVE_WHEELS_M: f64 = 0.25;

const MESH_TO_FRD: DMat3 = DMat3::from_cols(
    DVec3::new(0.0, 1.0, 0.0),
    DVec3::new(1.0, 0.0, 0.0),
    DVec3::new(0.0, 0.0, -1.0),
);
const OPTICAL_TO_RENDER: DMat3 = DMat3::from_diagonal(DVec3::new(1.0, -1.0, -1.0));

fn shot_err(e: &dyn std::fmt::Display) -> AppSimError {
    AppSimError::Screenshot {
        detail: e.to_string(),
    }
}

#[test]
#[ignore = "renders WP-3D from each resected photo camera; needs $SIMULATE_PHOTOMATCH_DIR and $SIMULATE_VERIFY_OUT"]
fn render_wp3d_photo_matches() -> Result<(), AppSimError> {
    let (Some(out), Some(images)) = (
        std::env::var_os("SIMULATE_VERIFY_OUT").map(PathBuf::from),
        std::env::var_os("SIMULATE_PHOTOMATCH_DIR").map(PathBuf::from),
    ) else {
        return Ok(());
    };
    std::fs::create_dir_all(&out).map_err(|e| shot_err(&e))?;
    let Some(mut h) = VerifyHarness::new()? else {
        return Ok(());
    };
    h.rig.set_show_instruments(false);
    h.rig.set_show_conformal_hud(false);
    h.rig
        .supervisor_mut()
        .set_free_aerodrome(AerodromeId::NewarkKewr);
    h.flight.select_vehicle(FreeFlightVehicle::JsbsimWp3d)?;
    draw_first_frame(&mut h)?;

    let mut liveries: Vec<(&'static str, Arc<UsdAircraftAsset>)> = Vec::new();
    let mut summary = Vec::new();
    for photo in wp3d_photos() {
        let Some(matched) = match_wp3d_photo(&photo) else {
            continue;
        };
        let Ok(image) = image::open(images.join(&photo.file)) else {
            continue;
        };
        // A run that was stopped goes on from here; a picture cut short does not open.
        let drawn = |kind| image::open(out_path(&out, &photo.id, kind)).is_ok();
        if drawn("pair") && drawn("overlay") {
            summary.push(solution_json(&matched, stands_parked(&matched)));
            continue;
        }
        let livery_asset = livery_for(&mut liveries, photo.livery_id)?;
        let parked = pose_wp3d(&mut h, &matched)?;
        let framing = Framing::new(&matched.solved.pose, photo.size_px, SHOT_SIZE);
        let (shown, hidden) = capture_pair(&mut h, &matched, &framing, livery_asset)?;
        write_comparisons(
            &out,
            &matched,
            &framing,
            &image.to_rgb8(),
            &shown,
            hidden.as_deref(),
        )?;
        summary.push(solution_json(&matched, parked));
    }
    let doc = serde_json::to_string_pretty(&summary).map_err(|e| shot_err(&e))?;
    std::fs::write(out.join("solutions.json"), doc).map_err(|e| shot_err(&e))?;
    h.gpu.check_device()?;
    Ok(())
}

/// The aircraft in the colours of `id`, built when a photograph first needs them: a build takes
/// minutes while the light tables do not fit the mesh.
fn livery_for(
    built: &mut Vec<(&'static str, Arc<UsdAircraftAsset>)>,
    id: &'static str,
) -> Result<Arc<UsdAircraftAsset>, AppSimError> {
    if let Some((_, asset)) = built.iter().find(|(known, _)| *known == id) {
        return Ok(Arc::clone(asset));
    }
    let asset = Arc::new(UsdAircraftAsset::wp3d_livery(id).map_err(|e| shot_err(&e))?);
    built.push((id, Arc::clone(&asset)));
    Ok(asset)
}

/// Draws one frame, which switches the renderer to the WP-3D. The switch drops any livery that
/// was set before it.
fn draw_first_frame(h: &mut VerifyHarness) -> Result<(), AppSimError> {
    let camera = h.flight.display_camera(OperatorViewportMode::Chase)?;
    let world = h.flight.world();
    let sky = SkyFrame::fixed_sun(world.body(), world.sun_direction_ecef());
    h.rig
        .prepare_frame(&h.gpu.queue, SHOT_SIZE, &h.flight, &camera, &sky, &[])?;
    Ok(())
}

fn capture_pair(
    h: &mut VerifyHarness,
    matched: &Wp3dMatch,
    framing: &Framing,
    livery_asset: Arc<UsdAircraftAsset>,
) -> Result<(Vec<u8>, Option<Vec<u8>>), AppSimError> {
    let is_exterior = matched.photo.category == PhotoCategory::Exterior;
    let main_mode = if is_exterior {
        OperatorViewportMode::Chase
    } else {
        OperatorViewportMode::Cockpit
    };
    let near_m = if is_exterior { 0.3 } else { 0.04 };
    let shown = capture_one(
        h,
        matched,
        framing,
        main_mode,
        near_m,
        Arc::clone(&livery_asset),
    )?;
    let hidden = if is_exterior {
        Some(capture_one(
            h,
            matched,
            framing,
            OperatorViewportMode::SensorAperture,
            near_m,
            livery_asset,
        )?)
    } else {
        None
    };
    Ok((shown, hidden))
}

fn capture_one(
    h: &mut VerifyHarness,
    matched: &Wp3dMatch,
    framing: &Framing,
    mode: OperatorViewportMode,
    near_m: f64,
    livery_asset: Arc<UsdAircraftAsset>,
) -> Result<Vec<u8>, AppSimError> {
    h.rig.supervisor_mut().set_viewport_mode(mode);
    h.rig.supervisor_mut().set_virtual_camera_index(0);
    let pose = matched.solved.pose;
    let fov_y_rad = framing.render_fov_y_rad;
    let camera = |h: &VerifyHarness| Some(photo_camera(h, &pose, fov_y_rad, near_m));
    let sun = photo_sun(h, &pose, matched.photo.sun_deg.unwrap_or(DEFAULT_SUN_DEG));
    let maps = h.rig.maps_mut().ok_or_else(|| AppSimError::Screenshot {
        detail: "WP-3D photo match is missing its aircraft renderer".to_owned(),
    })?;
    maps.set_camera_shutter_s(PHOTO_SHUTTER_S);
    maps.truth_mut().set_ownship_livery_asset(livery_asset)?;
    capture_camera_lit(h, camera, sun)
}

/// Whether the photograph shows the aircraft standing on its wheels.
fn stands_parked(matched: &Wp3dMatch) -> bool {
    matched.photo.category == PhotoCategory::Exterior
        && !matched.photo.airborne
        && eye_above_wheels_m(&matched.solved.pose).is_some_and(|m| m >= MIN_EYE_ABOVE_WHEELS_M)
}

fn pose_wp3d(h: &mut VerifyHarness, matched: &Wp3dMatch) -> Result<bool, AppSimError> {
    let photo = &matched.photo;
    let parked = stands_parked(matched);
    let mode = if parked {
        SpawnMode::Threshold
    } else {
        SpawnMode::ShortFinal
    };
    if parked {
        let (index, record) = sim_scenery::builtin_airport_database()
            .by_code(PARKED_AIRPORT)
            .ok_or_else(|| shot_err(&PARKED_AIRPORT))?;
        h.rig.supervisor_mut().set_free_airport(index, 0);
        h.flight.spawn_at_airport_record(record, 0, mode)?;
    } else if let Some(diag) = h.rig.supervisor().diagram(AerodromeId::NewarkKewr).cloned() {
        h.flight.spawn_at_aerodrome(&diag, 0, mode)?;
    }
    h.flight.select_livery("wp3d", photo.livery_id)?;
    let (gear_down, stopped) = (photo.gear_down, !photo.airborne);
    h.flight.update_system_controls(|sys| {
        sys.gear_down = gear_down;
        sys.prop_feather = [false; 2];
        sys.prop_feather_extra = [false; 2];
        // The turboprops stop on the fuel cutoff; they have no mixture.
        sys.fuel_cutoff = parked;
        sys.wheel_brake_norm = f64::from(u8::from(parked));
    });
    let throttle = if stopped { 0.0 } else { 0.78 };
    for _ in 0..GEAR_SETTLE_STEPS {
        h.flight.advance_by(
            0.05,
            ControlInputs {
                throttle,
                ..ControlInputs::default()
            },
            SimTimeScale::RealTime,
        )?;
    }
    if parked {
        run_propellers_down(&mut h.flight)?;
    }
    Ok(parked)
}

fn eye_above_wheels_m(pose: &PinholePose) -> Option<f64> {
    let marks = wp3d_landmarks(true);
    let wheel = |id: &str| marks.iter().find(|(m, _)| *m == id).map(|(_, p)| *p);
    let (left, right, nose) = (wheel("wheel_l")?, wheel("wheel_r")?, wheel("nose_wheel")?);
    let up = (right - left).cross(nose - left).try_normalize()?;
    let up = if up.z < 0.0 { -up } else { up };
    Some((pose.eye - left).dot(up))
}

fn photo_camera(h: &VerifyHarness, pose: &PinholePose, fov_y_rad: f64, near_m: f64) -> Camera {
    let state = h.flight.display_vehicle_state();
    let attitude = DMat3::from_quat(state.attitude);
    let origin = state.position_ecef + attitude * h.flight.model_origin_from_cg_frd_m();
    let mesh_to_ecef = attitude * MESH_TO_FRD;
    let optical_to_mesh = DMat3::from_quat(pose.mesh_to_optical).transpose();
    let render_to_ecef = mesh_to_ecef * optical_to_mesh * OPTICAL_TO_RENDER;
    Camera {
        pose: CameraPose {
            position_ecef: origin + mesh_to_ecef * pose.eye,
            orientation: DQuat::from_mat3(&render_to_ecef).normalize(),
        },
        fov_y_rad,
        near_m,
    }
}

fn photo_sun(h: &VerifyHarness, pose: &PinholePose, (az_deg, el_deg): (f64, f64)) -> DVec3 {
    let state = h.flight.display_vehicle_state();
    let up = LocalFrame::at(&ecef_to_geodetic(state.position_ecef)).up();
    let view_mesh = pose.mesh_to_optical.inverse() * DVec3::Z;
    let view = DMat3::from_quat(state.attitude) * MESH_TO_FRD * view_mesh;
    let forward = (view - up * view.dot(up)).normalize_or(up.any_orthonormal_vector());
    let right = forward.cross(up);
    let (az, el) = (az_deg.to_radians(), el_deg.to_radians());
    let horizontal = -forward * az.cos() + right * az.sin();
    (horizontal * el.cos() + up * el.sin()).normalize_or(up)
}

fn solution_json(m: &Wp3dMatch, parked: bool) -> serde_json::Value {
    let pose = m.solved.pose;
    let diag = m.photo.size_px[0].hypot(m.photo.size_px[1]);
    let round = |v: f64, places: f64| (v * places).round() / places;
    let residuals: serde_json::Map<String, serde_json::Value> = m
        .used
        .iter()
        .zip(&m.solved.residual_px)
        .map(|((id, _, _), r)| (id.clone(), serde_json::json!(round(*r, 10.0))))
        .collect();
    serde_json::json!({
        "id": m.photo.id,
        "livery": m.photo.livery_id,
        "parked": parked,
        "airborne": m.photo.airborne,
        "gear_down": m.photo.gear_down,
        "range_m": round(pose.eye.length(), 10.0),
        "focal_px": pose.focal_px.round(),
        "fov_y_deg": round(pose.fov_y_rad(m.photo.size_px[1]).to_degrees(), 10.0),
        "rms_px": round(m.solved.rms_px, 10.0),
        "rms_diag_pct": round(100.0 * m.solved.rms_px / diag, 100.0),
        "holdout_rms_px": m.holdout_rms_px.map(|r| round(r, 10.0)),
        "holdout_diag_pct": m.holdout_rms_px.map(|r| round(100.0 * r / diag, 100.0)),
        "holdout_count": m.holdout_count,
        "residual_px": residuals,
    })
}

fn propellers_turning(flight: &Flight) -> bool {
    let art = flight.articulation();
    (0..4).any(|engine| art.propeller_shaft(engine).rpm.abs() > 1.0)
}

/// Waits until all four propellers stand still, as in the photographs of the parked aircraft.
fn run_propellers_down(flight: &mut Flight) -> Result<(), AppSimError> {
    for _ in 0..RUN_DOWN_STEPS {
        if !propellers_turning(flight) {
            return Ok(());
        }
        flight.advance_by(0.05, ControlInputs::default(), SimTimeScale::RealTime)?;
    }
    Err(AppSimError::Screenshot {
        detail: "the WP-3D propellers did not stop after the fuel was cut".to_owned(),
    })
}

#[test]
fn wp3d_photomatch_parked_propellers_stop() -> Result<(), Box<dyn std::error::Error>> {
    let mut flight = Flight::new()?;
    flight.select_vehicle(FreeFlightVehicle::JsbsimWp3d)?;
    let diagram = OsmAerodromeDiagram::builtin(AerodromeId::NewarkKewr)?;
    flight.spawn_at_aerodrome(&diagram, 0, SpawnMode::Threshold)?;
    assert!(propellers_turning(&flight), "the engines start running");
    flight.update_system_controls(|sys| {
        sys.gear_down = true;
        sys.fuel_cutoff = true;
        sys.wheel_brake_norm = 1.0;
    });
    Ok(run_propellers_down(&mut flight)?)
}
