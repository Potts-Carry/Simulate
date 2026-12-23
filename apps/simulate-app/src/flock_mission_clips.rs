//! Deterministic `1920×1080 @ 30 fps` `4× MSAA` `< 10 MB` H.264 mission key-clip renderer
//! invoked via `--flock-mission-clips <out_dir>`.
//!
//! Exercises full 10,000-agent 60 Hz Red vs Blue Counter-Swarm + Dusk Murmuration Cinematography
//! drills (Transfer X%, Battery Rotation RTB + Reserve Backfill, Flow Corridor, Predator Stoop,
//! Turn-Wave Impulse) and emits a synchronized `manifest.json` with event timestamps and
//! partial-info telemetry keyframes.

mod pack;

use std::path::Path;

use serde::Serialize;
use sim_flock::{
    C2Event, DEFAULT_AGENT_COUNT, DrillKind, FactionObservationSnapshot, FlockWorld, Perspective,
    SwarmControlCommand, TransferCriteria, TransferFraction, TurnWaveImpulse,
};
use sim_render::{FLOCK_COLOUR_FORMAT, FlockPass, HeadlessGpu};
use tracing::info;

use self::pack::{ActorTrailStore, pack_mission_frame};
use crate::error::AppSimError;
use crate::flock_lockstep::LockstepWriter;
use crate::flock_showcase::convert::{
    FlockVisualFrame, build_frame_params_at, preset_look, robust_flock_bounds,
};
use crate::flock_videos::encode::{RawVideoPipe, encode_two_pass_under_10mb, find_ffmpeg};

const VIDEO_SIZE: [u32; 2] = [1920, 1080];
const VIDEO_FPS: u32 = 30;
const PHYSICS_SUBSTEPS: u32 = 2;
const PHYSICS_DT_S: f32 = 1.0 / 60.0;
const CAM_EMA_ALPHA: f32 = 0.05;

#[derive(Debug, Clone, Serialize)]
struct ClipManifest {
    engine: &'static str,
    resolution: [u32; 2],
    fps: u32,
    msaa_samples: u32,
    agent_count: usize,
    clips: Vec<ClipEntry>,
}

#[derive(Debug, Clone, Serialize)]
struct ClipEntry {
    drill: String,
    filename: String,
    duration_s: u32,
    bytes: u64,
    transfer_s: Option<f32>,
    rtb_s: Option<f32>,
    backfill_s: Option<f32>,
    stoop_s: Option<f32>,
    turn_wave_s: Option<f32>,
    keyframes: Vec<ClipKeyframe>,
}

#[derive(Debug, Clone, Serialize)]
struct ClipKeyframe {
    clip_time_s: f32,
    blue: FactionObservationSnapshot,
    red: FactionObservationSnapshot,
    ground_truth: FactionObservationSnapshot,
}

struct MissionClipSpec {
    drill: DrillKind,
    filename: &'static str,
    duration_s: u32,
    seed: u64,
    warmup_steps: usize,
    az_start: f32,
    az_end: f32,
    el_start: f32,
    el_end: f32,
    zoom_scale: f32,
}

const MISSION_CLIP_SPECS: [MissionClipSpec; 2] = [
    MissionClipSpec {
        drill: DrillKind::CounterSwarmDrill,
        filename: "01_counter_swarm_red_blue_drill.mp4",
        duration_s: 12,
        seed: 2026_0521,
        warmup_steps: 45,
        az_start: -0.22,
        az_end: 0.24,
        el_start: -0.04,
        el_end: 0.08,
        zoom_scale: 0.72,
    },
    MissionClipSpec {
        drill: DrillKind::MurmurationFilming,
        filename: "02_dusk_murmuration_cinematography.mp4",
        duration_s: 10,
        seed: 2026_0522,
        warmup_steps: 60,
        az_start: 0.14,
        az_end: 0.48,
        el_start: 0.08,
        el_end: 0.22,
        zoom_scale: 0.96,
    },
];

