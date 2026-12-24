//! The WP-3D's radar screens, seen square on and from the seats, by day and by night, some
//! minutes into its flight toward the reconnaissance hurricane's eye.

use std::path::PathBuf;

use glam::{DMat3, DQuat, DVec3};
use sim_geo::{LocalFrame, ecef_to_geodetic};
use sim_maplibre::{UsdAircraftAsset, UsdMeshPart};
use sim_render::{Camera, CameraPose};
use sim_scenario::{OperatorViewportMode, ScenarioProfile, SimTimeScale};

use super::super::{SHOT_SIZE, VerifyHarness};
use super::capture_camera_lit;
use crate::error::AppSimError;
use crate::gallery::save_png;
use crate::storm_pilot::StormPilot;
use crate::weather_rig::{
    PENETRATION_ALTITUDE_M, PENETRATION_COURSE_RAD, StartupVehicle, WeatherShowcaseCase,
};

const CAPTURE_PROFILE: ScenarioProfile = ScenarioProfile::CorridorNominalCruise;
/// Names of the faces the radars draw on, and how many screens show each.
const SCREENS: [(&str, usize); 2] = [("weather_radar_ppi", 3), ("doppler_tdr_console", 1)];
/// Flight before the pictures are taken, seconds: long enough for the tail radar to map the
/// wind behind the aircraft.
const FLOWN_S: u32 = 420;
/// Control steps a second.
const STEER_HZ: u32 = 10;
/// Mesh axes (right, forward, up) in body axes (forward, right, down).
const MESH_TO_FRD: DMat3 = DMat3::from_cols(DVec3::Y, DVec3::X, DVec3::new(0.0, 0.0, -1.0));

/// A screen in mesh axes.
struct Face {
    name: String,
    centre: DVec3,
    normal: DVec3,
}

fn face(part: &UsdMeshPart) -> Option<Face> {
    let screen = SCREENS
        .iter()
        .any(|(name, _)| part.prim_path.contains(name));
    if !screen || part.prim_path.contains("Glass") || part.vertices.is_empty() {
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
#[ignore = "renders the WP-3D's radar screens into $SIMULATE_VERIFY_OUT"]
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
    let mut pilot = StormPilot::new(PENETRATION_COURSE_RAD, PENETRATION_ALTITUDE_M, 108.0);
    let step_s = 1.0 / f64::from(STEER_HZ);
    for _ in 0..FLOWN_S * STEER_HZ {
        let controls = pilot.steer(&h.flight, step_s);
        h.flight
            .advance_by(step_s, controls, SimTimeScale::RealTime)?;
    }
    let asset = UsdAircraftAsset::wp3d_livery("n43rf").map_err(|e| shot_err(&e))?;
    let faces: Vec<_> = asset.parts().iter().filter_map(face).collect();
    for (name, count) in SCREENS {
        let shown = faces.iter().filter(|face| face.name.contains(name)).count();
        assert_eq!(shown, count, "{name}");
    }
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
