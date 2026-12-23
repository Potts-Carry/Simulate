//! Exercise real submit paths with wgpu validation even on a machine without a display.

mod isolation;

use sim_core::{ControlInputs, SensorExposureEvent, SimInstant, VehicleState};
use sim_maplibre::HostGpu;
use sim_render::VectorScenePass;
use sim_scenario::{OperatorViewportMode, ScenarioProfile, SimTimeScale};

use super::{Flight, Mode, mode::FreeSpawn};
use crate::cockpit_rig::{CockpitRig, SensorRenderPolicy};
use crate::map_rig::{MapLibreRig, ScenerySource};
use crate::sky_rig::SkyFrame;
use crate::vehicles::FreeFlightVehicle;
use crate::world_surface::WorldSurfaceHandle;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
const SIZE: [u32; 2] = [640, 400];
const HD: [u32; 2] = [1920, 1080];
const TEST_PROFILE: ScenarioProfile = ScenarioProfile::CorridorNominalCruise;
const IDLE: SensorRenderPolicy = SensorRenderPolicy::OnDemand {
    optical_consumer: false,
};
const READER: SensorRenderPolicy = SensorRenderPolicy::OnDemand {
    optical_consumer: true,
};

struct Window {
    rig: CockpitRig,
    flight: Flight,
    queue: wgpu::Queue,
    size: [u32; 2],
}

impl Window {
    fn new() -> TestResult<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::NOOP,
            backend_options: wgpu::BackendOptions {
                noop: wgpu::NoopBackendOptions::enabled(),
                ..Default::default()
            },
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
        let pass = pollster::block_on(VectorScenePass::new(&device))?;
        let gpu = HostGpu {
            instance,
            adapter,
            device,
            queue: queue.clone(),
        };
        let surface = WorldSurfaceHandle::new();
        let mut rig = CockpitRig::new_with_gpu(
            gpu,
            SIZE,
            Some(ScenerySource::Catalog),
            pass,
            surface.clone(),
        )?;
        rig.supervisor_mut()
            .set_viewport_mode(OperatorViewportMode::Cockpit);
        rig.set_test_budget(false, None);
        // The HUD starts hidden. These tests cover every avionics display.
        rig.set_show_conformal_hud(true);
        let mut flight = Flight::with_surface(surface)?;
        flight.mode = Mode::free_at(
            FreeFlightVehicle::JsbsimC172,
            FreeSpawn::Delaware,
            &flight.surface,
            &flight.time_scales,
            &flight.solar,
            None,
            None,
            TEST_PROFILE.start_utc_unix_s(),
        )?;
        flight.begin_flight()?;
        Ok(Self {
            rig,
            flight,
            queue,
            size: SIZE,
        })
    }

    fn maps(&self) -> TestResult<&MapLibreRig> {
        self.rig.maps().ok_or_else(|| "missing catalog map".into())
    }

    fn world_stamp(&self) -> TestResult<Option<SimInstant>> {
        Ok(self.maps()?.truth().last_otw_stamp().map(|s| s.instant))
    }

    fn interactive(&mut self, dt: f64, adaptive: bool) -> TestResult<Vec<SensorExposureEvent>> {
        self.rig.offer_display_refresh(dt);
        self.rig.authorize_live_presentation(adaptive);
        let events = self.step(dt, false)?;
        self.rig.finish_display_refresh(true);
        Ok(events)
    }

    fn step(&mut self, dt: f64, hidden: bool) -> TestResult<Vec<SensorExposureEvent>> {
        let (controls, speed) = if self.flight.in_space() {
            (ControlInputs::default(), SimTimeScale::Warp(10_000.0))
        } else {
            (
                ControlInputs {
                    throttle: 0.71,
                    ..Default::default()
                },
                SimTimeScale::RealTime,
            )
        };
        self.flight.advance_frame(dt, controls, speed)?;
        let exposures = self.flight.drain_sensor_exposures();
        let camera = self
            .flight
            .display_camera(self.rig.supervisor().viewport_mode())?;
        let sky = SkyFrame::of_world(self.flight.world());
        if hidden {
            let display = self.rig.avionics().last_display;
            assert!(self.rig.advance_hidden(&self.flight, &camera, &sky)?);
            assert_eq!(self.rig.avionics().last_display, display);
            assert!(self.rig.avionics().hud_view().is_none());
            assert!(self.rig.avionics().pfd_view().is_none());
            assert!(self.rig.avionics().hsi_view().is_none());
        } else {
            self.rig.prepare_frame(
                &self.queue,
                self.size,
                &self.flight,
                &camera,
                &sky,
                &exposures,
            )?;
        }
        Ok(exposures)
    }

    fn orbit() -> TestResult<Self> {
        let mut window = Self::new()?;
        window.rig.set_sensor_render_policy(IDLE);
        let flight = &mut window.flight;
        flight.mode = Mode::space_at(
            &flight.surface,
            &flight.time_scales,
            &flight.solar,
            TEST_PROFILE.start_utc_unix_s(),
        )?;
        flight.begin_flight()?;
        for _ in 0..1200 {
            if flight.coasting_in_orbit() == Some(true) {
                return Ok(window);
            }
            flight.advance_frame(0.25, ControlInputs::default(), SimTimeScale::Warp(4.0))?;
            let _exposures = flight.drain_sensor_exposures();
        }
        Err("guided ascent failed".into())
    }

    fn l2_bits(&self) -> TestResult<Vec<u64>> {
        let Mode::Space(world) = &self.flight.mode else {
            return Err("spaceflight".into());
        };
        let state = world.jwst_l2_state().ok_or("JWST state")?;
        Ok(state
            .pos_rel_icrf_m
            .to_array()
            .into_iter()
            .chain(state.vel_rel_icrf_m_s.to_array())
            .chain(state.q_body_to_icrf.to_array())
            .chain(state.omega_body_rad_s.to_array())
            .chain(state.h_rw_body_nms.to_array())
            .chain([state.propellant_mass_kg])
            .map(f64::to_bits)
            .collect())
    }
}

