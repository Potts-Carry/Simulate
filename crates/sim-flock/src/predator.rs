//! Predator kinematic state and attack trajectory generators (falcon dive & pelagic slash).

use std::collections::VecDeque;

use crate::preset::PredatorMode;
use glam::Vec3;

/// Maximum number of retained wake/trail points for predator rendering.
pub const PREDATOR_TRAIL_CAPACITY: usize = 64;

/// A single timestamped point along a predator's wake trail.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PredatorTrailPoint {
    /// Local position in metres.
    pub pos: Vec3,
    /// Unit forward direction of travel.
    pub forward: Vec3,
    /// Age normalized to `[0, 1]` (`0` = newest, `1` = oldest).
    pub age_norm: f32,
}

/// Complete state of an attacking aerial or pelagic predator.
#[derive(Debug, Clone, PartialEq)]
pub struct PredatorState {
    /// Behavior mode (`FalconDive` or `PelagicSlash`).
    pub mode: PredatorMode,
    /// Current local position (m).
    pub pos: Vec3,
    /// Current velocity vector (m/s).
    pub vel: Vec3,
    /// Unit up vector (includes bank angle).
    pub up: Vec3,
    /// Roll bank angle (rad).
    pub bank_rad: f32,
    /// Nominal attack speed (m/s).
    pub speed_mps: f32,
    /// Phase timer driving repeating dive/slash passes (s).
    pub timer_s: f32,
    /// Recent trajectory samples ordered oldest to newest.
    pub trail: VecDeque<PredatorTrailPoint>,
}

const FALCON_LOOP_PERIOD_S: f32 = 4.9;
const FALCON_FIRST_STOOP_S: f32 = 1.83;

impl PredatorState {
    /// Initializes a predator aligned to its attack corridor around the flock centroid.
    #[must_use]
    pub fn for_mode(mode: PredatorMode, speed_mps: f32, centroid: Vec3) -> Option<Self> {
        let (pos, vel) = match mode {
            PredatorMode::None => return None,
            PredatorMode::FalconDive => {
                let off = falcon_loop_offset(0.0);
                let vel = falcon_loop_velocity(0.0);
                (centroid + off, vel)
            }
            PredatorMode::PelagicSlash => (
                centroid + Vec3::new(10.0, 0.2, 0.0),
                Vec3::new(-1.0, 0.0, 0.0) * (speed_mps * 0.45),
            ),
        };
        let mut state = Self {
            mode,
            pos,
            vel,
            up: Vec3::Y,
            bank_rad: 0.0,
            speed_mps,
            timer_s: 0.0,
            trail: VecDeque::with_capacity(PREDATOR_TRAIL_CAPACITY),
        };
        state.record_trail();
        Some(state)
    }

    /// Advances the predator along a scripted, flock-tracking dive or slashing trajectory.
    pub fn step(&mut self, dt_s: f32, flock_centroid: Vec3, flock_heading: Vec3) {
        self.timer_s += dt_s;
        let prev_vel = self.vel;
        match self.mode {
            PredatorMode::None => return,
            PredatorMode::FalconDive => self.step_falcon(dt_s, flock_centroid),
            PredatorMode::PelagicSlash => self.step_pelagic(dt_s, flock_centroid, flock_heading),
        }
        let fwd = self.vel.normalize_or(Vec3::X);
        let accel = if dt_s > 1e-5 {
            (self.vel - prev_vel) / dt_s
        } else {
            Vec3::ZERO
        };
        let right = fwd.cross(Vec3::Y).normalize_or(Vec3::Z);
        let lat_accel = accel.dot(right);
        let target_bank = (lat_accel * 0.045).clamp(-1.15, 1.15);
        self.bank_rad += (target_bank - self.bank_rad) * (dt_s * 6.0).min(1.0);
        let base_up = right.cross(fwd).normalize_or(Vec3::Y);
        self.up =
            (base_up * self.bank_rad.cos() + right * self.bank_rad.sin()).normalize_or(Vec3::Y);
        self.record_trail();
    }

    /// Returns trail samples as a compact slice-friendly `Vec` with normalized ages.
    #[must_use]
    pub fn trail_points(&self) -> Vec<PredatorTrailPoint> {
        let len = self.trail.len();
        if len == 0 {
            return Vec::new();
        }
        let denom = (len.saturating_sub(1)).max(1) as f32;
        self.trail
            .iter()
            .enumerate()
            .map(|(i, pt)| PredatorTrailPoint {
                pos: pt.pos,
                forward: pt.forward,
                age_norm: 1.0 - (i as f32 / denom),
            })
            .collect()
    }

