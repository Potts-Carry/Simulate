//! Shared conversion from `sim-flock` worlds into decoupled `sim-render` POD instances,
//! tapered predator wake ribbons, and preset-tuned atmospheric lighting/camera framing.

use glam::Vec3;
use sim_flock::{DomainKind, FlockPreset, FlockWorld, PredatorState};
use sim_render::{
    FlockBackdropMode, FlockBodyKind, FlockFrameParams, FlockInstance, FlockTrailVertex,
};

/// Packed frame payload ready for [`sim_render::FlockPass::encode_pass`].
pub struct FlockVisualFrame {
    /// Primary flock or school silhouette instances.
    pub instances: Vec<FlockInstance>,
    /// Active predator silhouette instances (`0` or `1`).
    pub predators: Vec<FlockInstance>,
    /// Translucent wake ribbon triangles following the predator.
    pub trails: Vec<FlockTrailVertex>,
}

/// Visual preset metadata used by both showcase captures and the interactive demo.
#[derive(Clone, Copy, Debug)]
pub struct PresetLook {
    /// Primary mesh silhouette family.
    pub body_kind: FlockBodyKind,
    /// Procedural background mode.
    pub backdrop: FlockBackdropMode,
    /// Individual instance scale factor (visual readability at 1920×1080).
    pub agent_scale: f32,
    /// Predator instance scale factor.
    pub predator_scale: f32,
    /// Exponential atmospheric / pelagic fog density (`1 / metres`).
    pub fog_density: f32,
    /// Wing-flap / caudal undulation amplitude.
    pub flap_amp: f32,
    /// Fresnel rim strength.
    pub rim_strength: f32,
    /// Exposure multiplier.
    pub exposure: f32,
    /// Default camera azimuth (radians around `+Y`).
    pub cam_azimuth: f32,
    /// Default camera elevation (radians above horizon).
    pub cam_elevation: f32,
    /// Distance multiplier relative to robust flock half-span.
    pub cam_dist_scale: f32,
    /// Sun / ocean surface light direction (normalized on shader side).
    pub sun_dir: Vec3,
    /// Directional light intensity.
    pub sun_intensity: f32,
}

/// Returns the tuned artistic look and camera composition for `preset`.
#[must_use]
pub fn preset_look(preset: FlockPreset) -> PresetLook {
    match preset {
        FlockPreset::StarlingMurmurationRibbon
        | FlockPreset::StarlingTurnWaveIsm
        | FlockPreset::FalconPredatorSplit
        | FlockPreset::ClassicBoidsBaseline => avian_or_lab_look(preset),
        FlockPreset::FishMillingTorus
        | FlockPreset::FishFountainVacuole
        | FlockPreset::FishParallelStream => aquatic_look(preset),
    }
}

fn avian_or_lab_look(preset: FlockPreset) -> PresetLook {
    match preset {
        FlockPreset::StarlingMurmurationRibbon => PresetLook {
            body_kind: FlockBodyKind::AvianChevron,
            backdrop: FlockBackdropMode::AvianDuskSky,
            agent_scale: 0.44,
            predator_scale: 1.15,
            fog_density: 0.0038,
            flap_amp: 0.22,
            rim_strength: 0.90,
            exposure: 1.05,
            cam_azimuth: 0.34,
            cam_elevation: -0.05,
            cam_dist_scale: 1.98,
            sun_dir: Vec3::new(-0.32, 0.16, -0.93).normalize(),
            sun_intensity: 1.35,
        },
        FlockPreset::StarlingTurnWaveIsm => PresetLook {
            body_kind: FlockBodyKind::AvianChevron,
            backdrop: FlockBackdropMode::AvianDuskSky,
            agent_scale: 0.42,
            predator_scale: 1.10,
            fog_density: 0.0034,
            flap_amp: 0.20,
            rim_strength: 1.00,
            exposure: 1.05,
            cam_azimuth: 0.22,
            cam_elevation: 0.16,
            cam_dist_scale: 1.48,
            sun_dir: Vec3::new(-0.38, 0.24, -0.89).normalize(),
            sun_intensity: 1.45,
        },
        FlockPreset::FalconPredatorSplit => PresetLook {
            body_kind: FlockBodyKind::AvianChevron,
            backdrop: FlockBackdropMode::AvianDuskSky,
            agent_scale: 0.44,
            predator_scale: 1.55,
            fog_density: 0.0036,
            flap_amp: 0.24,
            rim_strength: 0.95,
            exposure: 1.05,
            cam_azimuth: 0.16,
            cam_elevation: 0.06,
            cam_dist_scale: 1.92,
            sun_dir: Vec3::new(-0.26, 0.20, -0.94).normalize(),
            sun_intensity: 1.40,
        },
        _ => PresetLook {
            body_kind: FlockBodyKind::AvianChevron,
            backdrop: FlockBackdropMode::CleanLab,
            agent_scale: 0.42,
            predator_scale: 1.25,
            fog_density: 0.0040,
            flap_amp: 0.16,
            rim_strength: 0.85,
            exposure: 1.08,
            cam_azimuth: 0.62,
            cam_elevation: 0.24,
            cam_dist_scale: 2.04,
            sun_dir: Vec3::new(0.45, 0.62, 0.64).normalize(),
            sun_intensity: 1.35,
        },
    }
}

