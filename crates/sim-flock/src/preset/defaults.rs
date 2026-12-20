//! Default tuned parameter constructors for each [`FlockPreset`].

use glam::Vec3;

use crate::preset::{FlockParams, FlockPreset, InteractionMode, PredatorMode};

/// Returns the default biological parameter set for `preset`.
#[must_use]
pub fn params_for(preset: FlockPreset) -> FlockParams {
    match preset {
        FlockPreset::StarlingMurmurationRibbon => starling_ribbon_params(),
        FlockPreset::StarlingTurnWaveIsm => starling_ism_params(),
        FlockPreset::FalconPredatorSplit => falcon_split_params(),
        FlockPreset::FishMillingTorus => fish_torus_params(),
        FlockPreset::FishFountainVacuole => fish_fountain_params(),
        FlockPreset::FishParallelStream => fish_stream_params(),
        FlockPreset::ClassicBoidsBaseline => classic_boids_params(),
    }
}

fn starling_ribbon_params() -> FlockParams {
    FlockParams {
        interaction: InteractionMode::Topological { k: 7 },
        speed_min: 7.0,
        speed_cruise: 11.5,
        speed_max: 16.5,
        speed_relax_s: 0.45,
        sep_radius_m: 1.45,
        align_radius_m: 6.0,
        cohesion_radius_m: 8.0,
        sep_weight: 5.4,
        align_weight: 6.4,
        cohesion_weight: 2.45,
        fov_cos: -0.766, // ~280 deg FOV (80 deg blind rear)
        max_turn_rate_rad_s: 4.6,
        max_accel_mps2: 26.0,
        ism_inertia: 0.22,
        ism_damping: 2.1,
        ism_align_j: 5.2,
        bank_gain: 0.22,
        bank_response: 7.5,
        lift_gain: 0.55,
        drag_coeff: 0.14,
        boundary_center: Vec3::ZERO,
        boundary_half_extents: Vec3::new(38.0, 14.0, 26.0),
        boundary_weight: 3.4,
        torus_radius_m: 0.0,
        torus_band_m: 0.0,
        torus_swirl_weight: 0.0,
        burst_coast_enabled: false,
        burst_period_s: 0.0,
        dipolar_weight: 0.0,
        predator_mode: PredatorMode::None,
        predator_detect_radius_m: 14.0,
        predator_avoid_weight: 18.0,
        predator_speed_mps: 28.0,
        noise_strength: 0.35,
        wave_pulse_enabled: false,
        cell_size_m: 2.4,
        warmup_steps: 220,
        warmup_dt_s: 1.0 / 60.0,
    }
}

fn starling_ism_params() -> FlockParams {
    let mut p = starling_ribbon_params();
    p.sep_radius_m = 1.35;
    p.sep_weight = 5.4;
    p.align_weight = 5.2;
    p.cohesion_weight = 1.9;
    p.ism_inertia = 0.72;
    p.ism_damping = 0.42; // underdamped eta/chi ~ 0.58 s^-1 per Cavagna/Attanasi ISM
    p.ism_align_j = 12.5;
    p.bank_gain = 0.32;
    p.bank_response = 9.0;
    p.max_turn_rate_rad_s = 6.2;
    p.boundary_half_extents = Vec3::new(42.0, 10.0, 28.0);
    p.boundary_weight = 2.0;
    p.noise_strength = 0.10;
    p.wave_pulse_enabled = true;
    p.warmup_steps = 85;
    p.cell_size_m = 2.2;
    p
}

fn falcon_split_params() -> FlockParams {
    let mut p = starling_ribbon_params();
    p.sep_radius_m = 1.35;
    p.sep_weight = 5.2;
    p.align_weight = 3.8;
    p.cohesion_weight = 2.7;
    p.speed_cruise = 12.0;
    p.speed_max = 22.0;
    p.max_turn_rate_rad_s = 10.5;
    p.max_accel_mps2 = 68.0;
    p.ism_inertia = 0.16;
    p.ism_damping = 2.4;
    p.ism_align_j = 5.5;
    p.bank_gain = 0.25;
    p.boundary_half_extents = Vec3::new(34.0, 16.0, 24.0);
    p.boundary_weight = 2.8;
    p.predator_mode = PredatorMode::FalconDive;
    p.predator_detect_radius_m = 20.0;
    p.predator_avoid_weight = 56.0;
    p.predator_speed_mps = 32.0;
    p.noise_strength = 0.18;
    p.warmup_steps = 110;
    p.cell_size_m = 2.2;
    p
}

fn fish_torus_params() -> FlockParams {
    FlockParams {
        interaction: InteractionMode::MetricCouzin,
        speed_min: 1.8,
        speed_cruise: 2.8,
        speed_max: 4.0,
        speed_relax_s: 0.35,
        sep_radius_m: 0.85,
        align_radius_m: 3.1,
        cohesion_radius_m: 5.8,
        sep_weight: 5.2,
        align_weight: 3.6,
        cohesion_weight: 3.2,
        fov_cos: -0.866_025_4, // 300 deg visual field (60 deg blind rear cone)
        max_turn_rate_rad_s: 3.4,
        max_accel_mps2: 12.0,
        ism_inertia: 0.0,
        ism_damping: 0.0,
        ism_align_j: 0.0,
        bank_gain: 0.10,
        bank_response: 5.0,
        lift_gain: 0.0,
        drag_coeff: 0.0,
        boundary_center: Vec3::ZERO,
        boundary_half_extents: Vec3::new(22.0, 6.5, 22.0),
        boundary_weight: 4.0,
        torus_radius_m: 11.2,
        torus_band_m: 3.4,
        torus_swirl_weight: 2.6,
        burst_coast_enabled: false,
        burst_period_s: 0.0,
        dipolar_weight: 0.25,
        predator_mode: PredatorMode::None,
        predator_detect_radius_m: 8.5,
        predator_avoid_weight: 16.0,
        predator_speed_mps: 9.0,
        noise_strength: 0.14,
        wave_pulse_enabled: false,
        cell_size_m: 3.2,
        warmup_steps: 240,
        warmup_dt_s: 1.0 / 60.0,
    }
}

