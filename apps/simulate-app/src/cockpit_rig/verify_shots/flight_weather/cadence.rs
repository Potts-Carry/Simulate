//! Paced cockpit workload. The GPU completion probe excludes scanout and
//! peripheral transport. Record both the simulator clock and monotonic wall time.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{
    AppSimError, ControlInputs, OperatorViewportMode, SimTimeScale, SkyRig, VIEWS, VerifyHarness,
    View, poll_gpu, profile,
};
use crate::gallery::save_png;
use crate::host_guidance::radio::Command;
use crate::vehicles::FreeFlightVehicle;

mod results;

fn fail(reason: impl ToString) -> AppSimError {
    AppSimError::Screenshot {
        detail: reason.to_string(),
    }
}

fn frames() -> u32 {
    std::env::var("SIMULATE_PANEL_FRAMES")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(300)
        .clamp(60, 3600)
}

#[test]
fn verification_clock_alone_keeps_the_requested_eye() -> Result<(), AppSimError> {
    use crate::cockpit_rig::SensorRenderPolicy;
    use crate::map_rig::ScenerySource;
    use crate::sky_rig::SkyFrame;

    // Exercise the hardware harness where available. The same submit path
    // also runs with the validation adapter in flight::presentation_tests.
    let Some(mut h) = VerifyHarness::with_map([1920, 1080], ScenerySource::Catalog)? else {
        return Ok(());
    };
    h.flight.select_vehicle(FreeFlightVehicle::JsbsimC172)?;
    h.rig.set_test_budget(false, None);
    h.rig
        .set_sensor_render_policy(SensorRenderPolicy::OnDemand {
            optical_consumer: false,
        });
    let view = OperatorViewportMode::HudForward;
    h.rig.supervisor_mut().set_viewport_mode(view);
    let camera = h.flight.display_camera(view)?;
    let sky = SkyFrame::of_world(h.flight.world());
    let sizes = |h: &VerifyHarness| {
        h.rig
            .maps()
            .map(|m| (m.truth().otw_size(), m.truth().sensor_size()))
    };
    let baseline = sizes(&h).ok_or_else(|| fail("missing verification maps"))?;
    h.rig.offer_display_refresh(1.0 / 60.0);
    h.rig
        .prepare_frame(&h.gpu.queue, h.size_px, &h.flight, &camera, &sky, &[])?;
    poll_gpu(&h.gpu)?;
    h.gpu.check_device()?;
    assert_eq!(sizes(&h), Some(baseline));
    assert!(h.rig.live_performance().is_none());
    Ok(())
}

#[test]
#[ignore = "needs a GPU and real scenery, writes a paced presentation profile"]
fn profile_cockpit_cadence() -> Result<(), AppSimError> {
    let dir = std::env::var_os("SIMULATE_VERIFY_OUT")
        .map(PathBuf::from)
        .ok_or_else(|| fail("set SIMULATE_VERIFY_OUT for the panel profile"))?;
    std::fs::create_dir_all(&dir).map_err(fail)?;
    let mut h = VerifyHarness::with_size(profile::size_px()?)?
        .ok_or_else(|| fail("headless GPU required"))?;
    let hz = std::env::var("SIMULATE_PANEL_HZ")
        .unwrap_or_else(|_| "60".to_string())
        .parse::<u32>()
        .map_err(fail)?;
    if !matches!(hz, 60 | 90 | 120 | 144) {
        return Err(fail("SIMULATE_PANEL_HZ must be 60, 90, 120 or 144"));
    }
    let adapter = h.gpu.adapter.get_info();
    let device = format!(
        "{} {:?} {:?} {} frames at {hz} Hz\n",
        adapter.name,
        adapter.backend,
        h.size_px,
        frames()
    );
    std::fs::write(dir.join("device.txt"), device).map_err(fail)?;
    let requested =
        std::env::var("SIMULATE_VERIFY_SCENES").unwrap_or_else(|_| "swell,cumulus,eye".to_owned());
    let coupled = std::env::var("SIMULATE_PANEL_BASELINE").as_deref() == Ok("1");
    h.flight.select_vehicle(FreeFlightVehicle::JsbsimC172)?;
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Cockpit);
    h.rig.presentation.limit = true;
    for name in requested.split(',').map(str::trim) {
        let view = VIEWS
            .iter()
            .find(|v| v.name == name)
            .ok_or_else(|| fail(format!("unknown scene {name}")))?;
        view.configure(&mut h)?;
        let mut sky = SkyRig::new();
        for n in 0..60 {
            view.render(&mut h, &mut sky, n == 0)?;
        }
        if !coupled {
            check_repaint(&mut h, view, &mut sky, &dir)?;
        }
        h.rig.set_show_conformal_hud(true);
        h.rig.set_show_instruments(true);
        for _ in 0..16 {
            if !coupled {
                h.rig.offer_display_refresh(1.0 / f64::from(hz));
            }
            view.prepare(&mut h, &mut sky, false, 0.0)?;
            h.submit_flight_overlay()?;
            poll_gpu(&h.gpu)?;
        }
        if let Some(maps) = h.rig.maps() {
            let targets = format!(
                "OTW {:?} sensor {:?}\n",
                maps.truth().otw_size(),
                maps.truth().sensor_size()
            );
            std::fs::write(dir.join("targets.txt"), targets).map_err(fail)?;
        }
        profile_view(&mut h, view, &mut sky, &dir, coupled, hz)?;
    }
    h.gpu.check_device()?;
    Ok(())
}