fn aquatic_look(preset: FlockPreset) -> PresetLook {
    match preset {
        FlockPreset::FishMillingTorus => PresetLook {
            body_kind: FlockBodyKind::AquaticFusiform,
            backdrop: FlockBackdropMode::PelagicOcean,
            agent_scale: 0.36,
            predator_scale: 1.05,
            fog_density: 0.0145,
            flap_amp: 0.26,
            rim_strength: 1.15,
            exposure: 1.12,
            cam_azimuth: 0.42,
            cam_elevation: 0.86,
            cam_dist_scale: 2.02,
            sun_dir: Vec3::new(0.28, 0.88, -0.38).normalize(),
            sun_intensity: 1.65,
        },
        FlockPreset::FishFountainVacuole => PresetLook {
            body_kind: FlockBodyKind::AquaticFusiform,
            backdrop: FlockBackdropMode::PelagicOcean,
            agent_scale: 0.35,
            predator_scale: 1.28,
            fog_density: 0.0135,
            flap_amp: 0.28,
            rim_strength: 1.20,
            exposure: 1.12,
            cam_azimuth: 0.0,
            cam_elevation: 1.02,
            cam_dist_scale: 1.75,
            sun_dir: Vec3::new(0.22, 0.90, -0.38).normalize(),
            sun_intensity: 1.70,
        },
        _ => PresetLook {
            body_kind: FlockBodyKind::AquaticFusiform,
            backdrop: FlockBackdropMode::PelagicOcean,
            agent_scale: 0.36,
            predator_scale: 1.05,
            fog_density: 0.0130,
            flap_amp: 0.30,
            rim_strength: 1.18,
            exposure: 1.12,
            cam_azimuth: -0.52,
            cam_elevation: 0.36,
            cam_dist_scale: 1.50,
            sun_dir: Vec3::new(0.32, 0.86, -0.40).normalize(),
            sun_intensity: 1.65,
        },
    }
}

/// Computes robust `(center, radius)` covering roughly the 5th..95th percentile extent of the flock.
#[must_use]
pub fn robust_flock_bounds(world: &FlockWorld) -> (Vec3, f32) {
    let b = world.buffers();
    let n = b.len();
    if n == 0 {
        return (Vec3::ZERO, 20.0);
    }
    let stride = (n / 1024).max(1);
    let mut xs = Vec::with_capacity(n / stride + 1);
    let mut ys = Vec::with_capacity(n / stride + 1);
    let mut zs = Vec::with_capacity(n / stride + 1);
    for i in (0..n).step_by(stride) {
        if let (Some(&x), Some(&y), Some(&z)) = (b.pos_x.get(i), b.pos_y.get(i), b.pos_z.get(i)) {
            xs.push(x);
            ys.push(y);
            zs.push(z);
        }
    }
    xs.sort_by(f32::total_cmp);
    ys.sort_by(f32::total_cmp);
    zs.sort_by(f32::total_cmp);
    let quantile = |v: &[f32], q: f32| -> f32 {
        if v.is_empty() {
            return 0.0;
        }
        let idx = ((v.len().saturating_sub(1)) as f32 * q).round() as usize;
        v.get(idx).copied().unwrap_or(0.0)
    };
    let min_v = Vec3::new(
        quantile(&xs, 0.04),
        quantile(&ys, 0.04),
        quantile(&zs, 0.04),
    );
    let max_v = Vec3::new(
        quantile(&xs, 0.96),
        quantile(&ys, 0.96),
        quantile(&zs, 0.96),
    );
    let center = (min_v + max_v) * 0.5;
    let half = (max_v - min_v) * 0.5;
    let radius = half.x.max(half.y).max(half.z).max(8.0);
    (center, radius)
}

