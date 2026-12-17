//! The P-38G's cockpit looked into from outside, the way Lockheed's
//! photographs look in.

use std::path::Path;

use glam::DVec3;
use sim_core::ControlInputs;
use sim_scenario::{OperatorViewportMode, SimTimeScale};

#[cfg(test)]
mod tests;
use crate::cockpit_rig::verify_shots::VerifyHarness;
use crate::error::AppSimError;

mod camera;
mod hands;
use camera::{AirframeCamera, Z4986_CAMERA, draw_from_airframe, wing_cameras};
use hands::Plate;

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
    let stage = dir.join("p38g.usda");
    let failure = |detail: String| AppSimError::Screenshot { detail };
    let source = sim_p38g::p38g_usda().map_err(|e| failure(e.to_string()))?;
    std::fs::write(&stage, source).map_err(|e| failure(format!("{} {e}", stage.display())))?;
    for (name, size, camera) in wing_cameras() {
        let mut h = inspection_harness(camera.target(size), name == "right")?;
        let state = hands::exposure(
            h.rig
                .photo_pose
                .ok_or_else(|| failure("missing wing pose".into()))?,
            Plate::Wing,
        )?;
        h.rig.photo_pose = Some(state);
        if name == "right" {
            save_control_pose(&state, &dir, "right")?;
        }
        let sun = super::sun_relative_to_nose(&h, camera.eye_m[0].signum() * 2.5, 1.36);
        camera.capture(&mut h, size, sun, &dir.join(format!("p38_from_{name}.png")))?;
        h.gpu.check_device()?;
    }
    {
        let camera = camera::LEFT_REAR;
        let size = [380, 198];
        let mut h = inspection_harness(camera.target(size), true)?;
        let sun = super::sun_relative_to_nose(&h, 2.5, 1.38);
        camera.capture(&mut h, size, sun, &dir.join("p38_left_rear.png"))?;
        h.gpu.check_device()?;
    }
    let size = [788, 619];
    let mut h = inspection_harness(Z4986_CAMERA.target(size), false)?;
    let sun = super::sun_relative_to_nose(&h, 2.5, 1.35);
    save_panel_pose(&h, &dir)?;
    let mut front = h
        .rig
        .photo_pose
        .ok_or_else(|| failure("missing inspection controls".into()))?;
    front_controls(&mut front);
    h.rig.photo_pose = Some(front);
    camera::FACES.capture(&mut h, size, sun, &dir.join("p38_instrument_faces.png"))?;
    let front = hands::exposure(front, Plate::Front)?;
    h.rig.photo_pose = Some(front);
    save_control_pose(&front, &dir, "front")?;
    Z4986_CAMERA.capture(&mut h, size, sun, &dir.join("p38_board.png"))?;
    camera::FACES.capture(&mut h, size, sun, &dir.join("p38_photographed_faces.png"))?;
    h.gpu.check_device()?;
    Ok(())
}

fn inspection_harness(size: [u32; 2], right: bool) -> Result<VerifyHarness, AppSimError> {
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
    let mut state = h.flight.display_articulation();
    wing_controls(&mut state, right);
    h.rig.photo_pose = Some(state);
    Ok(h)
}

fn wing_controls(state: &mut sim_core::AirframeArticulation, right: bool) {
    // Register to airframe datums. A running-engine mount rotation would
    // displace every saved joint relative to the unposed survey mesh.
    state.engine_vibration_rad = [0.0; 3];
    // With the cameras fixed, allow a small difference in column
    // pitch and roll between exposures. Both arcs share a centre and section.
    state.cockpit.pitch_norm = if right { -0.785 } else { -0.895 };
    state.cockpit.gear_lever_down = true;
    state.cockpit.map_light_aim_norm = 0.;
    // The wing view exposes the full length of the master paddle.
    // The two smaller levers hang straight down in all three views.
    state.cockpit.ignition = sim_core::IgnitionControls {
        magnetos: sim_core::MagnetoSwitch::Off,
        master_on: true,
    };
    state.cockpit.hatch_latch_norm = [0.; 2];
    state.cockpit.roll_norm = if right { -0.006 } else { 0.006 };
    // The opposing heel pins put the hangers about 3.34 degrees off neutral.
    state.cockpit.yaw_norm = 0.142;
    state.cockpit.trim_norm = [0.; 3];
    // The knob and lower shaft triangulate to almost the same
    // station in both exposures. The detent is inferred.
    state.cockpit.flap_selector = sim_core::FlapSelector::Closed;
    // Measure each sash against both edges of the far-side return and
    // the near bead. The right window differs by about 11 mm between
    // exposures. The left window agrees to within the width of the bead.
    state.cockpit.canopy.side_windows = [
        if right { 0.751 } else { 0.757 },
        if right { 0.605 } else { 0.630 },
    ];
    // Both white handles sit higher in the wing pair than in Z-4986.
    state.cockpit.throttle_norm = [0.0515, 0.074];
    state.cockpit.prop_norm = [0.0; 2];
    state.cockpit.mixture_norm = [0.0; 2];
}

