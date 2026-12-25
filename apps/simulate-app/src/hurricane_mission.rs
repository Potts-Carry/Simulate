//! Films a complete hurricane reconnaissance run, invoked via `--render-hurricane-mission <dir>`
//! (add `--vehicle <slug>` to choose the aircraft).
//!
//! The aircraft is flown by [`StormPilot`] through the simulated storm from start to finish.
//! The film cuts between stretches of that one flight, and `mission.csv` records what the
//! aircraft met on every filmed frame.

use std::path::Path;
use std::time::{Duration, Instant};

use glam::DVec3;
use sim_geo::{LocalFrame, ecef_to_geodetic};
use sim_maplibre::HostGpu;
use sim_render::{
    Camera, CameraPose, CompositorPass, CompositorTarget, HeadlessGpu, VectorScenePass,
    WindshieldWiperMode,
};
use sim_scenario::{OperatorViewportMode, ScenarioProfile, SimTimeScale};
use tracing::info;

use self::scenes::{SCENES, Scene, Viewpoint};
use crate::cockpit_rig::CockpitRig;
use crate::error::AppSimError;
use crate::flight::Flight;
use crate::flock_videos::encode::{RawVideoPipe, find_ffmpeg};
use crate::gallery::{create_target_texture, ensure_capture_allowed, readback_target_rgba};
use crate::map_rig::{AvionicsPreset, ScenerySource};
use crate::sky_rig::SkyRig;
use crate::storm_pilot::StormPilot;
use crate::weather_rig::{
    PENETRATION_ALTITUDE_M, PENETRATION_COURSE_RAD, StartupVehicle, WeatherShowcaseCase,
};

mod scenes;

const FILM_SIZE: [u32; 2] = [1920, 1080];
const FILM_FPS: u32 = 30;
/// Longest control step the pilot flies, seconds.
const PILOT_STEP_S: f64 = 1.0 / 30.0;
/// Simulated seconds drawn before each scene so rain, cloud history and exposure settle.
const LEAD_IN_S: f64 = 2.5;
/// Whose start time the mission takes, so repeated films match. The Sun is placed separately.
const CLOCK_PROFILE: ScenarioProfile = ScenarioProfile::CorridorNominalCruise;
/// Early-afternoon sun, high enough to reach the bottom of the eye, degrees clockwise from the inbound course and above the horizon.
const SUN_DEG: [f64; 2] = [-140.0, 54.0];
const SCENERY_WAIT: Duration = Duration::from_secs(12);

/// Flies and films the whole mission into `out_dir`, returning the number of scenes.
pub fn render_hurricane_mission(
    out_dir: &Path,
    vehicle: Option<StartupVehicle>,
) -> Result<usize, AppSimError> {
    std::fs::create_dir_all(out_dir).map_err(|err| capture_error(out_dir, &err))?;
    let mut studio = Studio::new(vehicle.unwrap_or(StartupVehicle::P38g))?;
    let mut pipe = RawVideoPipe::spawn(
        &find_ffmpeg()?,
        out_dir.join("hurricane-mission.mp4"),
        FILM_SIZE,
        FILM_FPS,
    )?;
    let mut log = String::from(
        "scene,mission_s,along_m,range_m,altitude_m,equivalent_airspeed_m_s,wind_from_deg,wind_m_s,rain_mm_h,pressure_hpa,load_factor_g\n",
    );
    for scene in SCENES {
        studio.shoot(scene, &mut pipe, &mut log)?;
        info!(scene = scene.name, "filmed hurricane mission scene");
    }
    pipe.finish()?;
    studio.gpu.check_device()?;
    let path = out_dir.join("mission.csv");
    std::fs::write(&path, log).map_err(|err| capture_error(&path, &err))?;
    Ok(SCENES.len())
}

fn capture_error(path: &Path, err: &std::io::Error) -> AppSimError {
    AppSimError::Screenshot {
        detail: format!("{}: {err}", path.display()),
    }
}

/// Equivalent airspeed for a penetration, m/s: turbulence speed, not cruise speed.
const fn penetration_speed_m_s(vehicle: StartupVehicle) -> f64 {
    match vehicle {
        StartupVehicle::C172s | StartupVehicle::C172p | StartupVehicle::X500 => 50.0,
        StartupVehicle::P38g => 105.0,
        StartupVehicle::Wp3d => 108.0,
        StartupVehicle::Longitude => 120.0,
        StartupVehicle::Tu95ms => 125.0,
        StartupVehicle::Tu160 => 140.0,
    }
}

/// The aircraft, its pilot and everything needed to draw them off screen.
struct Studio {
    gpu: HeadlessGpu,
    compositor: CompositorPass,
    target: wgpu::Texture,
    target_view: wgpu::TextureView,
    rig: CockpitRig,
    sky: SkyRig,
    flight: Flight,
    pilot: StormPilot,
    flown_s: f64,
}