/// Builds a framed camera and lighting descriptor centered on `world`.
#[must_use]
pub fn build_frame_params(
    world: &FlockWorld,
    azimuth_rad: f32,
    elevation_rad: f32,
    zoom_scale: f32,
) -> FlockFrameParams {
    let (center, radius) = robust_flock_bounds(world);
    build_frame_params_at(
        world,
        center,
        radius,
        azimuth_rad,
        elevation_rad,
        zoom_scale,
    )
}

/// Builds a framed camera and lighting descriptor around a pre-smoothed `(center, radius)`.
#[must_use]
pub fn build_frame_params_at(
    world: &FlockWorld,
    center: Vec3,
    radius: f32,
    azimuth_rad: f32,
    elevation_rad: f32,
    zoom_scale: f32,
) -> FlockFrameParams {
    let look = preset_look(world.preset());
    let fov_y_rad = 42.0_f32.to_radians();
    let dist = (radius / (fov_y_rad * 0.5).tan()) * 0.62 * look.cam_dist_scale * zoom_scale;
    let clamped_el = elevation_rad.clamp(-1.35, 1.48);
    let offset = Vec3::new(
        clamped_el.cos() * azimuth_rad.sin(),
        clamped_el.sin(),
        clamped_el.cos() * azimuth_rad.cos(),
    ) * dist;
    FlockFrameParams {
        eye_m: center + offset,
        target_m: center,
        up_hint: Vec3::Y,
        fov_y_rad,
        z_near_m: 0.25,
        sun_dir: look.sun_dir,
        fog_density: look.fog_density,
        fog_color: None,
        ambient_color: None,
        sun_intensity: look.sun_intensity,
        flap_amp: look.flap_amp,
        rim_strength: look.rim_strength,
        exposure: look.exposure,
        time_s: world.time_s(),
        body_kind: look.body_kind,
        backdrop: look.backdrop,
    }
}

/// Packs camera-relative instances, predator silhouette, and tapered wake trail into `out`.
pub fn pack_visual_frame(world: &FlockWorld, eye_m: Vec3, out: &mut FlockVisualFrame) {
    let preset = world.preset();
    let look = preset_look(preset);
    let b = world.buffers();
    let n = b.len();

    out.instances.clear();
    out.instances.reserve(n);
    for i in 0..n {
        let (
            Some(&px),
            Some(&py),
            Some(&pz),
            Some(&vx),
            Some(&vy),
            Some(&vz),
            Some(&ux),
            Some(&uy),
            Some(&uz),
            Some(&bank),
            Some(&phase),
            Some(&agit),
            Some(&burst),
        ) = (
            b.pos_x.get(i),
            b.pos_y.get(i),
            b.pos_z.get(i),
            b.vel_x.get(i),
            b.vel_y.get(i),
            b.vel_z.get(i),
            b.up_x.get(i),
            b.up_y.get(i),
            b.up_z.get(i),
            b.bank_rad.get(i),
            b.phase.get(i),
            b.agitation.get(i),
            b.burst_timer.get(i),
        )
        else {
            continue;
        };
        let fwd = Vec3::new(vx, vy, vz).normalize_or(Vec3::Z);
        let [r, g, b] = agent_color(preset, i, bank, agit, burst);
        // `sim-flock` already rolls `up_x/y/z` by `bank_rad`, so pass `0.0` to avoid double-rolling.
        out.instances.push(FlockInstance {
            pos_rel: [px - eye_m.x, py - eye_m.y, pz - eye_m.z],
            scale: look.agent_scale * size_jitter(i),
            forward: fwd.to_array(),
            bank_rad: 0.0,
            up: [ux, uy, uz],
            phase,
            color_rgba: [r, g, b, 1.0],
        });
    }

    out.predators.clear();
    out.trails.clear();
    if let Some(pred) = world.predator() {
        let fwd = pred.vel.normalize_or(Vec3::X);
        let pred_col = match preset.domain() {
            DomainKind::Avian => [0.58, 0.08, 0.06, 1.0],
            DomainKind::Aquatic => [0.72, 0.14, 0.10, 1.0],
        };
        out.predators.push(FlockInstance {
            pos_rel: (pred.pos - eye_m).to_array(),
            scale: look.predator_scale,
            forward: fwd.to_array(),
            bank_rad: 0.0,
            up: pred.up.to_array(),
            phase: world.time_s() * 9.0,
            color_rgba: pred_col,
        });
        append_predator_trail(pred, eye_m, preset.domain(), &mut out.trails);
    }
}

fn size_jitter(idx: usize) -> f32 {
    let h = ((idx as u32).wrapping_mul(2_654_435_761) >> 24) as f32 / 255.0;
    0.88 + h * 0.24
}