fn state_bits(state: VehicleState) -> Vec<u64> {
    state
        .position_ecef
        .to_array()
        .into_iter()
        .chain(state.velocity_ecef.to_array())
        .chain(state.attitude.to_array())
        .chain(state.angular_rate_body.to_array())
        .map(f64::to_bits)
        .collect()
}

fn compare(a: &Window, b: &Window) {
    assert_eq!(a.flight.now(), b.flight.now());
    assert_eq!(
        state_bits(a.flight.vehicle_state()),
        state_bits(b.flight.vehicle_state())
    );
    assert_eq!(
        state_bits(a.flight.display_vehicle_state()),
        state_bits(b.flight.display_vehicle_state())
    );
    assert_eq!(
        a.flight.sensor_exposures_drained(),
        b.flight.sensor_exposures_drained()
    );
    assert_eq!(a.rig.guidance_epoch(), b.rig.guidance_epoch());
    assert_eq!(a.rig.guidance_sequence(), b.rig.guidance_sequence());
    assert_eq!(
        a.rig.avionics().last_heading_and_course_rad(),
        b.rig.avionics().last_heading_and_course_rad()
    );
}

#[test]
fn adaptive_catalog_changes_pixels_without_changing_a_single_tick_or_optical_pose() -> TestResult {
    let mut adaptive = Window::new()?;
    let mut fixed = Window::new()?;
    for window in [&mut adaptive, &mut fixed] {
        window.rig.set_sensor_render_policy(IDLE);
        window.rig.limit_scenery_to_30_hz();
        window.size = HD;
    }
    let mut previous = [1440, 810];
    // 7.6 seconds at 25 Hz, ten 250 Hz C172 steps per refresh. Exercise
    // actual map submissions and the staggered 30 Hz exposure clock.
    for _ in 0..190 {
        let before = adaptive.world_stamp()?;
        let events = adaptive.interactive(0.040, true)?;
        let reference = fixed.interactive(0.040, false)?;
        assert_eq!(events, reference);
        for (a, b) in events.iter().zip(reference) {
            assert_eq!(a.exposure_at, b.exposure_at);
            assert_eq!(state_bits(a.state), state_bits(b.state));
        }
        compare(&adaptive, &fixed);
        assert_eq!(fixed.maps()?.truth().otw_size(), [1440, 810]);
        let size = adaptive.maps()?.truth().otw_size();
        if size != previous {
            assert_ne!(before, adaptive.world_stamp()?);
            assert_eq!(adaptive.world_stamp()?, Some(adaptive.flight.now()));
            previous = size;
        }
    }
    assert_eq!(previous, [1280, 720]);
    assert_eq!(adaptive.flight.sensor_exposures_drained(), 228);
    assert_eq!(adaptive.maps()?.truth().sensor_size(), [800, 600]);
    assert_eq!(adaptive.maps()?.sensor_frame_count(), 0);
    assert_eq!(adaptive.rig.avionics().target_samples(), [Some(4); 3]);
    let report = adaptive.rig.performance().ok_or("no display telemetry")?;
    assert_eq!(report.size, previous);
    assert_eq!(report.drs_label(), "DRS AUTO 720P");
    assert!(report.optical_idle);
    // Disable between scenery refreshes. Restore the original split budget
    // on a fresh image even when the clock could otherwise retain a frame.
    assert_eq!(
        adaptive.interactive(0.016, false)?,
        fixed.interactive(0.016, false)?
    );
    assert_eq!(adaptive.maps()?.truth().otw_size(), [1440, 810]);
    assert_eq!(adaptive.world_stamp()?, Some(adaptive.flight.now()));
    compare(&adaptive, &fixed);
    Ok(())
}

