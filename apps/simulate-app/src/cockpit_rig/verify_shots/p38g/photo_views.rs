//! The P-38G's cockpit looked into from outside, the way Lockheed's
//! photographs look in.

use std::path::Path;

use glam::{DMat3, DQuat, DVec3};
use sim_core::ControlInputs;
use sim_scenario::{OperatorViewportMode, SimTimeScale};

use super::{CockpitLook, draw_p38_view_with_fov};
use crate::cockpit_rig::verify_shots::{VerifyHarness, poll_gpu};
use crate::error::AppSimError;
use crate::sky_rig::SkyFrame;

/// A camera placed in the aircraft's own axes (`x` right, `y` forward, `z` up
/// from the model's origin), looking `yaw_deg` right of the nose and
/// `pitch_deg` up, with a vertical field `fov_y_deg`.
struct AirframeCamera {
    eye_m: [f64; 3],
    yaw_deg: f64,
    pitch_deg: f64,
    fov_y_deg: f64,
}

/// Where the camera of Lockheed's frontal photograph Z-4986 ("P-38 #3474
/// INSTRUMENT PANEL 12-23-42") solves to on the station 126.2 frame and the
/// instrument board: over the seat, looking forward and down at the board.
/// Good to about 0.15 m fore and aft and 0.05 m in height.
const Z4986_CAMERA: AirframeCamera = AirframeCamera {
    eye_m: [0.033, -0.456, 1.146],
    yaw_deg: -3.5,
    pitch_deg: -35.9,
    fov_y_deg: 36.7,
};

