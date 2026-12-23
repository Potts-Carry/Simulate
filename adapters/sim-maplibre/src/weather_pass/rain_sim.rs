//! Stateful aircraft-locked cockpit windshield fluid solver with Furmidge critical-diameter
//! depinning, 32x20 spatial-hash coalescence, draining rivulets behind running drops, and
//! high-speed sheared liquid sheet transition.

use sim_render::{WindshieldOpticsFrame, WindshieldWiperMode};

use film::{GlassFilm, Run};
use physics::{
    drop_forces_and_regime, rivulet_drain_per_s, spawn_bead, spawn_drop, spawn_drop_with_impact,
    surface_airflow_at,
};
use raster::{apply_clear_view_disc, apply_wiper_arc, rasterize_surface};

mod film;
mod physics;
mod raster;

/// Horizontal resolution of the stateful windshield fluid potential & wake map.
pub(crate) const RAIN_W: usize = 640;
/// Vertical resolution of the stateful windshield fluid potential & wake map.
pub(crate) const RAIN_H: usize = 400;
/// Angular horizontal span of `rain_uv.x in [0, 1]` mapped around canopy boresight.
pub(crate) const WINDSHIELD_U_SPAN: f32 = 1.50;
/// Angular vertical span of `rain_uv.y in [0, 1]` mapped around canopy boresight.
pub(crate) const WINDSHIELD_V_SPAN: f32 = 0.94;
const DROP_COUNT: usize = 360;
const BEAD_COUNT: usize = 720;
const HASH_W: usize = 32;
const HASH_H: usize = 20;
const TEXEL_COUNT: usize = RAIN_W * RAIN_H;

/// A drop below this diameter has dried or run out, millimetres.
const DRY_DROP_MM: f32 = 0.45;

/// Dynamic/sessile raindrop particle with true physical diameter (`mm`), Weber elongation,
/// and Furmidge stick-slip pinning state.
#[derive(Clone, Copy, Debug)]
pub(super) struct DynamicDrop {
    pub(super) u: f32,
    pub(super) v: f32,
    pub(super) vu: f32,
    pub(super) vv: f32,
    pub(super) d_mm: f32,
    pub(super) radius: f32,
    pub(super) prev_u: f32,
    pub(super) prev_v: f32,
    pub(super) pinned: bool,
    pub(super) weber: f32,
    pub(super) elong: f32,
    pub(super) seed: f32,
}

/// Static micro-bead (`0.35..1.6 mm`) waiting to grow past `D_crit(V)` or be coalesced.
#[derive(Clone, Copy, Debug)]
pub(super) struct MicroBead {
    pub(super) u: f32,
    pub(super) v: f32,
    pub(super) d_mm: f32,
    pub(super) radius: f32,
    pub(super) life: f32,
}

/// Stateful per-slot cockpit windscreen fluid simulation advancing across frames.
pub(crate) struct WindshieldRainSim {
    drops: Vec<DynamicDrop>,
    beads: Vec<MicroBead>,
    film: GlassFilm,
    potential: Vec<f32>,
    rgba: Vec<u8>,
    bead_buckets: Vec<Vec<usize>>,
    rng: u64,
    last_time_s: f32,
    last_wiper_angle: f32,
    last_reset_epoch: u32,
    accum_time_s: f32,
}

impl Default for WindshieldRainSim {
    fn default() -> Self {
        Self::new()
    }
}

impl WindshieldRainSim {
    /// Allocates and seeds a clean stateful windshield fluid solver.
    #[must_use]
    pub(crate) fn new() -> Self {
        let mut rng = 0x9e37_79b9_7f4a_7c15_u64;
        let mut drops = Vec::with_capacity(DROP_COUNT);
        for _ in 0..DROP_COUNT {
            drops.push(spawn_drop(&mut rng, true));
        }
        let mut beads = Vec::with_capacity(BEAD_COUNT);
        for _ in 0..BEAD_COUNT {
            beads.push(spawn_bead(&mut rng));
        }
        Self {
            drops,
            beads,
            film: GlassFilm::new(),
            potential: vec![0.0; TEXEL_COUNT],
            rgba: vec![0; TEXEL_COUNT * 4],
            bead_buckets: (0..HASH_W * HASH_H)
                .map(|_| Vec::with_capacity(4))
                .collect(),
            rng,
            last_time_s: -1.0,
            last_wiper_angle: 0.12,
            last_reset_epoch: 0,
            accum_time_s: 0.0,
        }
    }

    /// Packed `RAIN_W * RAIN_H * 4` `Rgba8Unorm` texels
    /// (`R = metaball potential`, `G = clear wake`, `B = sheared sheet`, `A = speed regime`).
    #[must_use]
    pub(crate) fn rgba_bytes(&self) -> &[u8] {
        &self.rgba
    }

