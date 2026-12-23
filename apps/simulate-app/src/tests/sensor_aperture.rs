//! The machine-vision sensor has a slot of its own: its `800×600` picture steps only on
//! `30 Hz` exposures at their exact truth state, and the aperture view shows that slot and
//! never the OTW one. A camera outside the aircraft or at a seat borrows the slot for a window
//! view.

use sim_core::{AirframeVisibility, ControlInputs, SensorExposureEvent};
use sim_maplibre::HostGpu;
use sim_render::{HeadlessGpu, VectorScenePass};
use sim_scenario::{OperatorViewportMode, SimTimeScale};

use crate::cockpit_rig::CockpitRig;
use crate::error::AppSimError;
use crate::flight::Flight;
use crate::map_rig::ScenerySource;
use crate::sky_rig::SkyFrame;

const CRUISE: ControlInputs = ControlInputs {
    roll: 0.0,
    pitch: 0.0,
    yaw: 0.0,
    throttle: 0.72,
};

fn frame(
    gpu: &HeadlessGpu,
    rig: &mut CockpitRig,
    flight: &mut Flight,
    mode: OperatorViewportMode,
    elapsed_s: f64,
    size: [u32; 2],
) -> Result<Vec<SensorExposureEvent>, AppSimError> {
    rig.supervisor_mut().set_viewport_mode(mode);
    flight.advance_by(elapsed_s, CRUISE, SimTimeScale::RealTime)?;
    let exposures = flight.drain_sensor_exposures();
    let mut camera = flight.display_camera(mode)?;
    if mode == OperatorViewportMode::SensorAperture {
        let (body, spec) = rig.supervisor().active_virtual_camera_on_body(None);
        camera = flight.virtual_camera(body, &spec).unwrap_or(camera);
    }
    let sky = SkyFrame::of_world(flight.world());
    let _need_globe = rig.prepare_frame(&gpu.queue, size, flight, &camera, &sky, &exposures)?;
    Ok(exposures)
}