impl Studio {
    fn new(vehicle: StartupVehicle) -> Result<Self, AppSimError> {
        let gpu = pollster::block_on(HeadlessGpu::new())?;
        let host_gpu = HostGpu {
            instance: gpu.instance.clone(),
            adapter: gpu.adapter.clone(),
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
        };
        let scenery = (gpu.backend != wgpu::Backend::Gl).then(ScenerySource::from_environment);
        let hud_pass = pollster::block_on(VectorScenePass::new(&gpu.device))?;
        let surface = crate::world_surface::WorldSurfaceHandle::new();
        let mut rig =
            CockpitRig::new_with_gpu(host_gpu, FILM_SIZE, scenery, hud_pass, surface.clone())?;
        rig.set_avionics_preset(AvionicsPreset::GlassCockpit)?;
        rig.set_show_instruments(false);
        rig.set_show_conformal_hud(false);
        let compositor = pollster::block_on(CompositorPass::new(
            &gpu.device,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        ))?;
        let target = create_target_texture(&gpu.device, FILM_SIZE);
        let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let mut flight = Flight::with_surface(surface)?;
        let mut cfg = WeatherShowcaseCase::HurricanePenetration.config();
        cfg.vehicle = Some(vehicle);
        flight.apply_startup_weather_at(&cfg, CLOCK_PROFILE.start_utc_unix_s())?;
        flight.fill_radar_scope()?;
        flight.update_system_controls(|sys| sys.gear_down = false);
        flight.configure_windshield_devices(WindshieldWiperMode::Fast, false, false, 0.3, false);
        Ok(Self {
            gpu,
            compositor,
            target,
            target_view,
            rig,
            sky: SkyRig::new(),
            flight,
            pilot: StormPilot::new(
                PENETRATION_COURSE_RAD,
                PENETRATION_ALTITUDE_M,
                penetration_speed_m_s(vehicle),
            ),
            flown_s: 0.0,
        })
    }

    /// Distance flown past the eye along the course, metres. Negative while inbound.
    fn along_m(&self) -> Option<f64> {
        let (north, east) = self.flight.cyclone_offset_ne_m()?;
        let (sin_c, cos_c) = PENETRATION_COURSE_RAD.sin_cos();
        Some(north * cos_c + east * sin_c)
    }

    fn fly(&mut self, seconds: f64) -> Result<(), AppSimError> {
        let steps = (seconds / PILOT_STEP_S).ceil().max(1.0) as u32;
        let dt = seconds / f64::from(steps);
        for _ in 0..steps {
            let controls = self.pilot.steer(&self.flight, dt);
            self.flight
                .advance_by(dt, controls, SimTimeScale::RealTime)?;
        }
        self.flown_s += seconds;
        Ok(())
    }

    fn shoot(
        &mut self,
        scene: &Scene,
        pipe: &mut RawVideoPipe,
        log: &mut String,
    ) -> Result<(), AppSimError> {
        let mode = match scene.view {
            Viewpoint::Cockpit { .. } => OperatorViewportMode::Cockpit,
            Viewpoint::Outside { .. } => OperatorViewportMode::Chase,
        };
        self.rig.supervisor_mut().set_viewport_mode(mode);
        let ground_speed = self.flight.vehicle_state().velocity_ecef.length();
        let lead_m = scene.start_along_m - ground_speed * LEAD_IN_S;
        while self.along_m().is_some_and(|along| along < lead_m) {
            self.fly(0.5)?;
        }
        self.await_scenery(scene)?;
        let lead_frames = (LEAD_IN_S * f64::from(FILM_FPS)) as u32;
        for _ in 0..lead_frames {
            self.fly(1.0 / f64::from(FILM_FPS))?;
            self.draw(scene, 0.0)?;
        }
        let frames = scene.seconds.saturating_mul(FILM_FPS).max(2);
        for frame in 0..frames {
            self.fly(scene.pace / f64::from(FILM_FPS))?;
            let progress = f64::from(frame) / f64::from(frames.saturating_sub(1));
            self.draw(scene, progress)?;
            pipe.write_frame(&self.capture()?)?;
            log.push_str(&self.log_line(scene));
        }
        Ok(())
    }

    /// Redraws the held first frame until the sea and coast under it have streamed in.
    fn await_scenery(&mut self, scene: &Scene) -> Result<(), AppSimError> {
        let started = Instant::now();
        let mut quiet = 0_u32;
        while quiet < 8 && started.elapsed() < SCENERY_WAIT {
            self.draw(scene, 0.0)?;
            quiet = if self.rig.maps_need_redraw() {
                0
            } else {
                quiet.saturating_add(1)
            };
            std::thread::sleep(Duration::from_millis(12));
        }
        Ok(())
    }

