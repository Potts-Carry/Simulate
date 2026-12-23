//! Matched chase views for checking cloud silhouettes, shadows, coastlines and sun glitter.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use glam::DVec3;
use sim_geo::{Geodetic, LocalFrame, ecef_to_geodetic};
use sim_render::{Camera, CameraPose};
use sim_scenario::{OperatorViewportMode, ScenarioProfile};
use sim_weather::WeatherPreset;

mod cadence;
mod profile;
mod scenes;
mod transit;

use super::{ControlInputs, SimTimeScale, VerifyHarness, poll_gpu, size};
use crate::error::AppSimError;
use crate::sky_rig::SkyRig;
use crate::weather_rig::{StartupSpawnOverride, StartupWeatherConfig, WeatherShowcaseCase};
use scenes::VIEWS;

// Keep the same synoptic and lightning phase in every offline capture.
const CAPTURE_PROFILE: ScenarioProfile = ScenarioProfile::CorridorNominalCruise;

struct View {
    name: &'static str,
    location: [f64; 3],
    heading_deg: f64,
    depression_deg: f64,
    sun_deg: [f64; 2],
    weather: WeatherPreset,
}

#[test]
#[ignore = "requires a GPU and real scenery, writes PNGs to SIMULATE_VERIFY_OUT"]
fn render_flight_weather_scenes() -> Result<(), AppSimError> {
    #[cfg(debug_assertions)]
    let _guard = tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .with_test_writer()
            .with_ansi(false)
            .with_env_filter("simulate_app::cockpit_rig::verify_shots=info")
            .finish(),
    );
    let Some(dir) = std::env::var_os("SIMULATE_VERIFY_OUT").map(PathBuf::from) else {
        return Ok(());
    };
    std::fs::create_dir_all(&dir).map_err(|err| AppSimError::Screenshot {
        detail: err.to_string(),
    })?;
    let mut h =
        VerifyHarness::with_size(size::size_px()?)?.ok_or_else(|| AppSimError::Screenshot {
            detail: "flight weather audit requires a headless GPU".to_owned(),
        })?;
    // Opt in to profiling with no optical reader. OTW shading stays identical.
    // The default and the separate cadence audit keep the sensor required.
    if std::env::var("SIMULATE_VERIFY_LIVE_WINDOW").as_deref() == Ok("1") {
        h.rig
            .set_sensor_render_policy(crate::cockpit_rig::SensorRenderPolicy::OnDemand {
                optical_consumer: false,
            });
    }
    if std::env::var_os("SIMULATE_VERIFY_NO_WATER").is_some()
        && let Some(maps) = h.rig.maps_mut()
    {
        maps.truth_mut().set_water_tilejson_url(None);
    }
    let cockpit = std::env::var_os("SIMULATE_VERIFY_COCKPIT").is_some();
    h.rig.set_show_instruments(cockpit);
    h.rig.set_show_conformal_hud(cockpit);
    h.rig.supervisor_mut().set_viewport_mode(if cockpit {
        OperatorViewportMode::Cockpit
    } else {
        OperatorViewportMode::Chase
    });
    let filter = std::env::var("SIMULATE_VERIFY_SCENES").unwrap_or_default();
    let names: Vec<_> = filter
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    for name in &names {
        assert!(
            VIEWS.iter().any(|v| v.name == *name) || transit::find(name).is_some(),
            "unknown weather scene {name}"
        );
    }
    // These multi-frame tracks are opt-in even when capturing all stills.
    for track in names.iter().filter_map(|name| transit::find(name)) {
        track.draw(&mut h, &dir)?;
    }
    for view in VIEWS {
        // The normal audit uses a fixed station response. Request current data explicitly.
        if (names.is_empty() && view.requires_station())
            || (!names.is_empty() && !names.contains(&view.name))
        {
            continue;
        }
        view.draw(&mut h, &dir)?;
    }
    h.gpu.check_device()?;
    Ok(())
}