/// Draws the cockpit from `camera`.
fn draw_from_airframe(
    h: &mut VerifyHarness,
    camera: &AirframeCamera,
    sun_ecef: DVec3,
    out: &Path,
) -> Result<(), AppSimError> {
    let sky = SkyFrame::fixed_sun(h.flight.world().body(), sun_ecef);
    let (yaw, pitch) = (camera.yaw_deg.to_radians(), camera.pitch_deg.to_radians());
    let forward = DVec3::new(
        yaw.sin() * pitch.cos(),
        yaw.cos() * pitch.cos(),
        pitch.sin(),
    );
    let right = forward.cross(DVec3::Z).normalize_or(DVec3::X);
    let up = right.cross(forward);
    for _ in 0..35 {
        let state = h.flight.display_vehicle_state();
        // Model axes (x right, y forward, z up) to body FRD, then ECEF.
        let to_ecef = |v: DVec3| state.attitude * DVec3::new(v.y, v.x, -v.z);
        let mut cam = h.flight.display_camera(OperatorViewportMode::Cockpit)?;
        let origin = state.position_ecef + state.attitude * h.flight.model_origin_from_cg_frd_m();
        cam.pose.position_ecef = origin + to_ecef(DVec3::from_array(camera.eye_m));
        // Camera-local axes: x right, y up, z back.
        let axes = DMat3::from_cols(to_ecef(right), to_ecef(up), to_ecef(-forward));
        cam.pose.orientation = DQuat::from_mat3(&axes).normalize();
        cam.fov_y_rad = camera.fov_y_deg.to_radians();
        let _globe = h
            .rig
            .prepare_frame(&h.gpu.queue, h.size_px, &h.flight, &cam, &sky, &[])?;
        poll_gpu(&h.gpu)?;
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let quads = h.rig.overlay_quads(h.flight.world());
    h.composite_to_png(&quads, out)
}

/// The cockpit looked into from outside, as Lockheed's photographs look in:
/// over the left sill with the canopy shut and open, then forward over the
/// seat at the board.
pub(super) fn render_p38_looks_in_from_outside(
    h: &mut VerifyHarness,
    dir: &Path,
    sun: DVec3,
) -> Result<(), AppSimError> {
    // From over the left sill looking down and right across the cockpit, the
    // way Lockheed's negative Z-4972 looks in
    // (<https://commons.wikimedia.org/wiki/File:Lockheed_P-38G_cockpit_looking_in_from_left_wing_061019-F-1234P-004.jpg>).
    // The viewpoint and field are chosen by eye; the photograph's camera is
    // not solved.
    let z4972 = CockpitLook {
        eye_m: [-0.36, 0.20, -0.30],
        yaw_deg: 30.0,
        pitch_deg: -36.0,
    };
    draw_p38_view_with_fov(
        h,
        z4972,
        Some(70.0),
        sun,
        &dir.join("p38_23_over_left_sill.png"),
    )?;
    // The same look with the canopy as the photograph has it: hatch raised,
    // both side windows wound down.
    let open = sim_core::CanopyOpening {
        hatch: 1.0,
        side_windows: [1.0; 2],
    };
    h.flight.update_system_controls(|sys| sys.canopy = open);
    h.flight
        .advance_by(0.05, ControlInputs::default(), SimTimeScale::RealTime)?;
    assert_eq!(h.flight.display_articulation().cockpit.canopy, open);
    draw_p38_view_with_fov(
        h,
        z4972,
        Some(70.0),
        sun,
        &dir.join("p38_24_over_left_sill_canopy_open.png"),
    )?;
    draw_from_airframe(
        h,
        &Z4986_CAMERA,
        sun,
        &dir.join("p38_25_over_the_seat_canopy_open.png"),
    )?;
    h.flight
        .update_system_controls(|sys| sys.canopy = sim_core::CanopyOpening::default());
    Ok(())
}

/// Inspect both sidewalls at the aspect ratio of the two Lockheed wing views.
/// These obliques approximate the photographs. Only the frontal camera is solved.
#[test]
#[ignore = "writes open-cockpit inspection views to $SIMULATE_VERIFY_OUT"]
fn render_p38_cockpit_references() -> Result<(), AppSimError> {
    let Some(dir) = std::env::var_os("SIMULATE_VERIFY_OUT").map(std::path::PathBuf::from) else {
        return Ok(());
    };
    std::fs::create_dir_all(&dir).map_err(|e| AppSimError::Screenshot {
        detail: e.to_string(),
    })?;
    let mut h = inspection_harness([1024, 1340])?;
    for (name, side) in [("left", -1.0), ("right", 1.0)] {
        let camera = AirframeCamera {
            eye_m: [side * 0.23, -0.202, 1.018],
            yaw_deg: -side * 36.0,
            pitch_deg: -59.0,
            fov_y_deg: 69.0,
        };
        let sun = super::sun_relative_to_nose(&h, side * 2.5, 1.36);
        draw_from_airframe(
            &mut h,
            &camera,
            sun,
            &dir.join(format!("p38_from_{name}.png")),
        )?;
    }
    h.gpu.check_device()?;
    drop(h);
    let mut h = inspection_harness([1728, 1340])?;
    let sun = super::sun_relative_to_nose(&h, 2.5, 1.35);
    save_panel_pose(&h, &dir)?;
    draw_from_airframe(&mut h, &Z4986_CAMERA, sun, &dir.join("p38_board.png"))?;
    let face = AirframeCamera {
        eye_m: [0.0, 0.455, 0.349],
        yaw_deg: 0.0,
        pitch_deg: 0.0,
        fov_y_deg: 78.0,
    };
    draw_from_airframe(&mut h, &face, sun, &dir.join("p38_instrument_faces.png"))?;
    h.gpu.check_device()?;
    Ok(())
}

fn inspection_harness(size: [u32; 2]) -> Result<VerifyHarness, AppSimError> {
    use crate::vehicles::FreeFlightVehicle;
    let Some(mut h) = VerifyHarness::with_size(size)? else {
        return Err(AppSimError::Screenshot {
            detail: "P-38G cockpit inspection requires a GPU".into(),
        });
    };
    h.flight.select_vehicle(FreeFlightVehicle::JsbsimP38g)?;
    h.rig.set_show_instruments(false);
    h.rig.set_show_conformal_hud(false);
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Cockpit);
    h.rig
        .supervisor_mut()
        .set_free_aerodrome(super::AerodromeId::NewarkKewr);
    if let Some(diag) = h
        .rig
        .supervisor()
        .diagram(super::AerodromeId::NewarkKewr)
        .cloned()
    {
        h.flight
            .spawn_at_aerodrome(&diag, 0, super::SpawnMode::Threshold)?;
    }
    h.flight.update_system_controls(|s| {
        s.canopy = sim_core::CanopyOpening {
            hatch: 1.0,
            side_windows: [1.0; 2],
        }
    });
    h.flight
        .advance_by(0.05, ControlInputs::default(), SimTimeScale::RealTime)?;
    let canopy = h.flight.display_articulation().cockpit.canopy;
    assert_eq!(canopy.hatch, 1.0);
    assert_eq!(canopy.side_windows, [1.0; 2]);
    Ok(h)
}