/// Renders both flagship 10,000-agent 1080p 4x MSAA mission key clips and `manifest.json`
/// into `out_dir`.
pub fn render_mission_clips(out_dir: &Path) -> Result<usize, AppSimError> {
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

    let mut entries = Vec::with_capacity(MISSION_CLIP_SPECS.len());
    for spec in &MISSION_CLIP_SPECS {
        let entry = render_single_clip(
            &ffmpeg,
            &gpu,
            &pass,
            &mut target,
            &mut visual,
            out_dir,
            spec,
        )?;
        entries.push(entry);
    }
    gpu.check_device()?;

    let manifest = ClipManifest {
        engine: "sim-flock",
        resolution: VIDEO_SIZE,
        fps: VIDEO_FPS,
        msaa_samples: 4,
        agent_count: DEFAULT_AGENT_COUNT,
        clips: entries,
    };
    let manifest_path = out_dir.join("manifest.json");
    let json = serde_json::to_string_pretty(&manifest).map_err(|err| AppSimError::Screenshot {
        detail: format!("serializing manifest.json: {err}"),
    })?;
    std::fs::write(&manifest_path, json).map_err(|err| AppSimError::Screenshot {
        detail: format!("writing {}: {err}", manifest_path.display()),
    })?;
    info!(path = %manifest_path.display(), "wrote mission key-clip manifest");
    Ok(manifest.clips.len())
}

/// Renders one on-demand key clip for `drill` (used by `--flock-bridge` `POST /key-clip`).
pub fn render_on_demand_clip(
    out_dir: &Path,
    drill: DrillKind,
    clip_id: &str,
    duration_s: u32,
) -> Result<(std::path::PathBuf, u64), AppSimError> {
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
    let clean_id: String = clip_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(48)
        .collect();
    let fname = if clean_id.is_empty() {
        format!("{}.mp4", drill.id())
    } else {
        format!("{clean_id}.mp4")
    };
    let base = match drill {
        DrillKind::CounterSwarmDrill => &MISSION_CLIP_SPECS[0],
        DrillKind::MurmurationFilming => &MISSION_CLIP_SPECS[1],
    };
    let spec = MissionClipSpec {
        drill,
        filename: "on_demand.mp4",
        duration_s: duration_s.clamp(4, 15),
        seed: base.seed,
        warmup_steps: base.warmup_steps,
        az_start: base.az_start,
        az_end: base.az_end,
        el_start: base.el_start,
        el_end: base.el_end,
        zoom_scale: base.zoom_scale,
    };
    let entry = render_single_clip_named(
        &ffmpeg,
        &gpu,
        &pass,
        &mut target,
        &mut visual,
        out_dir,
        &spec,
        &fname,
    )?;
    gpu.check_device()?;
    Ok((out_dir.join(fname), entry.bytes))
}

fn render_single_clip(
    ffmpeg: &Path,
    gpu: &HeadlessGpu,
    pass: &FlockPass,
    target: &mut sim_render::FlockTarget,
    visual: &mut FlockVisualFrame,
    out_dir: &Path,
    spec: &MissionClipSpec,
) -> Result<ClipEntry, AppSimError> {
    render_single_clip_named(
        ffmpeg,
        gpu,
        pass,
        target,
        visual,
        out_dir,
        spec,
        spec.filename,
    )
}

