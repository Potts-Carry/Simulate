//! Exercise live updates without depending on wall time or connectivity.

use std::sync::mpsc::channel;

use sim_geo::UtcTime;
use sim_weather::WeatherPreset;

use super::*;
use crate::weather_rig::{StartupCliAction, WindshieldFlightInputs, parse_startup_args};

const NOW: i64 = 1_780_000_000;
const METAR: &[u8] = br#"[{
    "icaoId":"KDOV","lat":39.13,"lon":-75.47,"elev":6,"obsTime":1779999900,
    "wdir":220,"wspd":18,"wgst":25,"visib":"5","temp":12,"dewp":11,"altim":997.6,
    "wxString":"-RA","clouds":[{"cover":"BKN","base":3500},{"cover":"SCT","base":24000}],
    "rawOb":"METAR KDOV 281505Z 22018G25KT 5SM -RA BKN035 SCT240 12/11 A2946"
}]"#;

fn response(result: transport::Report) -> Receiver<transport::Report> {
    let (tx, rx) = channel();
    assert!(tx.send(result).is_ok());
    rx
}

fn observation(pos: Geodetic, now: i64) -> Receiver<transport::Report> {
    response(
        AwcMetar::nearest_from_json(METAR, &pos, now)
            .ok()
            .flatten()
            .ok_or("INVALID FIXTURE"),
    )
}

impl WeatherRig {
    /// Drives the same poll and acceptance path as the HTTP worker for screenshot tests.
    pub(crate) fn use_test_observation(&mut self, pos: &Geodetic) {
        assert!(self.toggle_live());
        self.poll_live_with(pos, NOW, observation);
        self.poll_live_with(pos, NOW, observation);
        assert!(self.live.as_ref().is_some_and(|l| l.report.is_some()));
    }
}

#[test]
fn live_metar_controls_physics_briefing_and_render_frame_until_expiry() {
    let mut rig = WeatherRig::new();
    let pos = Geodetic::from_degrees(39.13, -75.47, 10.0);
    let utc = UtcTime::from_unix_seconds(100.0);
    let field = rig.shared();
    rig.use_test_observation(&pos);
    let air = field.world().sample_air(&pos, utc).ok();
    assert!(air.is_some_and(|a| (a.wind_ned_m_s.truncate().length() - 9.26).abs() < 0.05));
    let status = rig.telemetry_status("TEST", &pos, utc, 90.0, 60.0, 1_013.25);
    assert!(status.metar.starts_with("METAR KDOV"));
    assert!((status.qnh_hpa - 997.6).abs() < 0.05);
    let high = Geodetic {
        height_m: 6_000.0,
        ..pos
    };
    let aloft = rig.telemetry_status("TEST", &high, utc, 90.0, 60.0, 1_013.25);
    assert!((aloft.qnh_hpa - status.qnh_hpa).abs() < 0.05);
    assert_eq!(status.cloud_coverage_pct, 80);
    let wx = rig.build_render_frame(
        &pos,
        utc,
        55.0,
        [0.0; 3],
        false,
        WindshieldFlightInputs::default(),
    );
    assert_eq!(wx.cloud_count, 2);
    assert!(
        wx.clouds
            .first()
            .is_some_and(|c| (c.base_m - 1_072.8).abs() < 0.1)
    );
    assert!(wx.precip_rate_mm_h > 0.0);
    assert!(wx.visibility_m <= 8_047.0);

    for t in [NOW + 310, NOW + 311] {
        rig.poll_live_with(&pos, t, |_, _| response(Err("OFFLINE")));
    }
    let cached = rig.telemetry_status("TEST", &pos, utc, 90.0, 60.0, 1_013.25);
    assert!(cached.live_status.is_some_and(|s| s.ends_with("CACHED")));
    assert_eq!(cached.metar, status.metar);
    rig.poll_live_with(&pos, NOW + 7_200, |_, _| response(Err("OFFLINE")));
    assert!(field.world().is_clear_isa);
    assert!(!rig.selected);
    let expired = rig.telemetry_status("TEST", &pos, utc, 90.0, 60.0, 1_013.25);
    assert!(
        expired
            .live_status
            .is_some_and(|s| s.ends_with("SIMULATED"))
    );
}

#[test]
fn live_request_cannot_replace_a_new_preset_or_a_restored_eyewall() {
    let mut rig = WeatherRig::new();
    let pos = Geodetic::from_degrees(39.13, -75.47, 10.0);
    let utc = UtcTime::from_unix_seconds(NOW as f64);
    let (tx, rx) = channel();
    assert!(rig.toggle_live());
    rig.poll_live_with(&pos, NOW - 60, |_, _| rx);
    rig.select_preset(WeatherPreset::HurricaneEyewall, &pos, utc);
    assert!(tx.send(Err("LATE RESULT")).is_err());
    let before = rig.shared().world();
    rig.use_test_observation(&pos);
    assert!(rig.shared().world().phenomena.is_empty());
    assert!(!rig.toggle_live());
    assert!(!rig.live_enabled());
    assert_eq!(rig.shared().world().phenomena, before.phenomena);
}