fn look_down(h: &mut VerifyHarness, view: &View, rig: &mut SkyRig) -> Result<(), AppSimError> {
    let (mut camera, sun) = view.camera_and_sun(h)?;
    camera.pose.orientation *= glam::DQuat::from_rotation_x(-0.59);
    let mut sky = rig.evaluate_for_camera(&h.flight, &camera, 0.0, true);
    sky.environment.sun.direction_fixed = sun;
    sky.environment.sun.visible_fraction = 1.0;
    sky.bodies = None;
    h.rig.offer_display_refresh(1.0 / 60.0);
    h.rig
        .prepare_frame(&h.gpu.queue, h.size_px, &h.flight, &camera, &sky, &[])?;
    poll_gpu(&h.gpu)
}

fn check_repaint(
    h: &mut VerifyHarness,
    view: &View,
    sky: &mut SkyRig,
    dir: &Path,
) -> Result<(), AppSimError> {
    let path = |label: &str| dir.join(format!("{}-{label}.png", view.name));
    h.rig.set_show_conformal_hud(false);
    h.rig.set_show_instruments(false);
    look_down(h, view, sky)?;
    let original = h.draw_flight_overlay_rgba()?;
    h.rig.radio_command(Command::Course(85));
    h.rig.adjust_heading_bug(&h.flight, 40.0);
    look_down(h, view, sky)?;
    let retained = h.draw_flight_overlay_rgba()?;
    look_down(h, view, sky)?;
    let refreshed = h.draw_flight_overlay_rgba()?;
    // For the standard framing the top twelfth is outside the moving
    // instruments. Check the actual pixels, independently of frame stamps.
    let [w, h_px] = h.size_px;
    if w * 9 == h_px * 16 {
        let strip = (w * (h_px / 12) * 4) as usize;
        assert!(
            original
                .iter()
                .zip(&retained)
                .take(strip)
                .all(|(a, b)| a == b)
        );
        let changed = |a: &[u8], b: &[u8]| {
            a.iter()
                .zip(b)
                .filter(|(l, r)| l.abs_diff(**r) > 30)
                .count()
        };
        assert!(changed(&original, &retained) > 20, "frozen physical dials");
    }
    save_png(&path("original"), h.size_px, original)?;
    save_png(&path("retained"), h.size_px, retained)?;
    save_png(&path("refreshed"), h.size_px, refreshed)?;
    h.rig.radio_command(Command::Course(-85));
    h.rig.adjust_heading_bug(&h.flight, -40.0);
    Ok(())
}

fn controls_at(n: u32, interval: f64) -> ControlInputs {
    let t = f64::from(n) * interval;
    ControlInputs {
        throttle: 0.67,
        roll: 0.08 * (t * 3.7).cos(),
        pitch: 0.025 * (t * 2.3).sin(),
        ..Default::default()
    }
}

fn sample_inputs(h: &mut VerifyHarness, n: u32, interval: f64) -> Result<u32, AppSimError> {
    if n.is_multiple_of(15) {
        h.rig.adjust_heading_bug(&h.flight, 3.0);
        h.rig.radio_command(Command::Course(5));
    }
    step_controls(&mut h.flight, n, interval)
}

fn step_controls(
    flight: &mut crate::flight::Flight,
    n: u32,
    interval: f64,
) -> Result<u32, AppSimError> {
    let controls = controls_at(n, interval);
    flight.advance_frame(interval, controls, SimTimeScale::RealTime)?;
    let applied = flight.articulation().cockpit;
    let matches = |c: ControlInputs| applied.roll_norm == c.roll && applied.pitch_norm == c.pitch;
    if matches(controls) {
        return Ok(n);
    }
    // Inputs latch on the first plant step starting at or after the
    // timestamp. At 144 Hz only one 4 ms step may have completed, and
    // it may have started before this input. Charge the older sample.
    if interval < 2.0 / 250.0
        && let Some(prev) = n.checked_sub(1)
        && matches(controls_at(prev, interval))
    {
        return Ok(prev);
    }
    Err(fail(format!(
        "JSBSim did not apply roll and pitch at frame {n}"
    )))
}