    /// Advances the stateful fluid simulation to match `optics` at `sim_time_s` and rasterizes
    /// the GPU texture. Automatically runs a warmup when `reset_epoch` increments.
    pub(crate) fn step_and_rasterize(&mut self, optics: &WindshieldOpticsFrame, sim_time_s: f32) {
        if optics.wetness <= 0.004
            && optics.wiper_wake_strength <= 0.01
            && optics.wiper_sweep_norm <= 0.01
        {
            self.film.dry();
            self.rgba.fill(0);
            self.last_reset_epoch = optics.reset_epoch;
            self.last_time_s = sim_time_s;
            return;
        }

        if optics.reset_epoch != self.last_reset_epoch || self.last_time_s < 0.0 {
            self.reset_state();
            self.last_reset_epoch = optics.reset_epoch;
            self.last_wiper_angle = optics.wiper_angle_rad;
            let mut warm = 0_u32;
            while warm < 48 {
                self.substep(optics, 0.045, false);
                warm = warm.wrapping_add(1);
            }
            if optics.equipment.has_wiper && optics.wiper_mode != WindshieldWiperMode::Off {
                apply_wiper_arc(
                    &mut self.drops,
                    &mut self.beads,
                    &mut self.film,
                    0.12,
                    optics.wiper_angle_rad,
                    optics.wetness,
                );
            }
        } else {
            let mut dt = sim_time_s - self.last_time_s;
            if dt < 0.0 {
                dt += 3_600.0;
            }
            if !(0.000_5..=0.5).contains(&dt) {
                dt = 1.0 / 60.0;
            }
            let substeps = ((dt / 0.033).ceil() as u32).clamp(1, 6);
            let sub_dt = dt / f32::from(substeps as u16);
            for _ in 0..substeps {
                self.substep(optics, sub_dt, true);
            }
            self.last_wiper_angle = optics.wiper_angle_rad;
        }
        self.last_time_s = sim_time_s;
        rasterize_surface(
            &self.drops,
            &self.beads,
            &self.film,
            optics,
            &mut self.potential,
            &mut self.rgba,
        );
    }

    #[cfg(test)]
    pub(crate) fn mean_vertical_velocity(&self) -> f32 {
        let mut sum = 0.0_f32;
        let mut n = 0_u32;
        for d in &self.drops {
            if !d.pinned {
                sum += d.vv;
                n = n.wrapping_add(1);
            }
        }
        if n == 0 { 0.0 } else { sum / n as f32 }
    }

    #[cfg(test)]
    pub(crate) fn depinned_fraction(&self) -> f32 {
        let moving = self.drops.iter().filter(|d| !d.pinned).count();
        moving as f32 / self.drops.len().max(1) as f32
    }

    #[cfg(test)]
    pub(crate) fn mean_pinned_and_moving_diameter_mm(&self) -> (f32, f32) {
        let (mut sp, mut np) = (0.0_f32, 0_u32);
        let (mut sm, mut nm) = (0.0_f32, 0_u32);
        for d in &self.drops {
            if d.pinned {
                sp += d.d_mm;
                np = np.wrapping_add(1);
            } else {
                sm += d.d_mm;
                nm = nm.wrapping_add(1);
            }
        }
        (
            if np == 0 { 0.0 } else { sp / np as f32 },
            if nm == 0 { 0.0 } else { sm / nm as f32 },
        )
    }

    #[cfg(test)]
    pub(crate) fn mean_weber_and_elongation(&self) -> (f32, f32) {
        let n = self.drops.len().max(1) as f32;
        let sw: f32 = self.drops.iter().map(|d| d.weber).sum();
        let se: f32 = self.drops.iter().map(|d| d.elong).sum();
        (sw / n, se / n)
    }

    #[cfg(test)]
    pub(crate) fn mean_channel(&self, channel: usize, u0: f32, u1: f32, v0: f32, v1: f32) -> f32 {
        let x0 = ((u0 * RAIN_W as f32) as usize).min(RAIN_W);
        let x1 = ((u1 * RAIN_W as f32) as usize).clamp(x0, RAIN_W);
        let y0 = ((v0 * RAIN_H as f32) as usize).min(RAIN_H);
        let y1 = ((v1 * RAIN_H as f32) as usize).clamp(y0, RAIN_H);
        let mut sum = 0.0_f32;
        let mut cnt = 0_u32;
        for y in y0..y1 {
            for x in x0..x1 {
                let idx = (y * RAIN_W + x) * 4 + channel.min(3);
                if let Some(&val) = self.rgba.get(idx) {
                    sum += f32::from(val) / 255.0;
                    cnt = cnt.wrapping_add(1);
                }
            }
        }
        if cnt == 0 { 0.0 } else { sum / cnt as f32 }
    }