#[allow(clippy::too_many_arguments)]
fn render_single_clip_named(
    ffmpeg: &Path,
    gpu: &HeadlessGpu,
    pass: &FlockPass,
    target: &mut sim_render::FlockTarget,
    visual: &mut FlockVisualFrame,
    out_dir: &Path,
    spec: &MissionClipSpec,
    filename: &str,
) -> Result<ClipEntry, AppSimError> {
    let mut world =
        FlockWorld::from_drill(spec.drill, DEFAULT_AGENT_COUNT, spec.seed).map_err(|err| {
            AppSimError::Screenshot {
                detail: format!("init drill {}: {err}", spec.drill.id()),
            }
        })?;
    let mut trails = ActorTrailStore::default();
    for _ in 0..spec.warmup_steps {
        world.step(PHYSICS_DT_S);
        trails.record(&world);
    }

    let total_frames = spec.duration_s.saturating_mul(VIDEO_FPS);
    let tmp_path = out_dir.join(format!(".tmp_{filename}"));
    let out_path = out_dir.join(filename);
    let log_prefix = out_dir.join(format!(".fflog_{}", spec.drill.id()));
    info!(
        file = filename,
        drill = spec.drill.id(),
        frames = total_frames,
        agents = DEFAULT_AGENT_COUNT,
        "rendering mission key clip"
    );
    let mut lockstep =
        LockstepWriter::create(&out_dir.join(filename).with_extension("lockstep.ndjson"))?;
    let mut pipe = RawVideoPipe::spawn(ffmpeg, tmp_path, VIDEO_SIZE, VIDEO_FPS)?;
    let (marks, keyframes) = render_clip_frames(
        gpu,
        pass,
        target,
        visual,
        &mut world,
        &mut trails,
        &mut pipe,
        &mut lockstep,
        spec,
        total_frames,
    )?;
    lockstep.finish()?;

    let finished_tmp = pipe.finish()?;
    let bytes = encode_two_pass_under_10mb(
        ffmpeg,
        &finished_tmp,
        &out_path,
        f64::from(spec.duration_s),
        &log_prefix,
    )?;
    info!(
        file = filename,
        bytes,
        mb = format_args!("{:.2}", bytes as f64 / 1_000_000.0),
        "finished mission key clip"
    );
    Ok(ClipEntry {
        drill: spec.drill.id().to_owned(),
        filename: filename.to_owned(),
        duration_s: spec.duration_s,
        bytes,
        transfer_s: marks.transfer_s,
        rtb_s: marks.rtb_s,
        backfill_s: marks.backfill_s,
        // No scripted drill commands a stoop.
        stoop_s: None,
        turn_wave_s: marks.turn_wave_s,
        keyframes,
    })
}

#[allow(clippy::too_many_arguments)]
fn render_clip_frames(
    gpu: &HeadlessGpu,
    pass: &FlockPass,
    target: &mut sim_render::FlockTarget,
    visual: &mut FlockVisualFrame,
    world: &mut FlockWorld,
    trails: &mut ActorTrailStore,
    pipe: &mut RawVideoPipe,
    lockstep: &mut LockstepWriter,
    spec: &MissionClipSpec,
    total_frames: u32,
) -> Result<(ClipMilestones, Vec<ClipKeyframe>), AppSimError> {
    let (mut cam_center, mut cam_radius) = robust_flock_bounds(world);
    let mut marks = ClipMilestones::default();
    let mut keyframes = Vec::new();
    let denom = total_frames.saturating_sub(1).max(1) as f32;

    for frame_idx in 0..total_frames {
        let clip_t = frame_idx as f32 / (VIDEO_FPS as f32);
        apply_drill_script(spec.drill, frame_idx, clip_t, world, &mut marks)?;
        lockstep.record_frame(frame_idx, clip_t, world)?;
        if frame_idx == 0 || frame_idx % 90 == 0 || frame_idx == total_frames.saturating_sub(1) {
            keyframes.push(ClipKeyframe {
                clip_time_s: clip_t,
                blue: world.observe(Perspective::Blue),
                red: world.observe(Perspective::Red),
                ground_truth: world.observe(Perspective::GroundTruth),
            });
        }
        let u = frame_idx as f32 / denom;
        let ease = 0.5 - 0.5 * (u * std::f32::consts::PI).cos();
        let look = preset_look(world.preset());
        let az = look.cam_azimuth + spec.az_start + (spec.az_end - spec.az_start) * ease;
        let el = spec.el_start + (spec.el_end - spec.el_start) * ease;
        let mut params =
            build_frame_params_at(world, cam_center, cam_radius, az, el, spec.zoom_scale);
        if spec.drill == DrillKind::CounterSwarmDrill {
            params.fog_density *= 0.42;
            params.rim_strength = 1.18;
        }
        pack_mission_frame(world, params.eye_m, trails, visual);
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
            trails.record(world);
        }
        record_rotation_milestones(world, clip_t, &mut marks);
        let (raw_c, raw_r) = robust_flock_bounds(world);
        cam_center = cam_center.lerp(raw_c, CAM_EMA_ALPHA);
        cam_radius += (raw_r - cam_radius) * CAM_EMA_ALPHA;
    }
    Ok((marks, keyframes))
}

