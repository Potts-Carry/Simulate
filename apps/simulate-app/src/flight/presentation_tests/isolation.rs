//! Only a visible, unobserved catalog eye may change its pixel budget.

use super::*;

const DT: f64 = 1.0 / 60.0;

#[test]
fn headless_and_verify_harness_clock_offers_do_not_confer_live_authority() -> TestResult {
    let mut window = Window::new()?;
    window.size = HD;
    window.rig.set_sensor_render_policy(IDLE);
    window.step(DT, false)?;
    assert_eq!(window.maps()?.truth().otw_size(), HD);
    // VerifyHarness can explicitly feed display intervals when profiling
    // the panel. That offer alone must preserve its requested resolution.
    for _ in 0..4 {
        window.rig.offer_display_refresh(DT);
        window.step(DT, false)?;
        assert_eq!(window.maps()?.truth().otw_size(), HD);
    }
    assert!(window.rig.performance().is_none());
    window.interactive(DT, true)?;
    assert_eq!(window.maps()?.truth().otw_size(), [1440, 810]);
    window.rig.offer_display_refresh(DT);
    window.step(DT, false)?;
    assert_eq!(window.maps()?.truth().otw_size(), HD);
    window.step(DT, false)?;
    assert_eq!(window.maps()?.truth().otw_size(), HD);
    Ok(())
}

#[test]
fn attaching_a_reader_or_showing_the_sensor_restores_the_baseline() -> TestResult {
    let mut window = Window::new()?;
    window.size = HD;
    // Offset the 60 Hz display from the 250 Hz plant so each second refresh
    // crosses a 30 Hz exposure after the reader has been attached.
    window.step(0.012, false)?;
    for (policy, mode) in [
        (SensorRenderPolicy::Required, OperatorViewportMode::Cockpit),
        (READER, OperatorViewportMode::HudForward),
        (IDLE, OperatorViewportMode::SensorAperture),
    ] {
        window
            .rig
            .supervisor_mut()
            .set_viewport_mode(OperatorViewportMode::HudForward);
        window.rig.set_sensor_render_policy(IDLE);
        assert!(window.interactive(DT, true)?.is_empty());
        assert_eq!(window.maps()?.truth().otw_size(), [1440, 810]);
        window.rig.set_sensor_render_policy(policy);
        window.rig.supervisor_mut().set_viewport_mode(mode);
        let events = window.interactive(DT, true)?;
        assert_eq!(window.maps()?.truth().otw_size(), HD);
        assert_eq!(window.maps()?.truth().sensor_size(), [800, 600]);
        assert_eq!(window.world_stamp()?, Some(window.flight.now()));
        assert_eq!(events.len(), 1, "{policy:?} in {mode:?}");
        assert_eq!(
            window.maps()?.last_sensor_stamp().map(|s| s.instant),
            events.last().map(|e| e.exposure_at)
        );
    }
    Ok(())
}

#[test]
fn queued_optical_work_cannot_be_dropped_when_the_reader_detaches() -> TestResult {
    let mut window = Window::new()?;
    window.rig.limit_scenery_to_30_hz();
    window.rig.set_sensor_render_policy(READER);
    window.interactive(0.025, true)?;
    window.interactive(0.025, true)?;
    let events = window.interactive(0.025, true)?;
    let pending = events.last().ok_or("missing staggered exposure")?;
    window.rig.set_sensor_render_policy(IDLE);
    assert!(!window.rig.preview_is_idle(&window.flight));
    assert!(window.interactive(0.008, true)?.is_empty());
    assert_eq!(
        window.maps()?.last_sensor_stamp().map(|s| s.instant),
        Some(pending.exposure_at)
    );
    assert!(window.rig.preview_is_idle(&window.flight));
    Ok(())
}

