//! Headless `1920×1080` 4× MSAA flocking & schooling visual showcase and CPU/GPU benchmark runner
//! invoked via `--render-flock-showcase <dir>`.

use std::path::Path;
use std::time::Instant;

use serde_json::{Value, json};
use sim_flock::{
    DEFAULT_AGENT_COUNT, FlockMetrics, FlockPreset, FlockWorld, run_scaling_benchmark,
};
use sim_render::{FLOCK_COLOUR_FORMAT, FlockPass, HeadlessGpu};
use tracing::info;

use self::chart::{
    ChartBenchRow, ChartMetricRow, MorphologyTile, compose_2x2_morphologies,
    render_performance_and_metrics_chart,
};
use self::convert::{FlockVisualFrame, build_frame_params, pack_visual_frame, preset_look};
use crate::error::AppSimError;
use crate::gallery::save_png;

mod canvas;
mod chart;
pub(crate) mod convert;
mod stroke_font;

const SHOWCASE_SIZE: [u32; 2] = [1920, 1080];
const SHOWCASE_SEED: u64 = 2026_0519;

struct PresetMetricRecord {
    preset_id: &'static str,
    label: &'static str,
    filename: &'static str,
    agent_count: usize,
    metrics: FlockMetrics,
}

impl PresetMetricRecord {
    fn to_json(&self) -> Value {
        json!({
            "preset_id": self.preset_id,
            "label": self.label,
            "filename": self.filename,
            "agent_count": self.agent_count,
            "metrics": self.metrics,
        })
    }
}

struct ScalingBenchmarkRecord {
    agent_count: usize,
    cpu_mean_step_ms: f64,
    cpu_p95_step_ms: f64,
    cpu_physics_fps: f64,
    gpu_render_ms_1080p: f64,
    combined_fps_1080p: f64,
    state_hash_u64: u64,
}

impl ScalingBenchmarkRecord {
    fn to_json(&self) -> Value {
        json!({
            "agent_count": self.agent_count,
            "cpu_mean_step_ms": self.cpu_mean_step_ms,
            "cpu_p95_step_ms": self.cpu_p95_step_ms,
            "cpu_physics_fps": self.cpu_physics_fps,
            "gpu_render_ms_1080p": self.gpu_render_ms_1080p,
            "combined_fps_1080p": self.combined_fps_1080p,
            "state_hash_u64": self.state_hash_u64,
        })
    }
}

struct BenchmarkReport {
    adapter: String,
    resolution: [u32; 2],
    msaa_samples: u32,
    samples: Vec<ScalingBenchmarkRecord>,
}

impl BenchmarkReport {
    fn to_json(&self) -> Value {
        let samples: Vec<Value> = self
            .samples
            .iter()
            .map(ScalingBenchmarkRecord::to_json)
            .collect();
        json!({
            "adapter": self.adapter,
            "resolution": self.resolution,
            "msaa_samples": self.msaa_samples,
            "samples": samples,
        })
    }
}

struct ShotDef {
    preset: FlockPreset,
    filename: &'static str,
    short_label: &'static str,
    extra_steps: usize,
}

const SHOTS: [ShotDef; 7] = [
    ShotDef {
        preset: FlockPreset::StarlingMurmurationRibbon,
        filename: "01_starling_murmuration_ribbon.png",
        short_label: "STARLING",
        extra_steps: 24,
    },
    ShotDef {
        preset: FlockPreset::StarlingTurnWaveIsm,
        filename: "02_starling_turn_wave_ism.png",
        short_label: "ISM WAVE",
        extra_steps: 18,
    },
    ShotDef {
        preset: FlockPreset::FalconPredatorSplit,
        filename: "03_falcon_predator_split.png",
        short_label: "FALCON",
        extra_steps: 14,
    },
    ShotDef {
        preset: FlockPreset::FishMillingTorus,
        filename: "04_fish_milling_torus_baitball.png",
        short_label: "TORUS",
        extra_steps: 20,
    },
    ShotDef {
        preset: FlockPreset::FishFountainVacuole,
        filename: "05_fish_fountain_vacuole.png",
        short_label: "FOUNTAIN",
        extra_steps: 16,
    },
    ShotDef {
        preset: FlockPreset::FishParallelStream,
        filename: "06_fish_dynamic_parallel_stream.png",
        short_label: "STREAM",
        extra_steps: 20,
    },
    ShotDef {
        preset: FlockPreset::ClassicBoidsBaseline,
        filename: "07_classic_boids_baseline.png",
        short_label: "BOIDS",
        extra_steps: 20,
    },
];