/// Selects the operator's first camera that sees the airframe as in `wanted`.
fn select_camera(rig: &mut CockpitRig, flight: &Flight, wanted: AirframeVisibility) {
    rig.supervisor_mut()
        .set_vehicle_cameras(flight.vehicle_cameras());
    let found = (0..20).find(|&index| {
        rig.supervisor_mut().set_virtual_camera_index(index);
        let spec = rig.supervisor().active_virtual_camera(None);
        spec.airframe == wanted
    });
    assert!(found.is_some(), "a camera with {wanted:?}");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn an_operators_view_borrows_the_sensor_slot_at_the_window_size_and_instant()
-> Result<(), AppSimError> {
    let Some((gpu, mut rig, mut flight, size)) = aperture_rig()? else {
        return Ok(());
    };
    // The window and the optical sensor have both drawn before the operator looks elsewhere.
    let cockpit = OperatorViewportMode::Cockpit;
    let _exposures = frame(&gpu, &mut rig, &mut flight, cockpit, 0.05, size)?;
    let _exposures = frame(&gpu, &mut rig, &mut flight, cockpit, 0.01, size)?;
    let last_otw = rig.maps().and_then(|m| m.truth().last_otw_stamp());
    let aperture = OperatorViewportMode::SensorAperture;
    // From outside, then from the pilot's seat.
    for (seen, elapsed_s) in [
        (AirframeVisibility::External, 0.01),
        (AirframeVisibility::External, 0.05),
        (AirframeVisibility::PilotEye, 0.005),
        (AirframeVisibility::PilotEye, 0.016),
    ] {
        select_camera(&mut rig, &flight, seen);
        let _exposures = frame(&gpu, &mut rig, &mut flight, aperture, elapsed_s, size)?;
        let maps = rig.maps().expect("maps");
        assert_eq!(maps.truth().sensor_size(), [1280, 721]);
        let stamp = maps.last_sensor_stamp().expect("drawn every frame");
        assert_eq!(stamp.instant, flight.now(), "the instant the window shows");
        assert_eq!(
            maps.truth().last_otw_stamp().map(|s| s.instant),
            last_otw.map(|s| s.instant),
            "one eye is drawn"
        );
    }
    let quads = rig.overlay_quads(flight.world());
    let shown = quads.first().expect("full-window scene");
    let sensor = rig.maps().and_then(|m| m.truth().sensor_color_view());
    assert!(std::ptr::eq(shown.view, sensor.expect("sensor")));
    let rows = shown.rect.height * 720.0;
    assert!((rows - 721.0).abs() < 1.0e-3, "pixel for pixel: {rows}");
    assert_eq!(
        (shown.rect.x, shown.rect.y, shown.rect.width),
        (0.0, 0.0, 1.0)
    );

    // Back in the cockpit the slot is the optical sensor again.
    let _exposures = frame(&gpu, &mut rig, &mut flight, cockpit, 0.05, size)?;
    let maps = rig.maps().expect("maps");
    assert_eq!(maps.truth().sensor_size(), [800, 600]);
    gpu.check_device()?;
    Ok(())
}

type ApertureRig = (HeadlessGpu, CockpitRig, Flight, [u32; 2]);

/// A flight in a `1280×720` window over the offline catalog, where there is a GPU.
fn aperture_rig() -> Result<Option<ApertureRig>, AppSimError> {
    let Ok(gpu) = pollster::block_on(HeadlessGpu::new()) else {
        return Ok(None);
    };
    let scenery = (gpu.backend != wgpu::Backend::Gl).then_some(ScenerySource::Catalog);
    let host_gpu = HostGpu {
        instance: gpu.instance.clone(),
        adapter: gpu.adapter.clone(),
        device: gpu.device.clone(),
        queue: gpu.queue.clone(),
    };
    let size = [1280_u32, 720_u32];
    let hud_pass = pollster::block_on(VectorScenePass::new(&gpu.device))?;
    let surface = crate::world_surface::WorldSurfaceHandle::new();
    let rig = CockpitRig::new_with_gpu(host_gpu, size, scenery, hud_pass, surface.clone())?;
    if rig.maps().is_none() {
        return Ok(None);
    }
    let flight = Flight::with_surface(surface)?;
    Ok(Some((gpu, rig, flight, size)))
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_aperture_shows_the_isolated_sensor_which_steps_on_exposures() -> Result<(), AppSimError> {
    let Some((gpu, mut rig, mut flight, size)) = aperture_rig()? else {
        return Ok(());
    };
    let aperture = OperatorViewportMode::SensorAperture;
    select_camera(&mut rig, &flight, AirframeVisibility::Hidden);

    // Shorter than one sensor period: the window draws, the sensor does not.
    let none = frame(&gpu, &mut rig, &mut flight, aperture, 0.01, size)?;
    assert!(none.is_empty());
    let maps = rig.maps().expect("maps");
    assert_eq!(maps.sensor_frame_count(), 0);
    assert!(maps.last_sensor_stamp().is_none());
    assert_eq!(
        maps.truth().otw_size(),
        size,
        "the window slot is full resolution"
    );
    let quads = rig.overlay_quads(flight.world());
    let shown = quads.first().expect("full-window scene");
    let truth = rig.maps().map(|m| m.truth()).expect("maps");
    let sensor = truth.sensor_color_view().expect("sensor");
    assert!(
        std::ptr::eq(shown.view, sensor),
        "the aperture shows the isolated sensor and never the OTW slot"
    );
    assert_eq!(truth.sensor_size(), [800, 600]);
    let shown_aspect = shown.rect.width * 1280.0 / (shown.rect.height * 720.0);
    assert!((shown_aspect - 800.0 / 600.0).abs() < 1.0e-3, "undistorted");

    // Crossing a sensor instant steps the sensor at that exposure's exact truth.
    let one = frame(&gpu, &mut rig, &mut flight, aperture, 0.05, size)?;
    assert_eq!(one.len(), 1);
    let exposure = one.first().expect("exposure");
    let maps = rig.maps().expect("maps");
    assert_eq!(maps.sensor_frame_count(), 1);
    let stamp = maps.last_sensor_stamp().expect("sensor stamp");
    assert_eq!(stamp.instant, exposure.exposure_at);
    assert_ne!(
        exposure.exposure_at,
        flight.now(),
        "not the display instant"
    );
    assert_ne!(exposure.state, flight.display_vehicle_state());

    // The sensor keeps its rate while the operator looks out the cockpit or at the chart.
    for mode in [
        OperatorViewportMode::Cockpit,
        OperatorViewportMode::ChartMap,
    ] {
        let before = rig.maps().map_or(0, |m| m.sensor_frame_count());
        let exposures = frame(&gpu, &mut rig, &mut flight, mode, 0.1, size)?;
        assert!(!exposures.is_empty(), "{mode:?}");
        let maps = rig.maps().expect("maps");
        assert_eq!(maps.sensor_frame_count(), before + 1, "{mode:?}");
        let newest = exposures.last().expect("newest");
        assert_eq!(
            maps.last_sensor_stamp().map(|s| s.instant),
            Some(newest.exposure_at),
            "{mode:?}"
        );
    }
    gpu.check_device()?;
    Ok(())
}
