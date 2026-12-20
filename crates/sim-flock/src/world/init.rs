//! Initial deterministic spatial and velocity distributions for each preset.

use glam::Vec3;
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};

use crate::preset::{FlockParams, FlockPreset};
use crate::soa::AgentBuffers;

/// Populates `buffers` with the preset's initial distribution using a fixed seed.
pub fn initialize_preset_buffers(
    preset: FlockPreset,
    params: &FlockParams,
    buffers: &mut AgentBuffers,
    seed: u64,
) {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let rand01 = |r: &mut ChaCha8Rng| -> f32 {
        let v = r.next_u32() >> 8;
        (v as f32) / ((1u32 << 24) as f32)
    };
    let rand_signed = |r: &mut ChaCha8Rng| -> f32 { rand01(r) * 2.0 - 1.0 };

    let it = buffers
        .pos_x
        .iter_mut()
        .zip(buffers.pos_y.iter_mut())
        .zip(buffers.pos_z.iter_mut())
        .zip(
            buffers
                .vel_x
                .iter_mut()
                .zip(buffers.vel_y.iter_mut())
                .zip(buffers.vel_z.iter_mut()),
        )
        .zip(buffers.phase.iter_mut().zip(buffers.burst_timer.iter_mut()));

    for (idx, ((((px, py), pz), ((vx, vy), vz)), (ph, bt))) in it.enumerate() {
        let (pos, vel) = sample_initial_state(preset, params, idx, &mut rng, rand01, rand_signed);
        *px = pos.x;
        *py = pos.y;
        *pz = pos.z;
        *vx = vel.x;
        *vy = vel.y;
        *vz = vel.z;
        *ph = rand01(&mut rng) * std::f32::consts::TAU;
        *bt = rand01(&mut rng);
    }
}

fn sample_initial_state(
    preset: FlockPreset,
    params: &FlockParams,
    idx: usize,
    rng: &mut ChaCha8Rng,
    rand01: impl Fn(&mut ChaCha8Rng) -> f32,
    rand_signed: impl Fn(&mut ChaCha8Rng) -> f32,
) -> (Vec3, Vec3) {
    let speed = params.speed_cruise;
    match preset {
        FlockPreset::FishMillingTorus => sample_torus(params, speed, rng, &rand01, &rand_signed),
        FlockPreset::StarlingTurnWaveIsm => sample_ism_sheet(idx, speed, rng, &rand_signed),
        FlockPreset::FishFountainVacuole => sample_fountain(speed, rng, &rand01, &rand_signed),
        FlockPreset::FishParallelStream => sample_stream(speed, rng, &rand_signed),
        FlockPreset::StarlingMurmurationRibbon => sample_ribbon(speed, rng, &rand_signed),
        FlockPreset::FalconPredatorSplit => sample_falcon_flock(speed, rng, &rand_signed),
        FlockPreset::ClassicBoidsBaseline => sample_boids(speed, rng, &rand01, &rand_signed),
    }
}

fn sample_torus(
    params: &FlockParams,
    speed: f32,
    rng: &mut ChaCha8Rng,
    rand01: &impl Fn(&mut ChaCha8Rng) -> f32,
    rand_signed: &impl Fn(&mut ChaCha8Rng) -> f32,
) -> (Vec3, Vec3) {
    let theta = rand01(rng) * std::f32::consts::TAU;
    let tube_angle = rand01(rng) * std::f32::consts::TAU;
    let tube_r = rand01(rng).sqrt() * 3.1;
    let rho = params.torus_radius_m + tube_r * tube_angle.cos();
    let pos = Vec3::new(
        rho * theta.cos(),
        tube_r * tube_angle.sin() * 0.72,
        rho * theta.sin(),
    );
    let tangent =
        Vec3::new(-theta.sin(), rand_signed(rng) * 0.08, theta.cos()).normalize_or(Vec3::X);
    (pos, tangent * speed)
}