fn await_station(h: &mut VerifyHarness) -> Result<(), AppSimError> {
    let start = Instant::now();
    loop {
        h.flight.poll_live_weather();
        let status = h.flight.weather_status();
        let label = status.live_status.as_deref().unwrap_or("OFF");
        if label.starts_with("LIVE WX / ") {
            tracing::info!("{label} / {}", status.metar);
            return Ok(());
        }
        if !label.starts_with("FETCHING") || start.elapsed() > Duration::from_secs(12) {
            return Err(AppSimError::Screenshot {
                detail: format!("live observation required, status {label}"),
            });
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}

impl View {
    fn requires_station(&self) -> bool {
        matches!(self.name, "live" | "live-climb")
    }

    fn is_flank(&self) -> bool {
        matches!(self.name, "flank-high" | "flank-compact")
    }

    fn quality(&self, default: sim_maplibre::AtmosphereQuality) -> sim_maplibre::AtmosphereQuality {
        use sim_maplibre::AtmosphereQuality::{Compact, High};
        match self.name {
            "flank-high" => High,
            "flank-compact" | "compact" => Compact,
            _ if std::env::var("SIMULATE_VERIFY_COMPACT").as_deref() == Ok("1") => Compact,
            _ => default,
        }
    }

    // Aircraft heading relative to camera azimuth, and follow distance in metres.
    fn chase(&self) -> (f64, f64) {
        match self.name {
            "tide" | "spindrift" => (-37.0, 25.0),
            "rollers" => (-28.0, 25.0),
            "glass" | "mirror-bay" => (34.0, 39.0),
            "timber" | "cloud-mirror" | "gale" | "swell" | "spray" => (32.0, 25.0),
            "lagoon-pass" | "cloud-flight" | "lake-west" => (34.0, 21.0),
            "island-sunset" | "coast-flight" => (-34.0, 21.0),
            _ => (0.0, 32.0),
        }
    }

    fn custom_weather(&self) -> sim_weather::CustomWeatherParams {
        let mut weather = sim_weather::CustomWeatherParams {
            wind_speed_kt: 12.0,
            wind_dir_deg: 135.0,
            cloud_coverage: 0.15,
            visibility_m: 68_000.0,
            ..sim_weather::CustomWeatherParams::default()
        };
        match self.name {
            _ if self.is_flank() => {
                // Hold the same fair-weather column across both quality tiers.
                weather.cloud_coverage = 0.35;
                weather.cloud_base_ft = 1_100.0 / 0.3048;
                weather.cloud_thickness_ft = 1_700.0 / 0.3048;
                weather.wind_speed_kt = 8.0;
                weather.wind_dir_deg = 240.0;
            }
            "surf" | "swell" => weather.wind_speed_kt = 26.0,
            "spray" => weather.wind_speed_kt = 46.0,
            "spindrift" | "rollers" => {
                weather.wind_speed_kt = 31.0;
                weather.wind_dir_deg = 326.0;
            }
            "lake-rain" | "lake-calm" | "glass" | "mirror-bay" => {
                weather.wind_speed_kt = 2.5;
                weather.cloud_coverage = 0.48;
                if self.name == "lake-rain" {
                    weather.precip_rate_mm_h = 9.0;
                    weather.precip_kind = sim_atmosphere::PrecipitationKind::Rain;
                }
            }
            "cloud-mirror" => {
                weather.wind_speed_kt = 3.0;
                weather.cloud_coverage = 0.33;
            }
            "lagoon-pass" | "island-sunset" => {
                weather.cloud_coverage = 0.22;
                weather.wind_speed_kt = 7.0;
            }
            "arete" => {
                weather.cloud_coverage = 0.43;
                weather.cloud_base_ft = 6_900.0;
                weather.cloud_thickness_ft = 4_200.0;
            }
            _ => {}
        }
        weather
    }

    fn configure(&self, h: &mut VerifyHarness) -> Result<(), AppSimError> {
        let [lat, lon, alt] = self.location;
        let mut cfg = match self.name {
            "eye" | "eye-sky" | "eye-tour" | "eye-rim" | "hurricane-high" | "hurricane-orbit" => {
                WeatherShowcaseCase::HurricaneEye.config()
            }
            "storm" | "anvil" | "tower-profile" | "storm-night" => {
                WeatherShowcaseCase::DistantThunderstorm.config()
            }
            _ => StartupWeatherConfig {
                preset: self.weather,
                ..StartupWeatherConfig::default()
            },
        };
        // The overhead views move only the camera above the atmosphere.
        let spawn_alt = alt.min(12_000.0);
        let (offset, _) = self.chase();
        let heading = self.heading_deg + offset;
        cfg.spawn = Some(StartupSpawnOverride::Airborne {
            spawn: Geodetic::from_degrees(lat, lon, spawn_alt),
            heading_rad: heading.to_radians(),
            field_elev_m: 0.0,
        });
        if self.weather == WeatherPreset::Custom {
            cfg.custom = Some(self.custom_weather());
        }
        cfg.live_wx = self.requires_station();
        if cfg.live_wx {
            h.flight.apply_startup_weather(&cfg)?;
            await_station(h)?;
        } else {
            h.flight
                .apply_startup_weather_at(&cfg, CAPTURE_PROFILE.start_utc_unix_s())?;
            if matches!(self.name, "observed" | "metar-climb") {
                h.flight.use_test_observation();
            }
        }
        Ok(())
    }

    fn prepare(
        &self,
        h: &mut VerifyHarness,
        rig: &mut SkyRig,
        first: bool,
        pan_rad: f64,
    ) -> Result<(), AppSimError> {
        let (mut camera, sun) = self.camera_and_sun(h)?;
        camera.pose.orientation *= glam::DQuat::from_rotation_y(-pan_rad);
        self.prepare_camera(h, rig, first, &camera, sun)
    }

    fn prepare_camera(
        &self,
        h: &mut VerifyHarness,
        rig: &mut SkyRig,
        first: bool,
        camera: &Camera,
        sun: DVec3,
    ) -> Result<(), AppSimError> {
        let mut sky = rig.evaluate_for_camera(
            &h.flight,
            camera,
            0.0,
            h.rig.supervisor().viewport_mode() == OperatorViewportMode::Cockpit,
        );
        sky.environment.sun.direction_fixed = sun;
        sky.environment.sun.visible_fraction = 1.0;
        sky.bodies = None;
        sky.atmosphere_quality = self.quality(sky.atmosphere_quality);
        if first {
            let msl = Self::altitude_msl(h, camera.pose.position_ecef);
            tracing::info!(
                "{} {:?} camera {msl:.1} m MSL {:?} {:?} layers={} eye={:?}",
                self.name,
                h.flight.free_vehicle(),
                sky.atmosphere_quality,
                sky.atmosphere,
                sky.environment.weather.cloud_count,
                sky.environment.weather.hurricane
            );
        }
        let exposures = h.flight.drain_sensor_exposures();
        let _globe =
            h.rig
                .prepare_frame(&h.gpu.queue, h.size_px, &h.flight, camera, &sky, &exposures)?;
        Ok(())
    }

    fn render(
        &self,
        h: &mut VerifyHarness,
        rig: &mut SkyRig,
        first: bool,
    ) -> Result<(), AppSimError> {
        h.rig.invalidate_chart();
        self.prepare(h, rig, first, 0.0)?;
        poll_gpu(&h.gpu)
    }

    fn configure_capture(&self, h: &mut VerifyHarness, dir: &Path) -> Result<(), AppSimError> {
        self.configure(h)?;
        if self.requires_station() {
            let weather = h.flight.weather_status();
            let report = format!(
                "{}\n{}\n",
                weather.live_status.as_deref().unwrap_or("OFF"),
                weather.metar
            );
            std::fs::write(dir.join(format!("{}.txt", self.name)), report).map_err(|err| {
                AppSimError::Screenshot {
                    detail: err.to_string(),
                }
            })?;
        }
        Ok(())
    }

    fn draw(&self, h: &mut VerifyHarness, dir: &Path) -> Result<(), AppSimError> {
        self.configure_capture(h, dir)?;
        let mut rig = SkyRig::new();
        let origin = h.flight.display_vehicle_state().position_ecef;
        let moving = self.name == "motion";
        let limit = std::env::var("SIMULATE_VERIFY_FRAMES")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(240)
            .clamp(1, 480);
        let fixed_warmup = profile::enabled();
        let start = Instant::now();
        let mut quiet = 0_u32;
        for frame in 0..limit {
            if moving && frame >= 24 {
                Self::advance(h)?;
            }
            self.render(h, &mut rig, frame == 0)?;
            h.gpu.check_device()?;
            if moving && matches!(frame, 23 | 53 | 83) {
                h.draw_flight_overlay_to_png(&dir.join(format!("motion-{frame}.png")))?;
            }
            quiet = if h.rig.maps_need_redraw() {
                0
            } else {
                quiet.saturating_add(1)
            };
            let exhausted =
                frame.wrapping_add(1) == limit || start.elapsed() > Duration::from_secs(30);
            if (exhausted || (!fixed_warmup && !moving && frame >= 20 && quiet >= 10))
                && self.scenery_ready(h, exhausted)?
            {
                tracing::info!(
                    "{} captured after {} frames in {:?}",
                    self.name,
                    frame.wrapping_add(1),
                    start.elapsed()
                );
                break;
            }
            std::thread::sleep(Duration::from_millis(12));
        }
        if moving && limit >= 84 {
            let distance = origin.distance(h.flight.display_vehicle_state().position_ecef);
            assert!(distance > 50.0, "motion check travelled only {distance} m");
            tracing::info!("motion travelled {distance:.1} m");
        }
        h.draw_flight_overlay_to_png(&dir.join(format!("{}.png", self.name)))?;
        profile::measure(self, h, &mut rig, dir)?;
        self.record_sequence(h, &mut rig, dir)
    }

    fn msl(h: &VerifyHarness) -> f64 {
        Self::altitude_msl(h, h.flight.display_vehicle_state().position_ecef)
    }

    fn altitude_msl(h: &VerifyHarness, position: DVec3) -> f64 {
        let geo = ecef_to_geodetic(position);
        geo.height_m
            - h.flight
                .world_surface()
                .geoid_undulation_m(geo.lat_rad, geo.lon_rad)
    }

    fn advance(h: &mut VerifyHarness) -> Result<(), AppSimError> {
        h.flight
            .advance_by(1.0 / 30.0, ControlInputs::default(), SimTimeScale::RealTime)?;
        Ok(())
    }

    // Start after the same scenery and cloud history warmup as the stills.
    // One readback per simulation frame keeps the sequence independent of GPU speed.
    fn record_sequence(
        &self,
        h: &mut VerifyHarness,
        rig: &mut SkyRig,
        dir: &Path,
    ) -> Result<(), AppSimError> {
        let Some(count) = profile::sequence_length()? else {
            return Ok(());
        };
        // Keep the aircraft, sunlight and frame cadence identical while the
        // camera turns past the windscreen pillars and back across the nose.
        let sweep = std::env::var("SIMULATE_VERIFY_PAN_DEG")
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or_default()
            .to_radians();
        let step = std::f64::consts::TAU / f64::from(count.saturating_sub(1).max(1));
        let mut minimum = Self::msl(h);
        for frame in 0..count {
            Self::advance(h)?;
            minimum = minimum.min(Self::msl(h));
            h.rig.invalidate_chart();
            self.prepare(h, rig, false, sweep * (f64::from(frame) * step).sin())?;
            poll_gpu(&h.gpu)?;
            h.gpu.check_device()?;
            let name = format!("{}-{frame:04}.png", self.name);
            h.draw_flight_overlay_to_png(&dir.join(name))?;
        }
        tracing::info!(
            "{} recorded {count} frames at 30 Hz, minimum {minimum:.1} m MSL",
            self.name
        );
        Ok(())
    }

    // A cold cache can have zero pending drapes while the global fallback
    // is the only DEM available. That is not a usable shoreline capture.
    fn scenery_ready(&self, h: &VerifyHarness, exhausted: bool) -> Result<bool, AppSimError> {
        let Some(maps) = h.rig.maps() else {
            return Err(AppSimError::Screenshot {
                detail: "flight weather audit requires a terrain map".to_owned(),
            });
        };
        let truth = maps.truth();
        let tiles = truth.drawn_dem_tiles();
        let levels = tiles.iter().map(|t| t.zoom);
        let max = levels.clone().max();
        let pending = truth.otw_pending_drapes();
        if max.is_none_or(|z| z == 0) || pending > 0 {
            if !exhausted {
                return Ok(false);
            }
            return Err(AppSimError::Screenshot {
                detail: format!(
                    "{} scenery still loading, highest DEM zoom {max:?}, {pending} pending drapes",
                    self.name
                ),
            });
        }
        tracing::info!(
            "{} terrain tiles, levels {:?} to {max:?}, {pending} pending drapes",
            tiles.len(),
            levels.min(),
        );
        Ok(true)
    }

    fn camera_and_sun(&self, h: &VerifyHarness) -> Result<(Camera, DVec3), AppSimError> {
        let position = h.flight.display_vehicle_state().position_ecef;
        let local = LocalFrame::at(&ecef_to_geodetic(position));
        let direction = |az: f64, el: f64| {
            let (sa, ca) = az.to_radians().sin_cos();
            let (se, ce) = el.to_radians().sin_cos();
            (local.north() * ca + local.east() * sa) * ce + local.up() * se
        };
        let view = direction(self.heading_deg, -self.depression_deg);
        let [az, el] = self.sun_deg;
        let sun = direction(self.heading_deg + az, el);
        if h.rig.supervisor().viewport_mode() == OperatorViewportMode::Cockpit {
            return Ok((h.flight.display_camera(OperatorViewportMode::Cockpit)?, sun));
        }
        let mut camera = h.flight.display_camera(OperatorViewportMode::Chase)?;
        let [_, _, altitude] = self.location;
        let eye = if self.name == "anvil" {
            // The mature core is 38 km ENE. Move the observer downwind into
            // the anvil, still looking outward with the core behind the eye.
            position + direction(66.0, 0.0) * 54_000.0 - local.up() * 229.0
        } else if altitude > 12_000.0 {
            position + local.up() * (altitude - 12_000.0)
        } else {
            let (_, distance) = self.chase();
            position - view * distance
        };
        camera.pose = CameraPose::looking(eye, view, local.up());
        camera.fov_y_rad = 52_f64.to_radians();
        Ok((camera, sun))
    }
}