#[test]
fn controls_latch_within_the_available_plant_steps() -> Result<(), AppSimError> {
    for hz in [60, 90, 120, 144] {
        let mut flight = crate::flight::Flight::new()?;
        flight.select_vehicle(FreeFlightVehicle::JsbsimC172)?;
        let mut previous_sample = false;
        for n in 0..hz {
            let applied = step_controls(&mut flight, n, 1.0 / f64::from(hz))?;
            if applied != n {
                assert_eq!(hz, 144);
                assert_eq!(applied.wrapping_add(1), n);
                previous_sample = true;
            }
        }
        assert_eq!(previous_sample, hz == 144);
    }
    Ok(())
}

fn display_state(h: &VerifyHarness) -> Result<(sim_core::SimInstant, f32, f32), AppSimError> {
    let (display, bug) = h
        .rig
        .avionics()
        .last_display
        .ok_or_else(|| fail("no Indicate heading bug"))?;
    assert_eq!(display, h.flight.display_instant());
    let heading = h
        .rig
        .avionics()
        .last_heading_and_course_rad()
        .ok_or_else(|| fail("no display state"))?
        .0;
    Ok((display, heading, bug))
}

fn check_sensor(
    h: &mut VerifyHarness,
    view: &View,
    sky: &mut SkyRig,
    observations: &[results::Sample],
    sensors: u64,
    coupled: bool,
) -> Result<u64, AppSimError> {
    // Complete the last delayed exposure without charging another control
    // sample or inventing an extra display frame in the timing report.
    let last = observations
        .last()
        .filter(|s| s.exposure != s.sensor)
        .and_then(|s| s.exposure);
    if let Some(t) = last
        && !coupled
    {
        h.rig.offer_display_refresh(1.0 / 60.0);
        view.prepare(h, sky, false, 0.0)?;
        poll_gpu(&h.gpu)?;
        assert_eq!(
            h.rig
                .maps()
                .and_then(|m| m.last_sensor_stamp())
                .map(|s| s.instant),
            Some(t)
        );
    }
    let sensor_count = h
        .rig
        .maps()
        .map_or(0, |m| m.sensor_frame_count())
        .wrapping_sub(sensors);
    assert_eq!(
        sensor_count,
        observations.iter().filter(|s| s.exposure.is_some()).count() as u64
    );
    Ok(sensor_count)
}

fn profile_view(
    h: &mut VerifyHarness,
    view: &View,
    sky: &mut SkyRig,
    dir: &Path,
    coupled: bool,
    hz: u32,
) -> Result<(), AppSimError> {
    let length = frames();
    let expected = length * 30 / hz;
    let interval = 1.0 / f64::from(hz);
    let mut observations = Vec::with_capacity(length as usize);
    let mut completions = results::Completions::new();
    let maps = h.rig.maps().ok_or_else(|| fail("no map for profile"))?;
    let sensors = maps.sensor_frame_count();
    let mut otw = maps.truth().last_otw_stamp().map(|s| s.instant);
    let mut sensor = sensors;
    let start = Instant::now();
    for n in 0..length {
        let due = start + Duration::from_secs_f64(f64::from(n) * interval);
        completions.wait_until(h, due, n)?;
        let input = Instant::now();
        let applied_frame = sample_inputs(h, n, interval)?;
        let physics = Instant::now();
        let exposure = h.flight.pending_exposure_at();
        if !coupled {
            h.rig.offer_display_refresh(interval);
        }
        view.prepare(h, sky, false, 0.0)?;
        h.submit_flight_overlay()?;
        let submitted = Instant::now();
        completions.record(&h.gpu.queue);
        let maps = h.rig.maps().ok_or_else(|| fail("no scene map"))?;
        let stamp = maps
            .truth()
            .last_otw_stamp()
            .ok_or_else(|| fail("no scenery stamp"))?;
        let (display, heading, bug) = display_state(h)?;
        let rendered = maps.sensor_frame_count() != sensor;
        sensor = maps.sensor_frame_count();
        observations.push(results::Sample {
            applied_frame,
            exposure,
            sensor: maps
                .last_sensor_stamp()
                .filter(|_| rendered)
                .map(|s| s.instant),
            due,
            input,
            physics,
            submitted,
            display,
            otw: stamp.instant,
            fresh: otw != Some(stamp.instant),
            bug,
            heading,
        });
        otw = Some(stamp.instant);
    }
    poll_gpu(&h.gpu)?;
    let sensor_count = check_sensor(h, view, sky, &observations, sensors, coupled)?;
    let fresh = observations.iter().filter(|s| s.fresh).count() as u32;
    let log = completions.finish(observations)?;
    let filename = dir.join(format!("{}-timing.csv", view.name));
    std::fs::write(filename, log).map_err(fail)?;

    if coupled {
        assert_eq!(fresh, length);
    } else {
        assert!(
            fresh.abs_diff(expected) <= 1,
            "scenery cadence {fresh}/{length}"
        );
    }
    assert!(
        sensor_count.abs_diff(u64::from(expected)) <= 1,
        "sensor cadence {sensor_count}/{length}"
    );
    h.draw_flight_overlay_to_png(&dir.join(format!("{}-flight.png", view.name)))
}