fn agent_color(preset: FlockPreset, idx: usize, bank: f32, agit: f32, burst: f32) -> [f32; 3] {
    let jitter = (((idx as u32).wrapping_mul(1_597_334_677) >> 24) as f32 / 255.0) - 0.5;
    match preset {
        FlockPreset::StarlingMurmurationRibbon => {
            let b_tint = bank.abs().min(1.2) / 1.2;
            [
                0.042 + 0.032 * b_tint + 0.008 * jitter,
                0.038 + 0.022 * b_tint + 0.006 * jitter,
                0.056 + 0.018 * (1.0 - b_tint) + 0.008 * jitter,
            ]
        }
        FlockPreset::StarlingTurnWaveIsm => {
            // Subtle bronze-amber flash right along the travelling ISM turn-wave crest.
            let crest = ((bank.abs() - 0.16) / 0.55).clamp(0.0, 1.0);
            [
                0.045 + 0.34 * crest + 0.006 * jitter,
                0.044 + 0.15 * crest + 0.006 * jitter,
                0.068 + 0.05 * crest + 0.008 * jitter,
            ]
        }
        FlockPreset::FalconPredatorSplit => {
            let wave = agit.clamp(0.0, 1.0);
            [
                0.042 + 0.24 * wave + 0.006 * jitter,
                0.038 + 0.08 * wave + 0.006 * jitter,
                0.058 + 0.03 * (1.0 - wave),
            ]
        }
        FlockPreset::FishMillingTorus => [
            0.34 + 0.08 * jitter,
            0.62 + 0.09 * jitter,
            0.74 + 0.08 * jitter,
        ],
        FlockPreset::FishFountainVacuole => {
            let evade = agit.clamp(0.0, 1.0);
            [
                0.36 + 0.24 * evade + 0.06 * jitter,
                0.65 + 0.18 * evade + 0.06 * jitter,
                0.76 + 0.12 * evade + 0.06 * jitter,
            ]
        }
        FlockPreset::FishParallelStream => {
            let kick = (1.0 - burst.clamp(0.0, 1.0)).powi(3);
            [
                0.30 + 0.26 * kick + 0.05 * jitter,
                0.56 + 0.22 * kick + 0.05 * jitter,
                0.72 + 0.14 * kick + 0.05 * jitter,
            ]
        }
        FlockPreset::ClassicBoidsBaseline => [
            0.36 + 0.08 * jitter,
            0.49 + 0.08 * jitter,
            0.68 + 0.08 * jitter,
        ],
    }
}

fn append_predator_trail(
    pred: &PredatorState,
    eye_m: Vec3,
    domain: DomainKind,
    out: &mut Vec<FlockTrailVertex>,
) {
    let pts = pred.trail_points();
    if pts.len() < 2 {
        return;
    }
    let ([br, bg, bb], max_half_w, max_alpha) = match domain {
        DomainKind::Avian => ([0.95, 0.24, 0.14], 0.42_f32, 0.62_f32),
        DomainKind::Aquatic => ([0.98, 0.34, 0.24], 0.46_f32, 0.68_f32),
    };
    let mut prev: Option<(Vec3, Vec3, [f32; 4])> = None;
    for pt in &pts {
        let life = (1.0 - pt.age_norm).clamp(0.0, 1.0);
        let rel = pt.pos - eye_m;
        let to_cam = (-rel).normalize_or(Vec3::Y);
        let side = pt.forward.cross(to_cam).normalize_or(Vec3::Z);
        let half_w = max_half_w * (0.15 + 0.85 * life);
        let col = [br, bg * (0.65 + 0.35 * life), bb, max_alpha * life * life];
        let left = rel - side * half_w;
        let right = rel + side * half_w;
        if let Some((pl, pr, pcol)) = prev {
            out.push(FlockTrailVertex {
                pos_rel: pl.to_array(),
                color_rgba: pcol,
            });
            out.push(FlockTrailVertex {
                pos_rel: pr.to_array(),
                color_rgba: pcol,
            });
            out.push(FlockTrailVertex {
                pos_rel: right.to_array(),
                color_rgba: col,
            });
            out.push(FlockTrailVertex {
                pos_rel: pl.to_array(),
                color_rgba: pcol,
            });
            out.push(FlockTrailVertex {
                pos_rel: right.to_array(),
                color_rgba: col,
            });
            out.push(FlockTrailVertex {
                pos_rel: left.to_array(),
                color_rgba: col,
            });
        }
        prev = Some((left, right, col));
    }
}