fn fish_fountain_params() -> FlockParams {
    FlockParams {
        interaction: InteractionMode::MetricCouzin,
        speed_min: 2.4,
        speed_cruise: 3.8,
        speed_max: 6.4,
        speed_relax_s: 0.30,
        sep_radius_m: 0.85,
        align_radius_m: 3.4,
        cohesion_radius_m: 6.2,
        sep_weight: 5.4,
        align_weight: 6.8,
        cohesion_weight: 2.5,
        fov_cos: -0.866_025_4, // 300 deg FOV
        max_turn_rate_rad_s: 5.6,
        max_accel_mps2: 20.0,
        ism_inertia: 0.0,
        ism_damping: 0.0,
        ism_align_j: 0.0,
        bank_gain: 0.12,
        bank_response: 6.5,
        lift_gain: 0.0,
        drag_coeff: 0.0,
        boundary_center: Vec3::ZERO,
        boundary_half_extents: Vec3::new(34.0, 5.5, 16.0),
        boundary_weight: 2.0,
        torus_radius_m: 0.0,
        torus_band_m: 0.0,
        torus_swirl_weight: 0.0,
        burst_coast_enabled: false,
        burst_period_s: 0.0,
        dipolar_weight: 0.65,
        predator_mode: PredatorMode::PelagicSlash,
        predator_detect_radius_m: 12.5,
        predator_avoid_weight: 18.0,
        predator_speed_mps: 11.5,
        noise_strength: 0.08,
        wave_pulse_enabled: false,
        cell_size_m: 3.0,
        warmup_steps: 95,
        warmup_dt_s: 1.0 / 60.0,
    }
}

fn fish_stream_params() -> FlockParams {
    FlockParams {
        interaction: InteractionMode::MetricCouzin,
        speed_min: 2.8,
        speed_cruise: 4.1,
        speed_max: 5.8,
        speed_relax_s: 0.55,
        sep_radius_m: 0.90,
        align_radius_m: 4.4,
        cohesion_radius_m: 7.0,
        sep_weight: 4.8,
        align_weight: 7.6,
        cohesion_weight: 2.2,
        fov_cos: -0.866_025_4, // 300 deg FOV
        max_turn_rate_rad_s: 3.4,
        max_accel_mps2: 14.0,
        ism_inertia: 0.0,
        ism_damping: 0.0,
        ism_align_j: 0.0,
        bank_gain: 0.08,
        bank_response: 5.0,
        lift_gain: 0.0,
        drag_coeff: 0.0,
        boundary_center: Vec3::ZERO,
        boundary_half_extents: Vec3::new(40.0, 5.8, 11.0),
        boundary_weight: 2.2,
        torus_radius_m: 0.0,
        torus_band_m: 0.0,
        torus_swirl_weight: 0.0,
        burst_coast_enabled: true,
        burst_period_s: 0.65,
        dipolar_weight: 1.85,
        predator_mode: PredatorMode::None,
        predator_detect_radius_m: 9.0,
        predator_avoid_weight: 16.0,
        predator_speed_mps: 10.0,
        noise_strength: 0.06,
        wave_pulse_enabled: false,
        cell_size_m: 3.0,
        warmup_steps: 210,
        warmup_dt_s: 1.0 / 60.0,
    }
}

fn classic_boids_params() -> FlockParams {
    FlockParams {
        interaction: InteractionMode::MetricBoids,
        speed_min: 5.5,
        speed_cruise: 9.5,
        speed_max: 13.5,
        speed_relax_s: 0.85,
        sep_radius_m: 2.2,
        align_radius_m: 5.4,
        cohesion_radius_m: 6.8,
        sep_weight: 4.5,
        align_weight: 1.9,
        cohesion_weight: 1.65,
        fov_cos: -1.0, // isotropic 360 deg (Reynolds baseline)
        max_turn_rate_rad_s: 3.5,
        max_accel_mps2: 18.0,
        ism_inertia: 0.0,
        ism_damping: 0.0,
        ism_align_j: 0.0,
        bank_gain: 0.0,
        bank_response: 4.0,
        lift_gain: 0.0,
        drag_coeff: 0.0,
        boundary_center: Vec3::ZERO,
        boundary_half_extents: Vec3::new(26.0, 22.0, 26.0),
        boundary_weight: 2.5,
        torus_radius_m: 0.0,
        torus_band_m: 0.0,
        torus_swirl_weight: 0.0,
        burst_coast_enabled: false,
        burst_period_s: 0.0,
        dipolar_weight: 0.0,
        predator_mode: PredatorMode::None,
        predator_detect_radius_m: 12.0,
        predator_avoid_weight: 15.0,
        predator_speed_mps: 24.0,
        noise_strength: 0.48,
        wave_pulse_enabled: false,
        cell_size_m: 4.2,
        warmup_steps: 200,
        warmup_dt_s: 1.0 / 60.0,
    }
}