/// Renders all 9 showcase PNGs plus `metrics.json` and `benchmarks.json` into `out_dir`.
pub fn render_flock_showcase(out_dir: &Path) -> Result<usize, AppSimError> {
    std::fs::create_dir_all(out_dir).map_err(|err| AppSimError::Screenshot {
        detail: format!("creating {}: {err}", out_dir.display()),
    })?;
    let gpu = pollster::block_on(HeadlessGpu::new())?;
    let adapter_info = gpu.adapter.get_info();
    let adapter_label = format!("{} ({:?})", adapter_info.name, adapter_info.backend);
    let pass_msaa = pollster::block_on(FlockPass::new(&gpu.device, FLOCK_COLOUR_FORMAT, 4))?;
    let mut target_msaa = pass_msaa.create_target(&gpu.device, SHOWCASE_SIZE)?;
    let mut visual = FlockVisualFrame {
        instances: Vec::new(),
        predators: Vec::new(),
        trails: Vec::new(),
    };

    let mut records = Vec::with_capacity(SHOTS.len());
    let mut chart_metrics = Vec::with_capacity(SHOTS.len());
    let mut saved_tiles: [Option<(String, String, Vec<u8>)>; 4] = [None, None, None, None];

    for shot in &SHOTS {
        let (rgba, metrics) =
            render_one_shot(&gpu, &pass_msaa, &mut target_msaa, &mut visual, shot)?;
        save_png(&out_dir.join(shot.filename), SHOWCASE_SIZE, rgba.clone())?;
        info!(
            file = shot.filename,
            p = format_args!("{:.3}", metrics.polarization),
            m = format_args!("{:.3}", metrics.milling_rotation),
            nnd = format_args!("{:.2}", metrics.mean_nearest_neighbor_m),
            "rendered flock showcase shot"
        );
        capture_tile(&mut saved_tiles, shot.preset, &metrics, rgba);
        chart_metrics.push(ChartMetricRow {
            label: shot.short_label.to_owned(),
            polarization: metrics.polarization,
            milling: metrics.milling_rotation,
            nnd_m: metrics.mean_nearest_neighbor_m,
        });
        records.push(PresetMetricRecord {
            preset_id: shot.preset.id(),
            label: shot.preset.label(),
            filename: shot.filename,
            agent_count: DEFAULT_AGENT_COUNT,
            metrics,
        });
    }

    // 08: 2×2 morphology comparison composite.
    write_comparison_grid(out_dir, &saved_tiles)?;

    // Measure real CPU physics + GPU render scaling at 1920×1080 across 1k..32k agents.
    let (bench_report, chart_bench) = run_full_benchmarks(
        &gpu,
        &pass_msaa,
        &mut target_msaa,
        &mut visual,
        &adapter_label,
    )?;

    // 09: Performance scaling & order-parameter chart PNG.
    let chart_rgba =
        render_performance_and_metrics_chart(&chart_bench, &chart_metrics, &adapter_label);
    save_png(
        &out_dir.join("09_performance_and_metrics.png"),
        SHOWCASE_SIZE,
        chart_rgba,
    )?;

    let metric_json = Value::Array(records.iter().map(PresetMetricRecord::to_json).collect());
    write_json(&out_dir.join("metrics.json"), &metric_json)?;
    write_json(&out_dir.join("benchmarks.json"), &bench_report.to_json())?;
    gpu.check_device()?;
    Ok(9)
}

