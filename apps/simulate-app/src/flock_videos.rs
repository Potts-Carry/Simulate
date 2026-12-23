//! Headless `1920×1080 @ 30 fps` `4× MSAA` MP4 video showcase renderer invoked via
//! `--render-flock-videos <dir>`.
//!
//! Renders six smooth, animal-inspired collective-motion videos directly through `ffmpeg`
//! 2-pass H.264 (`yuv420p`, `High@L4.1`, `+faststart`), guaranteeing every MP4 is strictly
//! under `10 MB` (`9.8 MB` ceiling with automatic bitrate retry).

use std::path::Path;

use glam::Vec3;
use sim_flock::{DEFAULT_AGENT_COUNT, FlockPreset, FlockWorld};
use sim_render::{FLOCK_COLOUR_FORMAT, FlockPass, HeadlessGpu};
use tracing::info;

use self::encode::{RawVideoPipe, encode_two_pass_under_10mb, find_ffmpeg};
use crate::error::AppSimError;
use crate::flock_showcase::convert::{
    FlockVisualFrame, build_frame_params_at, pack_visual_frame, preset_look, robust_flock_bounds,
};

pub(crate) mod encode;

const VIDEO_SIZE: [u32; 2] = [1920, 1080];
const VIDEO_FPS: u32 = 30;
const PHYSICS_SUBSTEPS: u32 = 2;
const PHYSICS_DT_S: f32 = 1.0 / 60.0;
const VIDEO_SEED: u64 = 2026_0519;
const CAM_EMA_ALPHA: f32 = 0.06;

struct VideoSpec {
    preset: FlockPreset,
    filename: &'static str,
    duration_s: u32,
    warmup_override: Option<usize>,
    az_sweep_rad: f32,
    el_start_offset: f32,
    el_end_offset: f32,
}

const VIDEO_SPECS: [VideoSpec; 6] = [
    VideoSpec {
        preset: FlockPreset::FalconPredatorSplit,
        filename: "01_falcon_predator_split.mp4",
        duration_s: 11,
        warmup_override: Some(30),
        az_sweep_rad: 0.16,
        el_start_offset: 0.04,
        el_end_offset: -0.02,
    },
    VideoSpec {
        preset: FlockPreset::StarlingMurmurationRibbon,
        filename: "02_starling_murmuration_ribbon.mp4",
        duration_s: 10,
        warmup_override: None,
        az_sweep_rad: 0.18,
        el_start_offset: -0.02,
        el_end_offset: 0.04,
    },
    VideoSpec {
        preset: FlockPreset::StarlingTurnWaveIsm,
        filename: "03_starling_turn_wave_ism.mp4",
        duration_s: 9,
        warmup_override: None,
        az_sweep_rad: 0.16,
        el_start_offset: 0.06,
        el_end_offset: -0.02,
    },
    VideoSpec {
        preset: FlockPreset::FishFountainVacuole,
        filename: "04_fish_fountain_vacuole.mp4",
        duration_s: 10,
        warmup_override: None,
        az_sweep_rad: 0.14,
        el_start_offset: 0.05,
        el_end_offset: -0.05,
    },
    VideoSpec {
        preset: FlockPreset::FishMillingTorus,
        filename: "05_fish_milling_torus_baitball.mp4",
        duration_s: 9,
        warmup_override: None,
        az_sweep_rad: 0.18,
        el_start_offset: -0.22,
        el_end_offset: 0.16,
    },
    VideoSpec {
        preset: FlockPreset::FishParallelStream,
        filename: "06_fish_dynamic_parallel_stream.mp4",
        duration_s: 8,
        warmup_override: None,
        az_sweep_rad: 0.18,
        el_start_offset: -0.04,
        el_end_offset: 0.06,
    },
];

struct SmoothCamera {
    center: Vec3,
    radius: f32,
}

impl SmoothCamera {
    fn from_world(world: &FlockWorld) -> Self {
        let (center, radius) = robust_flock_bounds(world);
        Self { center, radius }
    }

    fn update(&mut self, world: &FlockWorld) {
        let (raw_center, raw_radius) = robust_flock_bounds(world);
        self.center = self.center.lerp(raw_center, CAM_EMA_ALPHA);
        self.radius += (raw_radius - self.radius) * CAM_EMA_ALPHA;
    }
}