#[test]
fn required_and_active_readers_render_the_same_exposures_while_idle_only_drains() -> TestResult {
    let mut required = Window::new()?;
    let mut live = Window::new()?;
    assert!(!required.rig.can_skip_presentation(&required.flight));
    assert_eq!(required.maps()?.truth().sensor_size(), [800, 600]);
    let mut expected = 0_u64;
    for policy in [READER, IDLE, READER] {
        live.rig.set_sensor_render_policy(policy);
        let before = live.maps()?.sensor_frame_count();
        for _ in 0..10 {
            let exposures = required.step(0.020, false)?;
            assert_eq!(live.step(0.020, false)?, exposures);
            compare(&required, &live);
            assert!(exposures.len() <= 1);
            if let Some(exposure) = exposures.last() {
                expected = expected.wrapping_add(1);
                let stamp = required
                    .maps()?
                    .last_sensor_stamp()
                    .ok_or("required exposure")?;
                assert_eq!(stamp.instant, exposure.exposure_at);
                if policy == READER {
                    let fresh = live.maps()?.last_sensor_stamp().ok_or("reader exposure")?;
                    assert_eq!(fresh.instant, stamp.instant);
                    assert_eq!(fresh.projection_fingerprint, stamp.projection_fingerprint);
                }
            }
            assert_eq!(required.maps()?.sensor_frame_count(), expected);
        }
        let increment = if policy == READER { 6 } else { 0 };
        assert_eq!(live.maps()?.sensor_frame_count(), before + increment);
    }
    assert_eq!(live.flight.sensor_exposures_drained(), 18);
    assert!(required.maps()?.truth().sensor_color_view().is_some());
    live.rig.set_sensor_render_policy(IDLE);
    live.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::SensorAperture);
    assert!(!live.rig.can_skip_presentation(&live.flight));
    let batch = live.step(0.1, false)?;
    assert_eq!(batch.len(), 3);
    assert_eq!(live.maps()?.sensor_frame_count(), 13);
    assert_eq!(
        live.maps()?.last_sensor_stamp().map(|s| s.instant),
        batch.last().map(|e| e.exposure_at)
    );
    // The aperture displays the isolated machine-vision camera, never the OTW
    // eye. Check the binding without a readback.
    let truth = live.maps()?.truth();
    assert_eq!(truth.otw_size(), SIZE);
    assert_eq!(truth.sensor_size(), [800, 600]);
    let layers = live.rig.overlay_quads(live.flight.world());
    let shown = layers.first().ok_or("aperture layer")?.view;
    assert!(!std::ptr::eq(shown, truth.otw_color_view().ok_or("OTW")?));
    assert!(std::ptr::eq(
        shown,
        truth.sensor_color_view().ok_or("sensor")?
    ));
    Ok(())
}

#[test]
fn hidden_catalog_flight_keeps_exact_state_without_refreshing_any_view() -> TestResult {
    let mut a = Window::new()?;
    let mut b = Window::new()?;
    a.rig.set_sensor_render_policy(IDLE);
    b.rig.set_sensor_render_policy(IDLE);
    assert_eq!(a.step(0.04, false)?, b.step(0.04, false)?);
    let first = b.world_stamp()?.ok_or("initial world")?;
    assert!(b.rig.avionics().hud_view().is_some());
    assert_eq!(b.rig.avionics().target_samples(), [Some(4); 3]);
    let published = b.rig.guidance_sequence();
    for dt in [0.05, 0.016, 0.25, 0.05, 0.017] {
        assert_eq!(a.step(dt, false)?, b.step(dt, true)?);
        compare(&a, &b);
        assert_eq!(b.world_stamp()?, Some(first));
        assert_eq!(b.maps()?.sensor_frame_count(), 0);
    }
    assert!(b.rig.guidance_sequence() > published);
    assert!(a.world_stamp()?.is_some_and(|stamp| stamp > first));
    b.rig.resume_window();
    assert!(b.world_stamp()?.is_none());
    b.rig.offer_display_refresh(0.016);
    assert_eq!(a.step(0.016, false)?, b.step(0.016, false)?);
    compare(&a, &b);
    assert_eq!(b.world_stamp()?, Some(b.flight.now()));
    assert!(b.rig.avionics().hud_view().is_some());
    Ok(())
}