#[derive(Default)]
struct ClipMilestones {
    transfer_s: Option<f32>,
    rtb_s: Option<f32>,
    backfill_s: Option<f32>,
    turn_wave_s: Option<f32>,
}

fn apply_drill_script(
    drill: DrillKind,
    frame_idx: u32,
    clip_t: f32,
    world: &mut FlockWorld,
    marks: &mut ClipMilestones,
) -> Result<(), AppSimError> {
    match drill {
        DrillKind::CounterSwarmDrill => {
            if frame_idx == 75 {
                let _ = world
                    .apply_command(&SwarmControlCommand::TransferFraction(TransferFraction {
                        from_cohort: 0,
                        to_cohort: 1,
                        fraction: 0.35,
                        criteria: TransferCriteria::HighestBattery,
                    }))
                    .map_err(map_flock_err)?;
                marks.transfer_s = Some(clip_t);
            } else if frame_idx == 156 {
                let c = world.centroid();
                let _ = world
                    .apply_command(&SwarmControlCommand::TriggerTurnWave(TurnWaveImpulse {
                        origin: c.to_array(),
                        radius_m: 34.0,
                        torque: [0.0, 16.0, 5.5],
                        cohort_filter: Some(0),
                        ttl_s: 1.6,
                    }))
                    .map_err(map_flock_err)?;
                marks.turn_wave_s = Some(clip_t);
            }
        }
        DrillKind::MurmurationFilming => {
            if frame_idx == 60 {
                let c = world.centroid();
                let _ = world
                    .apply_command(&SwarmControlCommand::TriggerTurnWave(TurnWaveImpulse {
                        origin: [c.x + 8.0, c.y, c.z],
                        radius_m: 36.0,
                        torque: [0.0, 18.0, 7.0],
                        cohort_filter: Some(0),
                        ttl_s: 1.8,
                    }))
                    .map_err(map_flock_err)?;
                marks.turn_wave_s = Some(clip_t);
            } else if frame_idx == 150 {
                let c = world.centroid();
                let _ = world
                    .apply_command(&SwarmControlCommand::TransferFraction(TransferFraction {
                        from_cohort: 0,
                        to_cohort: 1,
                        fraction: 0.30,
                        criteria: TransferCriteria::SpatialLasso {
                            center: [c.x + 10.0, c.y, c.z - 6.0],
                            radius_m: 20.0,
                        },
                    }))
                    .map_err(map_flock_err)?;
                marks.transfer_s = Some(clip_t);
            }
        }
    }
    Ok(())
}

fn record_rotation_milestones(world: &FlockWorld, clip_t: f32, marks: &mut ClipMilestones) {
    let Some(c2) = world.c2() else {
        return;
    };
    for ev in c2.event_log() {
        match ev {
            C2Event::RotationRtb { .. } if marks.rtb_s.is_none() => {
                marks.rtb_s = Some(clip_t);
            }
            C2Event::RotationBackfill { .. } if marks.backfill_s.is_none() => {
                marks.backfill_s = Some(clip_t);
            }
            _ => {}
        }
    }
}

fn map_flock_err(err: sim_flock::FlockError) -> AppSimError {
    AppSimError::Screenshot {
        detail: format!("flock C2 command failed: {err}"),
    }
}