// Z-4986 shows the column drawn back and rolled left. The upper arc
// constrains the inputs independently of the camera fit.
fn front_controls(state: &mut sim_core::AirframeArticulation) {
    state.cockpit.canopy.side_windows = [0.748, 0.599];
    state.cockpit.pitch_norm = 1.0;
    state.cockpit.roll_norm = -0.991;
    // The left heel pin is about 37 mm nearer in Z-4986. The photographs do
    // not distinguish pedal adjustment from a rudder input.
    state.cockpit.yaw_norm = 0.548;
    state.cockpit.map_light_aim_norm = 1.;
    state.cockpit.ignition = sim_core::MagnetoSwitch::Off.into();
    // The two handles project differently in Z-4986. Fig. 23 of
    // T.O. 01-75F-1 also shows the handles at unequal angles.
    state.cockpit.hatch_latch_norm = [1., 0.56];
    state.cockpit.throttle_norm = [0.; 2];
    // The crank projects below the near edge of the wheel in this view.
    state.cockpit.trim_norm = [0., 0.073, 0.];
    state.cockpit.prop_norm = [1.; 2];
    state.cockpit.mixture_norm = [1.; 2];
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
    save_instruments(&asset, &state, &dir.join("p38_instrument_pose.json"))?;
    for (plate, file) in [
        (Plate::Wing, "p38_photo_hands.json"),
        (Plate::Front, "p38_front_hands.json"),
        (Plate::Detached, "p38_board_hands.json"),
    ] {
        save_instruments(&asset, &hands::exposure(state, plate)?, &dir.join(file))?;
    }
    let mut controls = std::collections::BTreeMap::new();
    let mut canopy = std::collections::BTreeMap::new();
    for draw in asset.evaluate_draws(&state, SlotCameraRole::PilotEye) {
        let Some(part) = asset.parts().get(draw.part_index) else {
            return Err(failure(format!(
                "Invalid P-38G part index {}",
                draw.part_index
            )));
        };
        if part.prim_path.starts_with("/P38g/Canopy/") && !part.control_joints.is_empty() {
            canopy.insert(
                part.prim_path.as_str(),
                draw.part_to_aircraft.to_cols_array(),
            );
        }
        if part.prim_path.starts_with("/P38g/CockpitInterior/") && !part.control_joints.is_empty() {
            controls.insert(
                part.prim_path.as_str(),
                draw.part_to_aircraft.to_cols_array(),
            );
        }
    }
    assert!(controls.contains_key("/P38g/CockpitInterior/ControlWheel"));
    assert!(canopy.contains_key("/P38g/Canopy/SashRight/Stencil"));
    let bytes = serde_json::to_vec(&canopy).map_err(|e| failure(e.to_string()))?;
    std::fs::write(dir.join("p38_canopy.json"), bytes).map_err(|e| failure(e.to_string()))?;
    let bytes = serde_json::to_vec(&controls).map_err(|e| failure(e.to_string()))?;
    std::fs::write(dir.join("p38_controls.json"), bytes).map_err(|e| failure(e.to_string()))?;
    Ok(())
}

fn save_instruments(
    asset: &sim_maplibre::UsdAircraftAsset,
    state: &sim_core::AirframeArticulation,
    out: &Path,
) -> Result<(), AppSimError> {
    let failure = |detail| AppSimError::Screenshot { detail };
    let mut poses = std::collections::BTreeMap::new();
    for draw in asset.evaluate_draws(state, sim_maplibre::SlotCameraRole::PilotEye) {
        let part = asset
            .parts()
            .get(draw.part_index)
            .ok_or_else(|| failure("Missing dial part".into()))?;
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
    std::fs::write(out, bytes).map_err(|e| failure(e.to_string()))
}

fn save_control_pose(
    state: &sim_core::AirframeArticulation,
    dir: &Path,
    view: &str,
) -> Result<(), AppSimError> {
    use sim_maplibre::{SlotCameraRole, UsdAircraftAsset};
    let failure = |detail: String| AppSimError::Screenshot { detail };
    let asset = UsdAircraftAsset::p38g_shared().map_err(|e| failure(e.to_string()))?;
    let mut controls = std::collections::BTreeMap::new();
    for draw in asset.evaluate_draws(state, SlotCameraRole::PilotEye) {
        let part = asset
            .parts()
            .get(draw.part_index)
            .ok_or_else(|| failure("Missing cockpit part".into()))?;
        if (part.prim_path.starts_with("/P38g/CockpitInterior/")
            || part.prim_path.starts_with("/P38g/Canopy/"))
            && !part.control_joints.is_empty()
        {
            controls.insert(
                part.prim_path.as_str(),
                draw.part_to_aircraft.to_cols_array(),
            );
        }
    }
    assert!(controls.contains_key("/P38g/CockpitInterior/ControlWheel"));
    let bytes = serde_json::to_vec(&controls).map_err(|e| failure(e.to_string()))?;
    std::fs::write(dir.join(format!("p38_{view}_controls.json")), bytes)
        .map_err(|e| failure(e.to_string()))
}

/// Fixed phase isolates blade pitch. The cases are independent pose samples,
/// not a flight recording. Missing exterior draws are hidden in that pose.
fn save_motion_poses(
    asset: &sim_maplibre::UsdAircraftAsset,
    mut state: sim_core::AirframeArticulation,
    dir: &Path,
) -> Result<(), AppSimError> {
    use std::collections::BTreeMap;
    let failure = |detail: String| AppSimError::Screenshot { detail };
    state.cockpit.canopy = sim_core::CanopyOpening::default();
    state.cockpit.hatch_latch_norm = [0.; 2];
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
        let sample = super::exterior_pose(asset, &state)?;
        assert_eq!(sample.contains_key("/P38g/Gear/NoseWheel"), gear > 0.0);
        samples.insert(name, sample);
    }
    let bytes = serde_json::to_vec(&samples).map_err(|e| failure(e.to_string()))?;
    std::fs::write(dir.join("p38_motion.json"), bytes).map_err(|e| failure(e.to_string()))
}