fn sample_ism_sheet(
    idx: usize,
    speed: f32,
    rng: &mut ChaCha8Rng,
    rand_signed: &impl Fn(&mut ChaCha8Rng) -> f32,
) -> (Vec3, Vec3) {
    let pos = Vec3::new(
        rand_signed(rng) * 26.0,
        rand_signed(rng) * 4.5 + (idx % 7) as f32 * 0.05,
        rand_signed(rng) * 16.0,
    );
    let dir = Vec3::new(0.25, 0.05, 0.96).normalize_or(Vec3::Z);
    (pos, dir * speed)
}

fn sample_fountain(
    speed: f32,
    rng: &mut ChaCha8Rng,
    rand01: &impl Fn(&mut ChaCha8Rng) -> f32,
    rand_signed: &impl Fn(&mut ChaCha8Rng) -> f32,
) -> (Vec3, Vec3) {
    // Organic tapered teardrop ellipsoid so leading/trailing fountain arms have no box edges.
    let r = rand01(rng).cbrt();
    let theta = rand01(rng) * std::f32::consts::TAU;
    let cos_phi = rand_signed(rng);
    let sin_phi = (1.0 - cos_phi * cos_phi).max(0.0).sqrt();
    let ux = r * sin_phi * theta.cos();
    let uy = r * cos_phi;
    let uz = r * sin_phi * theta.sin();
    let taper = 0.58 + 0.42 * (1.0 - 0.55 * ux).clamp(0.0, 1.0);
    let pos = Vec3::new(ux * 22.0, uy * 4.5 * taper, uz * 11.4 * taper);
    let dir =
        Vec3::new(1.0, rand_signed(rng) * 0.05, rand_signed(rng) * 0.09).normalize_or(Vec3::X);
    (pos, dir * speed)
}

fn sample_stream(
    speed: f32,
    rng: &mut ChaCha8Rng,
    rand_signed: &impl Fn(&mut ChaCha8Rng) -> f32,
) -> (Vec3, Vec3) {
    let u = rand_signed(rng);
    let pos = Vec3::new(
        u * 26.0,
        rand_signed(rng) * 2.8,
        (u * 2.2).sin() * 4.2 + rand_signed(rng) * 4.0,
    );
    let dir = Vec3::new(1.0, 0.0, (u * 2.2).cos() * 0.25).normalize_or(Vec3::X);
    (pos, dir * speed)
}

fn sample_ribbon(
    speed: f32,
    rng: &mut ChaCha8Rng,
    rand_signed: &impl Fn(&mut ChaCha8Rng) -> f32,
) -> (Vec3, Vec3) {
    let u = rand_signed(rng);
    let pos = Vec3::new(
        u * 24.0,
        (u * 3.0).sin() * 5.2 + rand_signed(rng) * 4.2,
        (u * 2.4).cos() * 8.5 + rand_signed(rng) * 5.8,
    );
    let dir = Vec3::new(0.7, rand_signed(rng) * 0.25, -0.65).normalize_or(Vec3::X);
    (pos, dir * speed)
}

fn sample_falcon_flock(
    speed: f32,
    rng: &mut ChaCha8Rng,
    rand_signed: &impl Fn(&mut ChaCha8Rng) -> f32,
) -> (Vec3, Vec3) {
    let pos = Vec3::new(
        rand_signed(rng) * 20.0,
        rand_signed(rng) * 7.5,
        rand_signed(rng) * 12.0,
    );
    let dir = Vec3::new(0.92, rand_signed(rng) * 0.18, 0.28).normalize_or(Vec3::X);
    (pos, dir * speed)
}

fn sample_boids(
    speed: f32,
    rng: &mut ChaCha8Rng,
    rand01: &impl Fn(&mut ChaCha8Rng) -> f32,
    rand_signed: &impl Fn(&mut ChaCha8Rng) -> f32,
) -> (Vec3, Vec3) {
    let r = rand01(rng).cbrt() * 14.0;
    let theta = rand01(rng) * std::f32::consts::TAU;
    let cos_phi = rand_signed(rng);
    let sin_phi = (1.0 - cos_phi * cos_phi).max(0.0).sqrt();
    let pos = Vec3::new(
        r * sin_phi * theta.cos(),
        r * cos_phi,
        r * sin_phi * theta.sin(),
    );
    let dir = Vec3::new(rand_signed(rng), rand_signed(rng), rand_signed(rng)).normalize_or(Vec3::X);
    (pos, dir * speed)
}