fn render_one_shot(
    gpu: &HeadlessGpu,
    pass_msaa: &FlockPass,
    target_msaa: &mut sim_render::FlockTarget,
    visual: &mut FlockVisualFrame,
    shot: &ShotDef,
) -> Result<(Vec<u8>, FlockMetrics), AppSimError> {
    let mut world =
        FlockWorld::new(shot.preset, DEFAULT_AGENT_COUNT, SHOWCASE_SEED).map_err(|err| {
            AppSimError::Screenshot {
                detail: format!("flock init {}: {err}", shot.preset.id()),
            }
        })?;
    for _ in 0..shot.extra_steps {
        world.step(1.0 / 60.0);
    }
    let metrics = world.compute_metrics();
    let look = preset_look(shot.preset);
    let params = build_frame_params(&world, look.cam_azimuth, look.cam_elevation, 1.0);
    pack_visual_frame(&world, params.eye_m, visual);
    let rgba = pass_msaa.render_offscreen(
        &gpu.device,
        &gpu.queue,
        target_msaa,
        &params,
        &visual.instances,
        &visual.predators,
        &visual.trails,
    )?;
    Ok((rgba, metrics))
}

fn capture_tile(
    slots: &mut [Option<(String, String, Vec<u8>)>; 4],
    preset: FlockPreset,
    metrics: &FlockMetrics,
    rgba: Vec<u8>,
) {
    let slot_info = match preset {
        FlockPreset::ClassicBoidsBaseline => Some((0, "CLASSIC BOIDS BASELINE (1987)")),
        FlockPreset::StarlingMurmurationRibbon => {
            Some((1, "STARLING MURMURATION RIBBON (K=7 + ISM)"))
        }
        FlockPreset::FishMillingTorus => Some((2, "COUZIN MILLING TORUS (300 DEG FOV)")),
        FlockPreset::FishFountainVacuole => Some((3, "PREDATOR FOUNTAIN VACUOLE")),
        _ => None,
    };
    let Some((idx, title)) = slot_info else {
        return;
    };
    let subtitle = match metrics.predator_vacuole_radius_m {
        Some(vr) => format!(
            "P={:.2}  M={:.2}  VACUOLE={:.1}M  NND={:.2}M",
            metrics.polarization, metrics.milling_rotation, vr, metrics.mean_nearest_neighbor_m
        ),
        None => format!(
            "P={:.2}  M={:.2}  NND={:.2}M  SPD={:.1}M/S",
            metrics.polarization,
            metrics.milling_rotation,
            metrics.mean_nearest_neighbor_m,
            metrics.mean_speed_mps
        ),
    };
    if let Some(slot) = slots.get_mut(idx) {
        *slot = Some((title.to_owned(), subtitle, rgba));
    }
}

fn write_comparison_grid(
    out_dir: &Path,
    slots: &[Option<(String, String, Vec<u8>)>; 4],
) -> Result<(), AppSimError> {
    let [Some(a), Some(b), Some(c), Some(d)] = slots else {
        return Err(AppSimError::Screenshot {
            detail: "missing panel for 2x2 comparison grid".to_owned(),
        });
    };
    let tiles = [
        MorphologyTile {
            title: &a.0,
            subtitle: &a.1,
            rgba: &a.2,
            width: SHOWCASE_SIZE[0],
            height: SHOWCASE_SIZE[1],
        },
        MorphologyTile {
            title: &b.0,
            subtitle: &b.1,
            rgba: &b.2,
            width: SHOWCASE_SIZE[0],
            height: SHOWCASE_SIZE[1],
        },
        MorphologyTile {
            title: &c.0,
            subtitle: &c.1,
            rgba: &c.2,
            width: SHOWCASE_SIZE[0],
            height: SHOWCASE_SIZE[1],
        },
        MorphologyTile {
            title: &d.0,
            subtitle: &d.1,
            rgba: &d.2,
            width: SHOWCASE_SIZE[0],
            height: SHOWCASE_SIZE[1],
        },
    ];
    let grid = compose_2x2_morphologies(&tiles);
    save_png(
        &out_dir.join("08_comparison_2x2_morphologies.png"),
        SHOWCASE_SIZE,
        grid,
    )
}