#[test]
fn a_brief_occlusion_cannot_reuse_the_last_thirty_hz_world() -> TestResult {
    let mut window = Window::new()?;
    window.rig.set_sensor_render_policy(IDLE);
    window.rig.limit_scenery_to_30_hz();
    let refresh = |window: &mut Window| -> TestResult {
        window.rig.offer_display_refresh(0.016);
        window.step(0.016, false)?;
        Ok(())
    };
    refresh(&mut window)?;
    let first = window.world_stamp()?.ok_or("initial world")?;
    refresh(&mut window)?;
    assert_eq!(window.world_stamp()?, Some(first));
    // The first exposure sets the phase even with an idle preview.
    refresh(&mut window)?;
    assert_eq!(window.world_stamp()?, Some(first));
    refresh(&mut window)?;
    let second = window.flight.now();
    assert!(second > first);
    assert_eq!(window.world_stamp()?, Some(second));
    window.step(0.016, true)?;
    assert_eq!(window.world_stamp()?, Some(second));

    window.rig.resume_window();
    refresh(&mut window)?;
    let resumed = window.flight.now();
    assert!(resumed > second);
    assert_eq!(window.world_stamp()?, Some(resumed));
    refresh(&mut window)?;
    assert_eq!(window.world_stamp()?, Some(resumed));
    assert_eq!(window.maps()?.sensor_frame_count(), 0);
    Ok(())
}

#[test]
fn changing_optical_readers_preserves_the_retained_world_and_exact_exposures() -> TestResult {
    let mut window = Window::new()?;
    window.rig.set_sensor_render_policy(IDLE);
    window.rig.limit_scenery_to_30_hz();
    // Offset the 60 Hz display from the 250 Hz physics ticks. The first
    // exposure must align the scenery phase while the preview is still idle.
    window.rig.offer_display_refresh(0.012);
    window.step(0.012, false)?;
    let dt = 1.0 / 60.0;
    for (policy, count) in [(IDLE, 0), (READER, 1), (IDLE, 1), (READER, 2)] {
        window.rig.offer_display_refresh(dt);
        assert!(window.step(dt, false)?.is_empty());
        let world = window.world_stamp()?.ok_or("retained world")?;

        window.rig.set_sensor_render_policy(policy);
        window.rig.offer_display_refresh(dt);
        let exposures = window.step(dt, false)?;
        assert_eq!(exposures.len(), 1);
        assert_eq!(window.world_stamp()?, Some(world));
        assert_eq!(window.maps()?.sensor_frame_count(), count);
        if policy == READER {
            assert_eq!(
                window.maps()?.last_sensor_stamp().map(|s| s.instant),
                exposures.last().map(|e| e.exposure_at)
            );
        }
    }
    assert_eq!(window.flight.sensor_exposures_drained(), 4);
    Ok(())
}

#[test]
fn hidden_orbital_coast_advances_jwst_l2_and_both_buses_without_an_eye() -> TestResult {
    let mut a = Window::orbit()?;
    let mut b = Window::orbit()?;
    b.rig
        .maps_mut()
        .ok_or("missing map")?
        .attach_test_dem_bridge();
    let initial = b.l2_bits()?;
    let start = b.flight.now();
    a.size = HD;
    for _ in 0..6 {
        assert_eq!(a.interactive(0.25, true)?, b.step(0.25, true)?);
        assert_eq!(a.maps()?.truth().otw_size(), HD);
        compare(&a, &b);
        assert_eq!(a.l2_bits()?, b.l2_bits()?);
        assert_eq!(
            a.flight.space_jwst_l2_bus_telemetry(),
            b.flight.space_jwst_l2_bus_telemetry()
        );
        assert_eq!(
            a.flight.space_ownship_bus_telemetry(),
            b.flight.space_ownship_bus_telemetry()
        );
        assert_eq!(b.world_stamp()?, None);
        assert_eq!(b.maps()?.sensor_frame_count(), 0);
    }
    assert!(a.world_stamp()?.is_some());
    assert!(b.flight.space_jwst_l2_bus_telemetry().is_some());
    assert!(b.flight.now().duration_since(start).as_seconds() > 3600.0);
    assert_ne!(b.l2_bits()?, initial);
    Ok(())
}

#[test]
fn live_dem_requires_a_ground_frame_on_earth_but_not_on_the_moon() -> TestResult {
    let mut a = Window::new()?;
    a.rig.set_sensor_render_policy(IDLE);
    a.rig
        .maps_mut()
        .ok_or("missing map")?
        .attach_test_dem_bridge();
    let camera = a.flight.display_camera(OperatorViewportMode::Cockpit)?;
    let sky = SkyFrame::of_world(a.flight.world());
    assert!(!a.rig.advance_hidden(&a.flight, &camera, &sky)?);
    assert_eq!(
        a.rig.guidance_sequence(),
        0,
        "normal path must publish once"
    );
    let mut b = Window::new()?;
    b.rig.set_sensor_render_policy(IDLE);
    for window in [&mut a, &mut b] {
        window
            .flight
            .select(Some(sim_scenario::ScenarioProfile::Apollo11LunarLanding))?;
    }
    assert_eq!(a.step(0.05, true)?, b.step(0.05, false)?);
    compare(&a, &b);
    Ok(())
}