    fn draw(&mut self, scene: &Scene, progress: f64) -> Result<(), AppSimError> {
        let camera = self.camera(scene, progress)?;
        let cockpit = matches!(scene.view, Viewpoint::Cockpit { .. });
        let local = LocalFrame::at(&ecef_to_geodetic(camera.pose.position_ecef));
        let [azimuth, elevation] = SUN_DEG.map(f64::to_radians);
        let mut sky = self
            .sky
            .evaluate_for_camera(&self.flight, &camera, 0.0, cockpit);
        sky.environment.sun.direction_fixed =
            level_direction(&local, PENETRATION_COURSE_RAD + azimuth, elevation);
        sky.environment.sun.visible_fraction = 1.0;
        sky.bodies = None;
        self.rig.invalidate_chart();
        let exposures = self.flight.drain_sensor_exposures();
        self.rig.prepare_frame(
            &self.gpu.queue,
            FILM_SIZE,
            &self.flight,
            &camera,
            &sky,
            &exposures,
        )?;
        self.gpu
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|err| AppSimError::Screenshot {
                detail: err.to_string(),
            })?;
        Ok(())
    }

    fn camera(&self, scene: &Scene, progress: f64) -> Result<Camera, AppSimError> {
        let ease = progress * progress * (3.0 - 2.0 * progress);
        let between = |[from, to]: [f64; 2]| from + (to - from) * ease;
        match scene.view {
            Viewpoint::Cockpit { pan_deg } => {
                let mut camera = self.flight.display_camera(OperatorViewportMode::Cockpit)?;
                camera.pose.orientation *=
                    glam::DQuat::from_rotation_y(-between(pan_deg).to_radians());
                Ok(camera)
            }
            Viewpoint::Outside {
                azimuth_deg,
                elevation_deg,
                distance,
                lift,
            } => {
                let mut camera = self.flight.display_camera(OperatorViewportMode::Chase)?;
                let subject = self.flight.display_vehicle_state().position_ecef;
                // The chase camera already keeps a distance that suits the airframe's size.
                let follow_m = camera.pose.position_ecef.distance(subject);
                let local = LocalFrame::at(&ecef_to_geodetic(subject));
                let offset = level_direction(
                    &local,
                    PENETRATION_COURSE_RAD + between(azimuth_deg).to_radians(),
                    between(elevation_deg).to_radians(),
                );
                let eye = subject + offset * (follow_m * between(distance));
                let aim = subject + local.up() * (follow_m * lift);
                camera.pose = CameraPose::looking(eye, aim - eye, local.up());
                camera.fov_y_rad = 46_f64.to_radians();
                Ok(camera)
            }
        }
    }

    fn capture(&self) -> Result<Vec<u8>, AppSimError> {
        ensure_capture_allowed(&self.rig)?;
        let quads = self.rig.overlay_quads(self.flight.world());
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("hurricane mission composite"),
            });
        self.compositor.encode(
            &self.gpu.device,
            &self.gpu.queue,
            &mut encoder,
            CompositorTarget {
                view: &self.target_view,
                clear: Some(wgpu::Color::BLACK),
                size_px: FILM_SIZE,
            },
            &quads,
        );
        self.gpu.queue.submit([encoder.finish()]);
        readback_target_rgba(&self.gpu.device, &self.gpu.queue, &self.target)
    }

    /// One line of the mission log for the frame just drawn.
    fn log_line(&self, scene: &Scene) -> String {
        let air = self.flight.steady_air();
        let (north, east) = self.flight.cyclone_offset_ne_m().unwrap_or_default();
        let height = ecef_to_geodetic(self.flight.vehicle_state().position_ecef).height_m;
        let wind = air.wind_ned_m_s;
        let load = self
            .flight
            .specific_force_frd_m_s2()
            .map_or(1.0, |force| -force.z / 9.806_65);
        format!(
            "{},{:.2},{:.0},{:.0},{height:.1},{:.2},{:.0},{:.1},{:.1},{:.1},{load:.3}\n",
            scene.name,
            self.flown_s,
            self.along_m().unwrap_or_default(),
            north.hypot(east),
            air.equivalent_airspeed_m_s(),
            (-wind.y).atan2(-wind.x).to_degrees().rem_euclid(360.0),
            wind.x.hypot(wind.y),
            air.rain_mm_h,
            air.pressure_pa / 100.0,
        )
    }
}

/// Unit vector at a true azimuth and an elevation above the local horizon.
fn level_direction(local: &LocalFrame, azimuth_rad: f64, elevation_rad: f64) -> DVec3 {
    let (sin_a, cos_a) = azimuth_rad.sin_cos();
    let (sin_e, cos_e) = elevation_rad.sin_cos();
    (local.north() * cos_a + local.east() * sin_a) * cos_e + local.up() * sin_e
}
