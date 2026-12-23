//! Water left on the glass behind running drops, and the dry lanes they sweep clean.
//!
//! A drop that runs leaves a rivulet. It thins from the edges inward as it drains, so it
//! narrows, breaks up, and vanishes some way behind the drop. Shear drains it sooner, but
//! the drop runs further in that time, so faster air draws longer and finer rivulets.

use super::{RAIN_H, RAIN_W, TEXEL_COUNT};

/// Narrowest rivulet drawn, in texels. A thinner one would break into dots on the grid.
const MIN_HALF_WIDTH_PX: f32 = 1.35;

/// Per-texel rivulet depth and swept-lane memory over the whole windscreen.
pub(super) struct GlassFilm {
    water: Vec<f32>,
    cleared: Vec<f32>,
}

/// One stretch run by a drop, in windscreen coordinates.
#[derive(Clone, Copy, Debug)]
pub(super) struct Run {
    pub(super) from: [f32; 2],
    pub(super) to: [f32; 2],
    /// Radius of the drop as a fraction of the windscreen width.
    pub(super) radius: f32,
    /// Depth of the water left behind, on the scale of the metaball potential.
    pub(super) depth: f32,
}

impl GlassFilm {
    pub(super) fn new() -> Self {
        Self {
            water: vec![0.0; TEXEL_COUNT],
            cleared: vec![0.0; TEXEL_COUNT],
        }
    }

    pub(super) fn water(&self) -> &[f32] {
        &self.water
    }

    pub(super) fn cleared(&self) -> &[f32] {
        &self.cleared
    }

    pub(super) fn dry(&mut self) {
        self.water.fill(0.0);
        self.cleared.fill(0.0);
    }

    /// Drains rivulets at `drain_per_s` and lets droplets settle again on swept lanes.
    pub(super) fn age(&mut self, dt: f32, drain_per_s: f32, resettle_per_s: f32) {
        let keep = (-drain_per_s * dt).exp();
        let resettled = resettle_per_s * dt;
        for (water, cleared) in self.water.iter_mut().zip(&mut self.cleared) {
            *water *= keep;
            *cleared = (*cleared - resettled).max(0.0);
        }
    }

    /// Wipes one texel dry and remembers how thoroughly.
    pub(super) fn wipe(&mut self, index: usize, thoroughness: f32) {
        if let Some(water) = self.water.get_mut(index) {
            *water *= 1.0 - thoroughness;
        }
        if let Some(cleared) = self.cleared.get_mut(index) {
            *cleared = cleared.max(thoroughness);
        }
    }

    /// Swept-lane memory at `(u, v)`.
    pub(super) fn cleared_at(&self, u: f32, v: f32) -> f32 {
        let x = ((u * RAIN_W as f32) as usize).min(RAIN_W - 1);
        let y = ((v * RAIN_H as f32) as usize).min(RAIN_H - 1);
        self.cleared.get(y * RAIN_W + x).copied().unwrap_or(0.0)
    }

    /// Lays the rivulet of one run and clears the lane under it.
    pub(super) fn lay(&mut self, run: Run) {
        let half_width = (run.radius * RAIN_W as f32 * 0.62).max(MIN_HALF_WIDTH_PX);
        let lane = half_width + 1.5;
        let (water, cleared) = (&mut self.water, &mut self.cleared);
        for_segment_texels(run.from, run.to, lane, |index, distance| {
            let across = (distance / half_width).min(1.0);
            let profile = (1.0 - across * across).powi(2) * run.depth;
            if let Some(cell) = water.get_mut(index) {
                *cell = cell.max(profile);
            }
            if let Some(cell) = cleared.get_mut(index) {
                *cell = cell.max(1.0 - 0.55 * (distance / lane).powi(2));
            }
        });
    }
}

/// Visits every texel within `reach` texels of the segment, with its distance to it.
fn for_segment_texels(from: [f32; 2], to: [f32; 2], reach: f32, mut visit: impl FnMut(usize, f32)) {
    let [x0, y0] = [from[0] * RAIN_W as f32, from[1] * RAIN_H as f32];
    let [x1, y1] = [to[0] * RAIN_W as f32, to[1] * RAIN_H as f32];
    let (dx, dy) = (x1 - x0, y1 - y0);
    let length2 = (dx * dx + dy * dy).max(1.0e-6);
    let first_row = (y0.min(y1) - reach).floor().max(0.0) as usize;
    let last_row = (y0.max(y1) + reach).ceil().clamp(0.0, RAIN_H as f32 - 1.0) as usize;
    for y in first_row..=last_row {
        let py = y as f32 + 0.5;
        // Only the part of the segment near this row can reach it. Skipping the rest
        // keeps a long diagonal run from visiting its whole bounding box.
        let (near, far) = if dy.abs() < 1.0e-4 {
            (0.0, 1.0)
        } else {
            let a = (py - reach - y0) / dy;
            let b = (py + reach - y0) / dy;
            (a.min(b).clamp(0.0, 1.0), a.max(b).clamp(0.0, 1.0))
        };
        let (xa, xb) = (x0 + dx * near, x0 + dx * far);
        let first = (xa.min(xb) - reach).floor().max(0.0) as usize;
        let last = (xa.max(xb) + reach).ceil().clamp(0.0, RAIN_W as f32 - 1.0) as usize;
        for x in first..=last {
            let px = x as f32 + 0.5;
            let along = (((px - x0) * dx + (py - y0) * dy) / length2).clamp(0.0, 1.0);
            let distance = (px - x0 - dx * along).hypot(py - y0 - dy * along);
            if distance < reach {
                visit(y * RAIN_W + x, distance);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Depth along the middle of a run, sampled at every texel it passes.
    fn depths_along(film: &GlassFilm, from: [f32; 2], to: [f32; 2]) -> Vec<f32> {
        (5..95)
            .map(|step| {
                let t = step as f32 / 100.0;
                let x = ((from[0] + (to[0] - from[0]) * t) * RAIN_W as f32) as usize;
                let y = ((from[1] + (to[1] - from[1]) * t) * RAIN_H as f32) as usize;
                film.water().get(y * RAIN_W + x).copied().unwrap_or(0.0)
            })
            .collect()
    }

    #[test]
    fn a_fast_run_leaves_an_unbroken_rivulet_at_any_angle() {
        for to in [[0.52, 0.2], [0.8, 0.45], [0.31, 0.72], [0.5, 0.1]] {
            let mut film = GlassFilm::new();
            let from = [0.5, 0.6];
            film.lay(Run {
                from,
                to,
                radius: 0.002,
                depth: 0.6,
            });
            let thinnest = depths_along(&film, from, to)
                .into_iter()
                .fold(1.0, f32::min);
            assert!(thinnest > 0.25, "gap toward {to:?}: {thinnest}");
        }
    }

    #[test]
    fn rivulets_drain_and_swept_lanes_resettle() {
        let mut film = GlassFilm::new();
        film.lay(Run {
            from: [0.4, 0.5],
            to: [0.6, 0.5],
            radius: 0.003,
            depth: 0.6,
        });
        let wet = film.water().iter().copied().fold(0.0, f32::max);
        assert!(film.cleared_at(0.5, 0.5) > 0.8);
        film.age(0.5, 2.0, 0.5);
        let drained = film.water().iter().copied().fold(0.0, f32::max);
        assert!(drained < 0.4 * wet && drained > 0.3 * wet);
        assert!(film.cleared_at(0.5, 0.5) < 0.8);
    }
}