#[test]
fn streamed_dem_only_observes_and_explicit_limits_take_precedence() -> TestResult {
    let mut window = Window::new()?;
    window.size = HD;
    window.rig.set_sensor_render_policy(IDLE);
    for (budget, expected) in [
        (u64::MAX, HD),
        (1600 * 900, [1600, 900]),
        (960 * 540, [960, 540]),
    ] {
        window.rig.set_test_budget(true, Some(budget));
        window.rig.resume_window();
        window.interactive(DT, true)?;
        assert_eq!(window.maps()?.truth().otw_size(), expected);
    }
    window.rig.set_test_budget(false, None);
    window.rig.resume_window();
    window
        .rig
        .maps_mut()
        .ok_or("no maps")?
        .attach_test_dem_bridge();
    for _ in 0..61 {
        window.interactive(DT, true)?;
        assert_eq!(window.maps()?.truth().otw_size(), HD);
    }
    let report = window.rig.performance().ok_or("missing observation")?;
    assert!(report.drs_label().contains("OBSERVE"));
    assert_eq!(report.size, HD);
    // Let the ordinary cadence limiter engage and the observer recommend a
    // smaller budget. The rendered DEM eye must stay at its split baseline.
    for _ in 0..185 {
        window.interactive(0.04, true)?;
    }
    let report = window.rig.performance().ok_or("no streaming report")?;
    assert_eq!(report.drs_label(), "DRS OBSERVE  REC 720P");
    assert_eq!(window.maps()?.truth().otw_size(), [1440, 810]);
    assert_eq!(report.size, [1440, 810]);
    Ok(())
}

#[test]
fn relinquishing_authority_releases_the_cadence_hold_too() -> TestResult {
    let mut window = Window::new()?;
    window.size = HD;
    window.rig.set_sensor_render_policy(IDLE);
    for _ in 0..180 {
        window.interactive(0.040, true)?;
    }
    // Two good seconds let the regular eight-second probe become due,
    // but cannot recover a rung. The hold only belongs to the live eye.
    for _ in 0..120 {
        window.interactive(DT, true)?;
    }
    assert_eq!(window.maps()?.truth().otw_size(), [1280, 720]);
    window
        .rig
        .set_sensor_render_policy(SensorRenderPolicy::Required);
    window.interactive(DT, true)?;
    assert_eq!(window.maps()?.truth().otw_size(), HD);
    assert_eq!(window.world_stamp()?, Some(window.flight.now()));
    assert!(window.rig.live_performance().is_none());
    Ok(())
}

#[test]
fn measured_retention_matches_submitted_stamps_and_pauses_freeze_only_the_readout() -> TestResult {
    let mut window = Window::new()?;
    window.size = HD;
    window.rig.set_sensor_render_policy(IDLE);
    window.rig.limit_scenery_to_30_hz();
    for _ in 0..30 {
        window.interactive(DT, true)?;
    }
    let mut fresh = 0_u32;
    for _ in 0..120 {
        let before = window.world_stamp()?;
        window.interactive(DT, true)?;
        fresh += u32::from(before != window.world_stamp()?);
    }
    assert!(fresh > 0 && fresh < 120);
    let live = window.rig.live_performance().ok_or("no live report")?;
    let rates = live.rates;
    assert!((rates.display_hz - 60.0).abs() < 1e-6);
    assert!((rates.scenery_hz - 0.5 * f64::from(fresh)).abs() < 1e-6);
    assert!((rates.retained_pct - 100.0 * f64::from(120 - fresh) / 120.0).abs() < 1e-6);
    window.step(0.0, false)?;
    assert_eq!(window.rig.performance(), Some(live));
    assert!(window.rig.live_performance().is_none());
    assert_eq!(window.maps()?.truth().otw_size(), HD);
    window.size = [1152, 648];
    window.interactive(DT, true)?;
    assert_eq!(window.maps()?.truth().otw_size(), window.size);
    assert!(window.rig.performance().is_none());
    Ok(())
}

#[test]
fn scrubbed_time_and_lunar_frames_cannot_reuse_live_authority() -> TestResult {
    let mut window = Window::new()?;
    window.rig.set_sensor_render_policy(IDLE);
    window.size = HD;
    for _ in 0..6 {
        window
            .flight
            .advance_frame(0.1, ControlInputs::default(), SimTimeScale::RealTime)?;
    }
    window.interactive(DT, true)?;
    assert_eq!(window.maps()?.truth().otw_size(), [1440, 810]);
    window.flight.rewind_by_seconds(0.5)?;
    assert!(window.flight.rewind_offset_s() > 0.0);
    window.interactive(0.0, true)?;
    assert_eq!(window.maps()?.truth().otw_size(), HD);
    let stamp = window.world_stamp()?;
    window
        .flight
        .select(Some(sim_scenario::ScenarioProfile::Apollo11LunarLanding))?;
    window.interactive(DT, true)?;
    assert_eq!(window.world_stamp()?, stamp);
    assert_eq!(window.maps()?.truth().otw_size(), HD);
    assert!(window.rig.performance().is_none());
    Ok(())
}
