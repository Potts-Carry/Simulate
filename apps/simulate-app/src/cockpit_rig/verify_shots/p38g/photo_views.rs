//! The P-38G's cockpit looked into from outside, the way Lockheed's
//! photographs look in.

use std::path::Path;

use glam::{DMat3, DQuat, DVec3};
use sim_core::ControlInputs;
use sim_scenario::{OperatorViewportMode, SimTimeScale};

mod tests;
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
    roll_deg: f64,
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
    roll_deg: 0.0,
};

impl AirframeCamera {
    fn axes(&self) -> (DVec3, DVec3, DVec3) {
        let (yaw, pitch) = (self.yaw_deg.to_radians(), self.pitch_deg.to_radians());
        let forward = DVec3::new(
            yaw.sin() * pitch.cos(),
            yaw.cos() * pitch.cos(),
            pitch.sin(),
        );
        let right = forward.cross(DVec3::Z).normalize_or(DVec3::X);
        let up = right.cross(forward);
        let (s, c) = self.roll_deg.to_radians().sin_cos();
        (right * c - up * s, up * c + right * s, forward)
    }
}

/// Fitted pinholes for the two Lockheed wing negatives. Image centre is
/// fixed. The camera looks through the open hatch with the windows lowered.
fn wing_cameras() -> [(&'static str, [u32; 2], AirframeCamera); 2] {
    [
        (
            "left",
            [600, 786],
            AirframeCamera {
                eye_m: [-0.351282, -0.223929, 0.919362],
                yaw_deg: 31.841695,
                pitch_deg: -39.802650,
                roll_deg: -7.977301,
                fov_y_deg: 2.0 * (393.0_f64 / 663.890168).atan().to_degrees(),
            },
        ),
        (
            "right",
            [580, 758],
            AirframeCamera {
                eye_m: [0.366846, -0.184012, 1.057907],
                yaw_deg: -37.209263,
                pitch_deg: -39.398598,
                roll_deg: 5.789390,
                fov_y_deg: 2.0 * (379.0_f64 / 765.126674).atan().to_degrees(),
            },
        ),
    ]
}

/// Draws the cockpit from `camera`.
fn draw_from_airframe(
    h: &mut VerifyHarness,
    camera: &AirframeCamera,
    sun_ecef: DVec3,
    out: &Path,
) -> Result<(), AppSimError> {
    let sky = SkyFrame::fixed_sun(h.flight.world().body(), sun_ecef);
    let (right, up, forward) = camera.axes();
    for _ in 0..35 {
        let state = h.flight.display_vehicle_state();
        // Model axes (x right, y forward, z up) to body FRD, then ECEF.
        let to_ecef = |v: DVec3| state.attitude * DVec3::new(v.y, v.x, -v.z);
        let mut cam = h.flight.display_camera(OperatorViewportMode::Cockpit)?;
        let origin = state.position_ecef + state.attitude * h.flight.model_origin_from_cg_frd_m();
        cam.near_m = 0.012;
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
    let [(_, _, left), _] = wing_cameras();
    draw_from_airframe(h, &left, sun, &dir.join("p38_23_over_left_sill.png"))?;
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
    draw_from_airframe(
        h,
        &left,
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
/// Preserve the measured roll and principal point by rendering at twice the scan size.
#[test]
#[ignore = "writes open-cockpit inspection views to $SIMULATE_VERIFY_OUT"]
fn render_p38_cockpit_references() -> Result<(), AppSimError> {
    let Some(dir) = std::env::var_os("SIMULATE_VERIFY_OUT").map(std::path::PathBuf::from) else {
        return Ok(());
    };
    std::fs::create_dir_all(&dir).map_err(|e| AppSimError::Screenshot {
        detail: e.to_string(),
    })?;
    for (name, size, camera) in wing_cameras() {
        let mut h = inspection_harness(size.map(|n| 2 * n))?;
        let sun = super::sun_relative_to_nose(&h, camera.eye_m[0].signum() * 2.5, 1.36);
        draw_from_airframe(
            &mut h,
            &camera,
            sun,
            &dir.join(format!("p38_from_{name}.png")),
        )?;
        h.gpu.check_device()?;
    }
    let mut h = inspection_harness([1728, 1356])?;
    let sun = super::sun_relative_to_nose(&h, 2.5, 1.35);
    save_panel_pose(&h, &dir)?;
    draw_from_airframe(&mut h, &Z4986_CAMERA, sun, &dir.join("p38_board.png"))?;
    let face = AirframeCamera {
        eye_m: [0.0, 0.455, 0.349],
        yaw_deg: 0.0,
        pitch_deg: 0.0,
        fov_y_deg: 78.0,
        roll_deg: 0.0,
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
    // Match the six handles against the two views. The adjacent dark
    // knobs are close to the idle throttles in both photographs.
    let mut state = h.flight.display_articulation();
    state.cockpit.throttle_norm = [0.0; 2];
    state.cockpit.prop_norm = [0.0; 2];
    state.cockpit.mixture_norm = [0.0; 2];
    h.rig.photo_pose = Some(state);
    Ok(h)
}

/// The static stage has no gauge mechanisms. Preserve the visible parts and
/// their poses so an offline comparison uses the same hands, cards and flags
/// as the simulator. Transforms are column-major, in aircraft axes, in metres.
fn save_panel_pose(h: &VerifyHarness, dir: &Path) -> Result<(), AppSimError> {
    use sim_maplibre::{SlotCameraRole, UsdAircraftAsset};
    let failure = |detail: String| AppSimError::Screenshot { detail };
    let asset = UsdAircraftAsset::p38g_shared().map_err(|e| failure(e.to_string()))?;
    let state = h
        .rig
        .photo_pose
        .ok_or_else(|| failure("missing inspection controls".into()))?;
    save_motion_poses(&asset, state, dir)?;
    let mut poses = std::collections::BTreeMap::new();
    let mut controls = std::collections::BTreeMap::new();
    for draw in asset.evaluate_draws(&state, SlotCameraRole::PilotEye) {
        let Some(part) = asset.parts().get(draw.part_index) else {
            return Err(failure(format!(
                "Invalid P-38G part index {}",
                draw.part_index
            )));
        };
        if part.prim_path.starts_with("/P38g/CockpitInterior/") && !part.control_joints.is_empty() {
            controls.insert(
                part.prim_path.as_str(),
                draw.part_to_aircraft.to_cols_array(),
            );
        }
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
    assert!(controls.contains_key("/P38g/CockpitInterior/ControlWheel"));
    let bytes = serde_json::to_vec(&controls).map_err(|e| failure(e.to_string()))?;
    std::fs::write(dir.join("p38_controls.json"), bytes).map_err(|e| failure(e.to_string()))?;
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
