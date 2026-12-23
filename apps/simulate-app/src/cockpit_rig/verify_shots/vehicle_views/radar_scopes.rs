//! The WP-3D's three weather radar scopes, seen square on and from the seats, by day and
//! by night, with the reconnaissance hurricane ahead.

use std::path::PathBuf;

use glam::{DMat3, DQuat, DVec3};
use sim_geo::{LocalFrame, ecef_to_geodetic};
use sim_maplibre::{UsdAircraftAsset, UsdMeshPart};
use sim_render::{Camera, CameraPose};
use sim_scenario::{OperatorViewportMode, ScenarioProfile};

use super::super::{SHOT_SIZE, VerifyHarness};
use super::capture_camera_lit;
use crate::error::AppSimError;
use crate::gallery::save_png;
use crate::weather_rig::{StartupVehicle, WeatherShowcaseCase};

const CAPTURE_PROFILE: ScenarioProfile = ScenarioProfile::CorridorNominalCruise;
/// Mesh axes (right, forward, up) in body axes (forward, right, down).
const MESH_TO_FRD: DMat3 = DMat3::from_cols(DVec3::Y, DVec3::X, DVec3::new(0.0, 0.0, -1.0));

/// A scope face in mesh axes.
struct Face {
    name: String,
    centre: DVec3,
    normal: DVec3,
}

fn face(part: &UsdMeshPart) -> Option<Face> {
    let scope = part.prim_path.contains("weather_radar_ppi");
    if !scope || part.prim_path.contains("Glass") || part.vertices.is_empty() {
        return None;
    }
    let count = part.vertices.len() as f64;
    let (mut centre, mut normal) = (DVec3::ZERO, DVec3::ZERO);
    for vertex in &part.vertices {
        let at = DVec3::from_array(vertex.position.map(f64::from));
        let n = DVec3::from_array(vertex.normal.map(f64::from));
        centre += part.rest_to_aircraft.transform_point3(at) / count;
        normal += part.rest_to_aircraft.transform_vector3(n);
    }
    Some(Face {
        name: part.prim_path.trim_start_matches('/').replace('/', "-"),
        centre,
        normal: normal.normalize(),
    })
}

/// `metres` out from `face` and `raised` above it, looking back at its middle.
fn looking_at(h: &VerifyHarness, face: &Face, metres: f64, raised: f64) -> Camera {
    let state = h.flight.display_vehicle_state();
    let attitude = DMat3::from_quat(state.attitude);
    let to_ecef = attitude * MESH_TO_FRD;
    let eye = face.centre + face.normal * metres + DVec3::Z * raised;
    let back = (eye - face.centre).normalize();
    let right = DVec3::Z.cross(back).normalize();
    let axes = DMat3::from_cols(right, back.cross(right), back);
    let origin = state.position_ecef + attitude * h.flight.model_origin_from_cg_frd_m();
    Camera {
        pose: CameraPose {
            position_ecef: origin + to_ecef * eye,
            orientation: DQuat::from_mat3(&(to_ecef * axes)).normalize(),
        },
        fov_y_rad: 40_f64.to_radians(),
        near_m: 0.04,
    }
}

#[test]
#[ignore = "renders the WP-3D's radar scopes into $SIMULATE_VERIFY_OUT"]
fn render_radar_scopes() -> Result<(), AppSimError> {
    let Some(out) = std::env::var_os("SIMULATE_VERIFY_OUT").map(PathBuf::from) else {
        return Ok(());
    };
    let shot_err = |e: &dyn std::fmt::Display| AppSimError::Screenshot {
        detail: e.to_string(),
    };
    std::fs::create_dir_all(&out).map_err(|e| shot_err(&e))?;
    let Some(mut h) = VerifyHarness::new()? else {
        return Ok(());
    };
    h.rig.set_show_instruments(false);
    h.rig.set_show_conformal_hud(false);
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Cockpit);
    let mut cfg = WeatherShowcaseCase::HurricanePenetration.config();
    cfg.vehicle = Some(StartupVehicle::Wp3d);
    h.flight
        .apply_startup_weather_at(&cfg, CAPTURE_PROFILE.start_utc_unix_s())?;
    h.flight.fill_radar_scope()?;
    let asset = UsdAircraftAsset::wp3d_livery("n43rf").map_err(|e| shot_err(&e))?;
    let faces: Vec<_> = asset.parts().iter().filter_map(face).collect();
    assert_eq!(faces.len(), 3);
    let position = h.flight.display_vehicle_state().position_ecef;
    let up = LocalFrame::at(&ecef_to_geodetic(position)).up();
    let slant = (up + up.any_orthonormal_vector() * 0.6).normalize();
    for (light, sun) in [("day", slant), ("night", -up)] {
        for face in &faces {
            for (view, metres, raised) in [("near", 0.36, 0.0), ("seat", 1.0, 0.25)] {
                let camera = |h: &VerifyHarness| Some(looking_at(h, face, metres, raised));
                let rgba = capture_camera_lit(&mut h, camera, sun)?;
                let path = out.join(format!("{}-{view}-{light}.png", face.name));
                save_png(&path, SHOT_SIZE, rgba)?;
            }
        }
    }
    h.gpu.check_device()?;
    Ok(())
}