    #[cfg(test)]
    pub(crate) fn mean_region_pooling(&self, u0: f32, u1: f32, v0: f32, v1: f32) -> f32 {
        self.mean_channel(0, u0, u1, v0, v1)
    }

    #[cfg(test)]
    pub(crate) fn mean_region_cleared(&self, u0: f32, u1: f32, v0: f32, v1: f32) -> f32 {
        let x0 = ((u0 * RAIN_W as f32) as usize).min(RAIN_W);
        let x1 = ((u1 * RAIN_W as f32) as usize).clamp(x0, RAIN_W);
        let y0 = ((v0 * RAIN_H as f32) as usize).min(RAIN_H);
        let y1 = ((v1 * RAIN_H as f32) as usize).clamp(y0, RAIN_H);
        let mut sum = 0.0_f32;
        let mut cnt = 0_u32;
        for y in y0..y1 {
            for x in x0..x1 {
                if let Some(&val) = self.film.cleared().get(y * RAIN_W + x) {
                    sum += val;
                    cnt = cnt.wrapping_add(1);
                }
            }
        }
        if cnt == 0 { 0.0 } else { sum / cnt as f32 }
    }

    fn reset_state(&mut self) {
        self.rng = 0x517c_c1b7_2722_0a95_u64;
        self.film.dry();
        self.accum_time_s = 0.0;
        for d in &mut self.drops {
            *d = spawn_drop(&mut self.rng, true);
        }
        for b in &mut self.beads {
            *b = spawn_bead(&mut self.rng);
        }
    }

    fn substep(&mut self, optics: &WindshieldOpticsFrame, dt: f32, allow_wiper_sweep: bool) {
        self.accum_time_s += dt;
        let wetness = optics.wetness.clamp(0.0, 1.0);
        let re_nucleate = 0.14 + 0.34 * wetness;
        let air = surface_airflow_at(0.5, 0.5, optics).v_eff_m_s;
        self.film.age(dt, rivulet_drain_per_s(air), re_nucleate);
        let mut rng = self.rng;
        step_beads(&mut self.beads, &mut rng, optics, dt, &self.film);
        rebuild_bead_hash(&self.beads, &mut self.bead_buckets);
        step_drops(
            &mut self.drops,
            &mut self.beads,
            &self.bead_buckets,
            &mut self.film,
            &mut rng,
            optics,
            dt,
            self.accum_time_s,
        );
        self.rng = rng;

        if allow_wiper_sweep
            && optics.equipment.has_wiper
            && (optics.wiper_mode != WindshieldWiperMode::Off || optics.wiper_sweep_norm > 0.01)
        {
            apply_wiper_arc(
                &mut self.drops,
                &mut self.beads,
                &mut self.film,
                self.last_wiper_angle,
                optics.wiper_angle_rad,
                wetness,
            );
        }
        if optics.equipment.has_clear_view_screen && optics.clear_view_screen {
            apply_clear_view_disc(&mut self.drops, &mut self.beads, &mut self.film);
        }
    }
}

fn rebuild_bead_hash(beads: &[MicroBead], buckets: &mut [Vec<usize>]) {
    for b in buckets.iter_mut() {
        b.clear();
    }
    for (idx, bead) in beads.iter().enumerate() {
        let hx = ((bead.u * HASH_W as f32) as usize).min(HASH_W - 1);
        let hy = ((bead.v * HASH_H as f32) as usize).min(HASH_H - 1);
        if let Some(bucket) = buckets.get_mut(hy * HASH_W + hx) {
            bucket.push(idx);
        }
    }
}

fn step_beads(
    beads: &mut [MicroBead],
    rng: &mut u64,
    optics: &WindshieldOpticsFrame,
    dt: f32,
    film: &GlassFilm,
) {
    let rate = optics.wetness.clamp(0.0, 1.0);
    let rep_scale = if optics.rain_repellent { 0.72 } else { 1.0 };
    for b in beads {
        b.life -= dt * (0.14 + 0.008 * optics.propwash_m_s);
        b.d_mm = (b.d_mm + rate * 0.24 * dt * rep_scale).min(1.65);
        b.radius = (b.d_mm * 0.001_45 * rep_scale).clamp(0.0008, 0.0028);
        if b.life <= 0.0 || film.cleared_at(b.u, b.v) > 0.45 {
            *b = spawn_bead(rng);
            b.d_mm *= rep_scale;
            b.radius *= rep_scale;
        }
    }
}

/// Fraction of the drop pool the arriving water keeps on the glass.
fn drops_kept(wetness: f32) -> usize {
    (DROP_COUNT as f32 * (0.10 + 0.90 * wetness.clamp(0.0, 1.0))) as usize
}