fn run_full_benchmarks(
    gpu: &HeadlessGpu,
    pass: &FlockPass,
    target: &mut sim_render::FlockTarget,
    visual: &mut FlockVisualFrame,
    adapter_label: &str,
) -> Result<(BenchmarkReport, Vec<ChartBenchRow>), AppSimError> {
    let cpu_samples = run_scaling_benchmark();
    let mut records = Vec::with_capacity(cpu_samples.len());
    let mut chart_rows = Vec::with_capacity(cpu_samples.len());
    let look = preset_look(FlockPreset::StarlingMurmurationRibbon);

    for sample in &cpu_samples {
        let (record, chart) = measure_benchmark_sample(gpu, pass, target, visual, &look, sample)?;
        records.push(record);
        chart_rows.push(chart);
    }

    Ok((
        BenchmarkReport {
            adapter: adapter_label.to_owned(),
            resolution: SHOWCASE_SIZE,
            msaa_samples: 4,
            samples: records,
        },
        chart_rows,
    ))
}

fn measure_benchmark_sample(
    gpu: &HeadlessGpu,
    pass: &FlockPass,
    target: &mut sim_render::FlockTarget,
    visual: &mut FlockVisualFrame,
    look: &convert::PresetLook,
    sample: &sim_flock::BenchmarkSample,
) -> Result<(ScalingBenchmarkRecord, ChartBenchRow), AppSimError> {
    let preset = FlockPreset::StarlingMurmurationRibbon;
    let mut world =
        FlockWorld::with_params(preset, preset.default_params(), sample.agent_count, 42).map_err(
            |err| AppSimError::Screenshot {
                detail: format!("benchmark init {}: {err}", sample.agent_count),
            },
        )?;
    for _ in 0..8 {
        world.step(1.0 / 60.0);
    }
    let params = build_frame_params(&world, look.cam_azimuth, look.cam_elevation, 1.0);
    pack_visual_frame(&world, params.eye_m, visual);
    // Warm up GPU pipeline & instance buffer growth.
    for _ in 0..3 {
        encode_and_wait(gpu, pass, target, &params, visual)?;
    }
    let iters = if sample.agent_count >= 16_000 {
        10_u32
    } else {
        18_u32
    };
    let t0 = Instant::now();
    for _ in 0..iters {
        encode_and_wait(gpu, pass, target, &params, visual)?;
    }
    let gpu_ms = (t0.elapsed().as_secs_f64() * 1_000.0) / f64::from(iters);
    let total_ms = sample.mean_step_ms + gpu_ms;
    let combined_fps = if total_ms > 1e-6 {
        1_000.0 / total_ms
    } else {
        0.0
    };
    info!(
        n = sample.agent_count,
        cpu_ms = format_args!("{:.3}", sample.mean_step_ms),
        gpu_ms = format_args!("{:.3}", gpu_ms),
        fps = format_args!("{:.1}", combined_fps),
        "measured flock CPU+GPU scaling"
    );
    Ok((
        ScalingBenchmarkRecord {
            agent_count: sample.agent_count,
            cpu_mean_step_ms: sample.mean_step_ms,
            cpu_p95_step_ms: sample.p95_step_ms,
            cpu_physics_fps: sample.physics_fps,
            gpu_render_ms_1080p: gpu_ms,
            combined_fps_1080p: combined_fps,
            state_hash_u64: sample.state_hash_u64,
        },
        ChartBenchRow {
            count: sample.agent_count,
            cpu_step_ms: sample.mean_step_ms,
            gpu_render_ms: gpu_ms,
            total_fps: combined_fps,
        },
    ))
}

fn encode_and_wait(
    gpu: &HeadlessGpu,
    pass: &FlockPass,
    target: &mut sim_render::FlockTarget,
    params: &sim_render::FlockFrameParams,
    visual: &FlockVisualFrame,
) -> Result<(), AppSimError> {
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("flock gpu bench"),
        });
    pass.encode_pass(
        &gpu.device,
        &gpu.queue,
        &mut encoder,
        target,
        params,
        &visual.instances,
        &visual.predators,
        &visual.trails,
    );
    gpu.queue.submit([encoder.finish()]);
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|err| AppSimError::Screenshot {
            detail: err.to_string(),
        })?;
    Ok(())
}

fn write_json(path: &Path, value: &Value) -> Result<(), AppSimError> {
    let text = serde_json::to_string_pretty(value).map_err(|err| AppSimError::Screenshot {
        detail: format!("serializing {}: {err}", path.display()),
    })?;
    std::fs::write(path, text).map_err(|err| AppSimError::Screenshot {
        detail: format!("writing {}: {err}", path.display()),
    })
}