/// Renders all six `1920×1080 @ 30 fps` `4× MSAA` flock videos into `out_dir`.
pub fn render_flock_videos(out_dir: &Path) -> Result<usize, AppSimError> {
    std::fs::create_dir_all(out_dir).map_err(|err| AppSimError::Screenshot {
        detail: format!("creating {}: {err}", out_dir.display()),
    })?;
    let ffmpeg = find_ffmpeg()?;
    let gpu = pollster::block_on(HeadlessGpu::new())?;
    let pass = pollster::block_on(FlockPass::new(&gpu.device, FLOCK_COLOUR_FORMAT, 4))?;
    let mut target = pass.create_target(&gpu.device, VIDEO_SIZE)?;
    let mut visual = FlockVisualFrame {
        instances: Vec::new(),
        predators: Vec::new(),
        trails: Vec::new(),
    };

    let mut rendered = 0_usize;
    for spec in &VIDEO_SPECS {
        render_one_video(
            &ffmpeg,
            &gpu,
            &pass,
            &mut target,
            &mut visual,
            out_dir,
            spec,
        )?;
        rendered = rendered.wrapping_add(1);
    }
    gpu.check_device()?;
    Ok(rendered)
}

fn build_world(spec: &VideoSpec) -> Result<FlockWorld, AppSimError> {
    let mut params = spec.preset.default_params();
    if let Some(warmup) = spec.warmup_override {
        params.warmup_steps = warmup;
    }
    let warmup_steps = params.warmup_steps;
    let warmup_dt = params.warmup_dt_s;
    let mut world = FlockWorld::with_params(spec.preset, params, DEFAULT_AGENT_COUNT, VIDEO_SEED)
        .map_err(|err| AppSimError::Screenshot {
        detail: format!("init video world {}: {err}", spec.preset.id()),
    })?;
    for _ in 0..warmup_steps {
        world.step(warmup_dt);
    }
    Ok(world)
}

fn render_one_video(
    ffmpeg: &Path,
    gpu: &HeadlessGpu,
    pass: &FlockPass,
    target: &mut sim_render::FlockTarget,
    visual: &mut FlockVisualFrame,
    out_dir: &Path,
    spec: &VideoSpec,
) -> Result<(), AppSimError> {
    let mut world = build_world(spec)?;
    let mut cam = SmoothCamera::from_world(&world);
    let look = preset_look(spec.preset);
    let total_frames = spec.duration_s.saturating_mul(VIDEO_FPS);
    let tmp_path = out_dir.join(format!(".tmp_{}", spec.filename));
    let out_path = out_dir.join(spec.filename);
    let log_prefix = out_dir.join(format!(".fflog_{}", spec.preset.id()));

    info!(
        file = spec.filename,
        frames = total_frames,
        duration_s = spec.duration_s,
        "rendering flock video"
    );
    let mut pipe = RawVideoPipe::spawn(ffmpeg, tmp_path, VIDEO_SIZE, VIDEO_FPS)?;
    let denom = total_frames.saturating_sub(1).max(1) as f32;
    for frame_idx in 0..total_frames {
        let u = frame_idx as f32 / denom;
        let ease = 0.5 - 0.5 * (u * std::f32::consts::PI).cos();
        let az = look.cam_azimuth + spec.az_sweep_rad * (2.0 * ease - 1.0);
        let el = look.cam_elevation
            + spec.el_start_offset
            + (spec.el_end_offset - spec.el_start_offset) * ease;
        let params = build_frame_params_at(&world, cam.center, cam.radius, az, el, 1.0);
        pack_visual_frame(&world, params.eye_m, visual);
        let rgba = pass.render_offscreen(
            &gpu.device,
            &gpu.queue,
            target,
            &params,
            &visual.instances,
            &visual.predators,
            &visual.trails,
        )?;
        pipe.write_frame(&rgba)?;
        for _ in 0..PHYSICS_SUBSTEPS {
            world.step(PHYSICS_DT_S);
        }
        cam.update(&world);
    }
    let finished_tmp = pipe.finish()?;
    let bytes = encode_two_pass_under_10mb(
        ffmpeg,
        &finished_tmp,
        &out_path,
        f64::from(spec.duration_s),
        &log_prefix,
    )?;
    info!(
        file = spec.filename,
        bytes,
        mb = format_args!("{:.2}", bytes as f64 / 1_000_000.0),
        "finished flock video"
    );
    Ok(())
}