#[allow(clippy::too_many_arguments)]
fn step_drops(
    drops: &mut [DynamicDrop],
    beads: &mut [MicroBead],
    bead_buckets: &[Vec<usize>],
    film: &mut GlassFilm,
    rng: &mut u64,
    optics: &WindshieldOpticsFrame,
    dt: f32,
    t: f32,
) {
    let wetness = optics.wetness.clamp(0.0, 1.0);
    let rep_rad = if optics.rain_repellent { 0.78 } else { 1.0 };
    // Caught rain swells every drop. Once it stops they shrink instead.
    let swell_mm_s = 0.10 * wetness + (optics.catch_mm_h * 0.003).min(0.6);
    let kept = drops_kept(wetness);
    for (index, d) in drops.iter_mut().enumerate() {
        if index >= kept {
            d.d_mm = (d.d_mm - 0.9 * dt).max(0.0);
        } else if d.d_mm < DRY_DROP_MM {
            *d = spawn_drop_with_impact(rng, optics);
        } else {
            d.d_mm = (d.d_mm + swell_mm_s * dt).min(4.8);
        }
        if d.d_mm < DRY_DROP_MM {
            continue;
        }
        d.radius = (d.d_mm * 0.001_48 * rep_rad).clamp(0.0012, 0.0074);
        let speed_uv = d.vu.hypot(d.vv);
        let phys = drop_forces_and_regime(d, optics, t, speed_uv);
        d.pinned = phys.pinned;
        d.weber = phys.weber;
        d.elong = phys.elong;
        d.prev_u = d.u;
        d.prev_v = d.v;

        if phys.pinned {
            d.vu *= (1.0 - 12.0 * dt).max(0.0);
            d.vv *= (1.0 - 12.0 * dt).max(0.0);
        } else {
            let drag = 1.0 / (1.0 + 3.0 * dt);
            let (vu, vv) = (d.vu + phys.acc_u * dt, d.vv + phys.acc_v * dt);
            let limit = (phys.run_limit / vu.hypot(vv).max(1.0e-4)).min(1.0);
            d.vu = vu * limit * drag;
            d.vv = vv * limit * drag;
            d.u += d.vu * dt;
            d.v += d.vv * dt;
            absorb_nearby_beads(d, beads, bead_buckets, rng);
            d.radius = (d.d_mm * 0.001_48 * rep_rad).clamp(0.0012, 0.0074);
            leave_rivulet(d, film);
        }

        if d.u < 0.01 || d.u > 0.99 || d.v < 0.01 || d.v > 0.99 {
            *d = spawn_drop_with_impact(rng, optics);
        }
    }
}

fn absorb_nearby_beads(
    d: &mut DynamicDrop,
    beads: &mut [MicroBead],
    buckets: &[Vec<usize>],
    rng: &mut u64,
) {
    let cx = ((d.u * HASH_W as f32) as i32).clamp(0, HASH_W as i32 - 1);
    let cy = ((d.v * HASH_H as f32) as i32).clamp(0, HASH_H as i32 - 1);
    let sweep_r2 = (d.radius * 1.9).powi(2);
    let mut vol3 = d.d_mm * d.d_mm * d.d_mm;
    for hy in (cy - 1).max(0)..=(cy + 1).min(HASH_H as i32 - 1) {
        for hx in (cx - 1).max(0)..=(cx + 1).min(HASH_W as i32 - 1) {
            let Some(list) = buckets.get(hy as usize * HASH_W + hx as usize) else {
                continue;
            };
            for &b_idx in list {
                let Some(b) = beads.get_mut(b_idx) else {
                    continue;
                };
                if (b.u - d.u).powi(2) + (b.v - d.v).powi(2) < sweep_r2 {
                    vol3 = (vol3 + b.d_mm * b.d_mm * b.d_mm).min(115.0);
                    *b = spawn_bead(rng);
                }
            }
        }
    }
    d.d_mm = vol3.cbrt().clamp(0.0, 4.85);
}

/// Leaves water behind a running drop, which shrinks by what it leaves.
fn leave_rivulet(d: &mut DynamicDrop, film: &mut GlassFilm) {
    let run = (d.u - d.prev_u).hypot(d.v - d.prev_v);
    if run < 1.0e-5 {
        return;
    }
    // The contact line catches and slips, so the rivulet swells and necks as it runs.
    let neck = 0.86 + 0.14 * ((d.v * 71.0 + d.u * 37.0 + d.seed * 23.0).sin());
    let body = (0.34 + 0.09 * d.d_mm).min(0.66);
    film.lay(Run {
        from: [d.prev_u, d.prev_v],
        to: [d.u, d.v],
        radius: d.radius,
        depth: body * neck,
    });
    d.d_mm = (d.d_mm - 0.55 * run).max(0.0);
}