/// The static stage has no gauge mechanisms. Preserve the visible parts and
/// their poses so an offline comparison uses the same hands, cards and flags
/// as the simulator. Transforms are column-major, in aircraft axes, in metres.
fn save_panel_pose(h: &VerifyHarness, dir: &Path) -> Result<(), AppSimError> {
    use sim_maplibre::{SlotCameraRole, UsdAircraftAsset};
    let failure = |detail: String| AppSimError::Screenshot { detail };
    let asset = UsdAircraftAsset::p38g_shared().map_err(|e| failure(e.to_string()))?;
    let state = h.flight.display_articulation();
    save_motion_poses(&asset, state, dir)?;
    let mut poses = std::collections::BTreeMap::new();
    for draw in asset.evaluate_draws(&state, SlotCameraRole::PilotEye) {
        let Some(part) = asset.parts().get(draw.part_index) else {
            return Err(failure(format!(
                "Invalid P-38G part index {}",
                draw.part_index
            )));
        };
        if part
            .prim_path
            .starts_with("/P38g/CockpitInterior/Instruments/")
        {
            assert!(draw.part_to_aircraft.is_finite());
            poses.insert(
                draw.part_index,
                (&part.prim_path, draw.part_to_aircraft.to_cols_array()),
            );
        }
    }
    assert!(
        poses.len() > 27,
        "Expected the mechanisms as well as the faces"
    );
    let bytes = serde_json::to_vec(&poses).map_err(|e| failure(e.to_string()))?;
    std::fs::write(dir.join("p38_instrument_pose.json"), bytes).map_err(|e| failure(e.to_string()))
}

/// Fixed phase isolates blade pitch. The cases are independent pose samples,
/// not a flight recording. Missing exterior draws are hidden in that pose.
fn save_motion_poses(
    asset: &sim_maplibre::UsdAircraftAsset,
    mut state: sim_core::AirframeArticulation,
    dir: &Path,
) -> Result<(), AppSimError> {
    use sim_maplibre::SlotCameraRole;
    use std::collections::BTreeMap;
    let failure = |detail: String| AppSimError::Screenshot { detail };
    state.engine_vibration_rad = [0.0; 3];
    state.propeller_rpm = 0.0;
    state.propeller_right.rpm = 0.0;
    state.propeller_phase_rad = -0.46;
    state.propeller_right.phase_rad = 0.46;
    state.wheel_phase_rad = [0.0; 3];
    let mut samples = BTreeMap::new();
    for (name, gear, pitch, deflection) in [
        ("Parked", 1.0, 16.8, 0.0),
        ("Taxi", 1.0, 16.8, 0.0),
        ("Transit", 0.58, 34.0, 0.5),
        ("Folded", 0.16, 51.8, 1.0),
        ("Stowed", 0.0, 87.0, 1.0),
    ] {
        state.gear_pos_norm = gear;
        state.gear_compression_m = if name == "Taxi" {
            [0.082, 0.156, 0.182]
        } else {
            [0.0; 3]
        };
        state.nosewheel_steer_rad = if name == "Taxi" { 0.36 } else { 0.0 };
        state.propeller_blade_angle_deg = pitch;
        state.propeller_right.blade_angle_deg = pitch;
        state.flap_deg = deflection * 40.0;
        state.left_aileron_rad = deflection * 0.19;
        state.right_aileron_rad = -deflection * 0.31;
        state.elevator_rad = deflection * 0.26;
        state.rudder_rad = deflection * 0.32;
        state.trim_tab_rad = [deflection * 0.14; 3];
        let mut sample = BTreeMap::new();
        for draw in asset.evaluate_draws(&state, SlotCameraRole::External) {
            let Some(part) = asset.parts().get(draw.part_index) else {
                return Err(failure(format!(
                    "Invalid exterior draw {}",
                    draw.part_index
                )));
            };
            let path = part.prim_path.as_str();
            if [
                "/Gear/",
                "/GearDoor",
                "/Wing/",
                "/Empennage/",
                "/PropLeft/",
                "/PropRight/",
            ]
            .iter()
            .any(|key| path.contains(key))
            {
                assert!(draw.part_to_aircraft.is_finite());
                assert!(
                    sample
                        .insert(path, draw.part_to_aircraft.to_cols_array())
                        .is_none()
                );
            }
        }
        assert!(sample.contains_key("/P38g/PropRight/Blade0"));
        assert_eq!(sample.contains_key("/P38g/Gear/NoseWheel"), gear > 0.0);
        samples.insert(name, sample);
    }
    let bytes = serde_json::to_vec(&samples).map_err(|e| failure(e.to_string()))?;
    std::fs::write(dir.join("p38_motion.json"), bytes).map_err(|e| failure(e.to_string()))
}