#[test]
fn live_request_is_opt_in_bounded_and_handles_the_dateline() -> Result<(), String> {
    let action = parse_startup_args(["--live-wx".to_owned(), "--sky-mode".into(), "noon".into()])?;
    assert!(
        matches!(action, StartupCliAction::Run(Some(cfg)) if cfg.live_wx && cfg.sky_mode.is_some())
    );
    let opts = ["--live-wx", "--weather-showcase", "hurricane-eye"];
    let action = parse_startup_args(opts.map(str::to_string))?;
    assert!(
        matches!(action, StartupCliAction::Run(Some(cfg)) if cfg.live_wx && cfg.showcase.is_some())
    );
    assert!(!WeatherRig::new().live_enabled());
    for lon in [-179.99, 179.99] {
        let boxes = transport::bounding_boxes(&Geodetic::from_degrees(0.0, lon, 0.0));
        assert_eq!(boxes.len(), 2);
        assert!(boxes.iter().any(|s| s.ends_with(",180.00")));
        assert!(boxes.iter().any(|s| s.contains(",-180.00,")));
    }
    Ok(())
}

#[test]
fn refresh_keeps_the_newer_report_when_a_station_cache_lags() -> Result<(), String> {
    let mut rig = WeatherRig::new();
    let pos = Geodetic::from_degrees(39.13, -75.47, 10.0);
    rig.use_test_observation(&pos);
    let original = rig.shared().world();
    let mut stale = observation(pos, NOW).recv().map_err(|e| e.to_string())??;
    stale.obs_time -= 600;
    stale.altim = Some(1025.0);
    rig.poll_live_with(&pos, NOW + 301, |_, _| response(Ok(stale)));
    rig.poll_live_with(&pos, NOW + 302, observation);
    assert!(Arc::ptr_eq(&original, &rig.shared().world()));
    assert!(
        rig.live
            .as_ref()
            .is_some_and(|l| l.label(true).ends_with("CACHED"))
    );
    Ok(())
}

#[test]
fn holding_a_station_ignores_a_refresh_already_in_flight() -> Result<(), String> {
    let mut rig = WeatherRig::new();
    let pos = Geodetic::from_degrees(39.13, -75.47, 10.0);
    rig.use_test_observation(&pos);
    let mut newer = observation(pos, NOW).recv().map_err(|e| e.to_string())??;
    newer.obs_time = NOW + 300;
    newer.altim = Some(1024.0);
    rig.poll_live_with(&pos, NOW + 301, |_, _| response(Ok(newer.clone())));
    let clock = UtcTime::from_unix_seconds(100.0);
    assert!(!rig.toggle_dynamic(clock));
    let held = rig.shared().world();
    rig.poll_live_with(&pos, NOW + 302, observation);
    assert!(Arc::ptr_eq(&held, &rig.shared().world()));
    assert!(rig.toggle_dynamic(clock));
    rig.poll_live_with(&pos, NOW + 365, |_, _| response(Ok(newer)));
    rig.poll_live_with(&pos, NOW + 366, observation);
    let wx = rig.telemetry_status("TEST", &pos, clock, 90.0, 60.0, 1_013.25);
    assert!((wx.qnh_hpa - 1024.0).abs() < 0.1);
    Ok(())
}

#[test]
fn editing_station_weather_starts_from_the_current_observation() {
    use crate::esc_menu::{Step, view::WeatherParamId};
    let mut rig = WeatherRig::new();
    let pos = Geodetic::from_degrees(39.13, -75.47, 10.0);
    let utc = UtcTime::from_unix_seconds(100.0);
    rig.select_preset(WeatherPreset::HurricaneEyewall, &pos, utc);
    rig.use_test_observation(&pos);
    rig.step_custom_param(WeatherParamId::WindSpd, Step::Next, &pos, utc);
    assert!(!rig.live_enabled());
    let wx = rig.telemetry_status("TEST", &pos, utc, 90.0, 60.0, 1_013.25);
    assert_eq!(wx.preset, WeatherPreset::Custom);
    let world = rig.shared().world();
    assert_eq!(world.sample_decks(&pos, utc).len(), 1);
    let air = world.sample_air(&pos, utc).ok();
    assert!(air.is_some_and(|a| (a.temperature_k - 285.15).abs() < 0.15));
    assert!((wx.qnh_hpa - 997.6).abs() < 0.1);
    assert_eq!(wx.cloud_coverage_pct, 80);
    assert!((wx.wind_speed_kt - 23.0).abs() < 0.2);
    assert!(wx.precip_rate_mm_h > 0.0);
}

#[test]
fn station_search_includes_all_longitudes_at_the_poles() {
    for lat in [89.6, -89.6] {
        let pos = Geodetic::from_degrees(lat, 110.0, 0.0);
        let boxes = transport::bounding_boxes(&pos);
        assert_eq!(boxes.len(), 1);
        assert!(
            boxes
                .iter()
                .any(|b| b.contains(",-180.00,") && b.ends_with(",180.00"))
        );
    }
}