    fn step_falcon(&mut self, dt_s: f32, centroid: Vec3) {
        // Continuous C^infinity 3D oblique peregrine stoop-and-soar figure-8 loop.
        // Zero teleports and zero trail clears; dives straight through `centroid` at
        // t = 1.83 s, 6.73 s, 11.63 s... with a sweeping banked climb in between.
        let desired_pos = centroid + falcon_loop_offset(self.timer_s);
        let desired_vel = falcon_loop_velocity(self.timer_s);
        let blend = (dt_s * 12.0).min(1.0);
        let next_pos = self.pos + (desired_pos - self.pos) * blend;
        self.vel = if dt_s > 1e-5 {
            ((next_pos - self.pos) / dt_s) * 0.65 + desired_vel * 0.35
        } else {
            desired_vel
        };
        let speed = self.vel.length().clamp(14.0, self.speed_mps * 1.45);
        self.vel = self.vel.normalize_or(Vec3::X) * speed;
        self.pos = next_pos;
    }

    fn step_pelagic(&mut self, dt_s: f32, centroid: Vec3, flock_heading: Vec3) {
        // Continuous head-on/oblique weaving slash through the school core with zero jump cuts.
        let fwd_axis = if flock_heading.length_squared() > 0.04 {
            Vec3::new(flock_heading.x, 0.0, flock_heading.z).normalize_or(Vec3::X)
        } else {
            Vec3::X
        };
        let side_axis = Vec3::Y.cross(fwd_axis).normalize_or(Vec3::Z);
        let weave = (self.timer_s * 0.62).sin() * 1.6;
        let surge = (self.timer_s * 0.45).cos() * 2.2;
        let bob = (self.timer_s * 0.38).sin() * 0.6;
        let target = centroid + fwd_axis * (1.5 + surge) + side_axis * weave + Vec3::Y * bob;
        let to_target = target - self.pos;
        let dist = to_target.length();
        let desired_dir = if dist > 2.5 {
            (to_target / dist * 0.65 - fwd_axis * 0.35).normalize_or(-fwd_axis)
        } else {
            (-fwd_axis + side_axis * (self.timer_s * 0.62).cos() * 0.18).normalize_or(-fwd_axis)
        };
        let target_vel = desired_dir * (self.speed_mps * 0.42);
        let blended = self.vel + (target_vel - self.vel) * (dt_s * 3.8).min(1.0);
        let pull_gain = if dist > 10.0 { 4.8 } else { 2.4 };
        self.vel = blended + to_target * (pull_gain * dt_s);
        let max_v = self.speed_mps;
        if self.vel.length_squared() > max_v * max_v {
            self.vel = self.vel.normalize_or(-fwd_axis) * max_v;
        }
        self.pos += self.vel * dt_s;
        // Soft continuous restoring leash if extreme drift occurs (no hard teleport).
        let rel = self.pos - centroid;
        let rel_len = rel.length();
        if rel_len > 14.0 {
            let excess = rel_len - 14.0;
            self.pos -= (rel / rel_len) * (excess * (dt_s * 4.0).min(0.6));
        }
    }

    fn record_trail(&mut self) {
        let forward = self.vel.normalize_or(Vec3::X);
        if self.trail.len() >= PREDATOR_TRAIL_CAPACITY {
            let _ = self.trail.pop_front();
        }
        self.trail.push_back(PredatorTrailPoint {
            pos: self.pos,
            forward,
            age_norm: 0.0,
        });
    }
}

#[inline]
fn falcon_loop_offset(time_s: f32) -> Vec3 {
    let u = (time_s - FALCON_FIRST_STOOP_S) * (std::f32::consts::TAU / FALCON_LOOP_PERIOD_S);
    let s = u.sin();
    let c = u.cos();
    Vec3::new(
        26.0 * s,
        10.5 * (1.0 - c) - 8.5 * s,
        9.5 * (2.0 * u).sin() - 3.0 * (1.0 - c),
    )
}

#[inline]
fn falcon_loop_velocity(time_s: f32) -> Vec3 {
    let omega = std::f32::consts::TAU / FALCON_LOOP_PERIOD_S;
    let u = (time_s - FALCON_FIRST_STOOP_S) * omega;
    let s = u.sin();
    let c = u.cos();
    Vec3::new(
        26.0 * c,
        10.5 * s - 8.5 * c,
        19.0 * (2.0 * u).cos() - 3.0 * s,
    ) * omega
}
