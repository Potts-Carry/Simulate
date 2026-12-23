//! Consecutive window frames of the outside views in flight, to judge how steadily an
//! airframe sits in a camera that flies along with it.

use std::path::PathBuf;

use sim_core::{AirframeVisibility, ControlInputs};
use sim_navigate::SkyTimeMode;
use sim_scenario::{OperatorViewportMode, SimTimeScale};
use sim_scenery::AerodromeId;
use sim_weather::WeatherPreset;

use super::super::{SHOT_SIZE, VerifyHarness, poll_gpu};
use super::SUITE_CAMERAS;
use crate::error::AppSimError;
use crate::esc_menu::SpawnMode;
use crate::gallery::save_png;
use crate::sky_rig::SkyRig;
use crate::vehicles::FreeFlightVehicle;

/// Frames drawn before the recorded ones, so streamed tiles settle.
const SETTLE_FRAMES: u32 = 60;
/// Frames recorded of each view.
const FRAMES: u32 = 48;

/// Seconds between two frames on a 60 Hz display whose frames start unevenly.
fn uneven_frame_s(n: u32) -> f64 {
    let noise = f64::from(n.wrapping_mul(7_919) % 101) / 100.0 - 0.5;
    1.0 / 60.0 + 0.005 * noise
}

#[test]
#[ignore = "writes a 1280x720 PNG sequence of each outside view into $SIMULATE_VERIFY_OUT"]
fn record_outside_views_in_flight() -> Result<(), AppSimError> {
    let Some(dir) = std::env::var_os("SIMULATE_VERIFY_OUT").map(PathBuf::from) else {
        return Ok(());
    };
    std::fs::create_dir_all(&dir).map_err(|e| AppSimError::Screenshot {
        detail: e.to_string(),
    })?;
    let Some(mut h) = VerifyHarness::new()? else {
        return Ok(());
    };
    h.rig.set_show_instruments(false);
    h.rig.set_show_conformal_hud(false);
    h.rig
        .supervisor_mut()
        .set_free_aerodrome(AerodromeId::NewarkKewr);
    h.flight.select_vehicle(FreeFlightVehicle::JsbsimC172)?;
    if let Some(diag) = h.rig.supervisor().diagram(AerodromeId::NewarkKewr).cloned() {
        h.flight
            .spawn_at_aerodrome(&diag, 0, SpawnMode::ShortFinal)?;
    }
    h.flight
        .select_weather_preset(WeatherPreset::FairWeatherCumulus);
    let cameras = h.flight.vehicle_cameras().to_vec();
    h.rig.supervisor_mut().set_vehicle_cameras(&cameras);
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Chase);
    record(&mut h, &dir, "chase_mode")?;
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::SensorAperture);
    for index in 0..SUITE_CAMERAS.saturating_add(cameras.len()) {
        h.rig.supervisor_mut().set_virtual_camera_index(index);
        let camera = h.rig.supervisor().active_virtual_camera(None);
        if camera.airframe == AirframeVisibility::External {
            record(&mut h, &dir, &camera.id)?;
        }
    }
    h.gpu.check_device()?;
    Ok(())
}

/// Flies on, drawing every frame the way the window does, and keeps the last [`FRAMES`].
fn record(h: &mut VerifyHarness, dir: &std::path::Path, view: &str) -> Result<(), AppSimError> {
    let controls = ControlInputs {
        throttle: 0.7,
        ..ControlInputs::default()
    };
    let mut sky_rig = SkyRig::new();
    sky_rig.set_mode(SkyTimeMode::Noon);
    for n in 0..SETTLE_FRAMES.saturating_add(FRAMES) {
        h.flight
            .advance_by(uneven_frame_s(n), controls, SimTimeScale::RealTime)?;
        let exposures = h.flight.drain_sensor_exposures();
        let mode = h.rig.supervisor().viewport_mode();
        let mut camera = h.flight.display_camera(mode)?;
        if mode == OperatorViewportMode::SensorAperture {
            let (body, spec) = h.rig.supervisor().active_virtual_camera_on_body(None);
            camera = h.flight.virtual_camera(body, &spec).unwrap_or(camera);
        }
        let sky = sky_rig.evaluate_for_camera(&h.flight, &camera, 0.0, false);
        let _globe = h.rig.prepare_frame(
            &h.gpu.queue,
            SHOT_SIZE,
            &h.flight,
            &camera,
            &sky,
            &exposures,
        )?;
        poll_gpu(&h.gpu)?;
        if let Some(kept) = n.checked_sub(SETTLE_FRAMES) {
            let quads = h.rig.overlay_quads(h.flight.world());
            let rgba = h.composite_rgba(&quads)?;
            save_png(&dir.join(format!("{view}_{kept:03}.png")), SHOT_SIZE, rgba)?;
        }
    }
    Ok(())
}
