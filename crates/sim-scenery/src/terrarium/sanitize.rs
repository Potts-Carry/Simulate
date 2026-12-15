use std::collections::VecDeque;

use super::TerrariumTile;

const EARTH_MIN_PHYSICAL_M: f32 = -11_500.0;
const EARTH_MAX_PHYSICAL_M: f32 = 9_500.0;
const DEEP_VOID_SEED_M: f32 = -450.0;
const DEEP_CLIFF_M: f32 = 200.0;
const COASTAL_VOID_SEED_M: f32 = -150.0;
const COASTAL_CLIFF_M: f32 = 140.0;
const HIGH_ZOOM_FRINGE_M: f32 = -50.0;

impl TerrariumTile {
    /// Lift imagery onto sea level for a render copy of a sanitized DEM.
    /// An optional row-major mask (one flag per texel) identifies ocean
    /// including spurious raised shoals. Supply the pixel spacing in
    /// metres to blend out resampling spikes at the waterline. A mismatched
    /// mask is ignored.
    /// Follow submerged pixels connected to deep water within this tile.
    /// The seed is below the lowest exposed land, so isolated inland basins
    /// and below-sea-level fields retain their relief. Returns whether changed.
    pub fn drape_ocean_surface(&mut self, ocean: Option<&[bool]>, pixel_m: f32) -> bool {
        const OCEAN_SEED_M: f32 = -500.0;
        if self.heights_m.iter().all(|&h| h < OCEAN_SEED_M) {
            self.heights_m.fill(0.0);
            return true;
        }
        let coast = ocean.filter(|mask| mask.len() == self.heights_m.len());
        let mut changed = coast.is_some_and(|mask| self.drape_coastline(mask, pixel_m));
        for i in 0..self.heights_m.len() {
            if self.heights_m.get(i).is_some_and(|&h| h < OCEAN_SEED_M) {
                self.raise_submerged(i);
                changed = true;
            }
        }
        changed
    }

    pub(super) fn raise_submerged(&mut self, seed: usize) {
        let width = self.width as usize;
        let height = self.height as usize;
        let mut pending = VecDeque::from([seed]);
        while let Some(p) = pending.pop_front() {
            if let Some(h) = self.heights_m.get_mut(p)
                && *h < 0.0
            {
                *h = 0.0;
                pending.extend(
                    neighbors_4(p % width, p / width, width, height)
                        .into_iter()
                        .flatten(),
                );
            }
        }
    }

    // Coarse source DEMs can straddle a sandy spit or interpolate from
    // offshore depths into a narrow island. Limit only the very steep
    // edge texels. Fade the correction over the next few land samples.
    fn drape_coastline(&mut self, mask: &[bool], spacing_m: f32) -> bool {
        let width = self.width as usize;
        let height = self.height as usize;
        let mut changed = false;
        let mut seen = mask.to_vec();
        let mut queue = VecDeque::new();
        for (i, (h, &sea)) in self.heights_m.iter_mut().zip(mask).enumerate() {
            if sea {
                changed |= *h != 0.0;
                *h = 0.0;
            } else if spacing_m.is_finite()
                && spacing_m > 0.0
                && neighbors_4(i % width, i / width, width, height)
                    .into_iter()
                    .flatten()
                    .any(|p| mask.get(p).copied() == Some(true))
            {
                queue.push_back((i, 1_u8));
            }
        }
        while let Some((i, distance)) = queue.pop_front() {
            let Some(done) = seen.get_mut(i) else {
                continue;
            };
            if *done {
                continue;
            }
            *done = true;
            // Low-resolution bathymetry can extend beneath a narrow
            // island. Raise only the negative component touching the sea.
            if self.heights_m.get(i).is_some_and(|&h| h < 0.0) && distance == 1 {
                self.raise_submerged(i);
                changed = true;
            }
            let d = f32::from(distance);
            let limit = (0.26 + (d - 1.0) * 0.71) * spacing_m;
            if let Some(h) = self.heights_m.get_mut(i)
                && h.abs() > limit
            {
                let weight = (2.0 - 0.25 * d).clamp(0.0, 1.0);
                *h += (h.clamp(-limit, limit) - *h) * weight;
                changed = true;
            }
            if distance < 7 {
                queue.extend(
                    neighbors_4(i % width, i / width, width, height)
                        .into_iter()
                        .flatten()
                        .map(|n| (n, distance + 1)),
                );
            }
        }
        changed
    }

    /// Detects and inpaints Mapzen Terrarium nodata voids (`-32_768 m` / resampled coastal
    /// cliffs) for a Web Mercator tile at `zoom`, preserving smooth deep-ocean bathymetry and
    /// real relief. Returns the number of replaced texels (`0` when the tile is already clean).
    pub fn sanitize_nodata(&mut self, zoom: u8) -> usize {
        // Resampling across a nodata boundary can overshoot on *both*
        // sides of zero. At coarse zoom neither peak need be a deep void.
        let paired = (8..=12).contains(&zoom) && self.heights_m.iter().any(|&h| h < -55.0);
        if !paired && !self.has_potential_voids(zoom) {
            return 0;
        }
        let width = self.width as usize;
        let height = self.height as usize;
        if width == 0 || height == 0 || self.heights_m.len() != width.saturating_mul(height) {
            return 0;
        }
        let (mut void_mask, mut queue, mut replaced) = self.seed_void_mask(zoom, width, height);
        self.flood_void_fringe(
            zoom,
            width,
            height,
            &mut void_mask,
            &mut queue,
            &mut replaced,
        );
        // Keep these local repairs out of the flood. An isolated spike
        // must never seed a flood of otherwise valid deep water.
        if paired {
            replaced += self.mask_coastal_ringing(&mut void_mask);
        }
        if replaced > 0 {
            self.inpaint_wavefront(width, height, &mut void_mask);
        }
        replaced
    }

    /// Locate the positive/negative pairs seen in resampled coastal DEMs.
    /// Require a steep sign change in adjacent texels *and* a predominantly
    /// flat, near-sea-level neighbourhood. Continuous cliffs and peaks without
    /// the adjacent trough retain their measured heights.
    fn mask_coastal_ringing(&self, mask: &mut [bool]) -> usize {
        let mut changed = 0_usize;
        for (i, &h) in self.heights_m.iter().enumerate() {
            if h <= 65.0 || !self.window(i, 1).any(|(_, z)| z < -55.0_f32.max(0.25 * h)) {
                continue;
            }
            let mut total = 0_u32;
            let mut flat = 0_u32;
            for (_, z) in self.window(i, 4) {
                total = total.wrapping_add(1);
                flat += u32::from(z.abs() < 32.0);
            }
            if total < 25 || flat * 4 < total * 3 {
                continue;
            }
            for (j, z) in self.window(i, 2) {
                if z.abs() > 35.0
                    && let Some(flag) = mask.get_mut(j)
                    && !*flag
                {
                    *flag = true;
                    changed = changed.wrapping_add(1);
                }
            }
        }
        changed
    }

    fn window(&self, i: usize, radius: usize) -> impl Iterator<Item = (usize, f32)> + '_ {
        let width = self.width as usize;
        let (x, y) = (i % width, i / width);
        let cols = x.saturating_sub(radius)..=x.saturating_add(radius).min(width - 1);
        let rows =
            y.saturating_sub(radius)..=y.saturating_add(radius).min(self.height as usize - 1);
        rows.flat_map(move |row| cols.clone().map(move |col| row * width + col))
            .filter_map(|j| self.heights_m.get(j).map(|&h| (j, h)))
    }

    fn has_potential_voids(&self, zoom: u8) -> bool {
        self.heights_m.iter().any(|&h| {
            !h.is_finite()
                || !(EARTH_MIN_PHYSICAL_M..=EARTH_MAX_PHYSICAL_M).contains(&h)
                || (zoom >= 9 && h < DEEP_VOID_SEED_M)
                || (zoom >= 11 && h < COASTAL_VOID_SEED_M)
        })
    }

    fn seed_void_mask(
        &self,
        zoom: u8,
        width: usize,
        height: usize,
    ) -> (Vec<bool>, VecDeque<usize>, usize) {
        let len = self.heights_m.len();
        let mut void_mask = vec![false; len];
        let mut queue = VecDeque::new();
        let mut replaced = 0_usize;

        for (idx, &h) in self.heights_m.iter().enumerate() {
            let x = idx % width;
            let y = idx / width;
            let is_seed = is_physical_void(h) || self.is_cliff_void(zoom, x, y, width, height, h);
            if is_seed && let Some(slot) = void_mask.get_mut(idx) {
                *slot = true;
                queue.push_back(idx);
                replaced = replaced.wrapping_add(1);
            }
        }
        (void_mask, queue, replaced)
    }

    fn is_cliff_void(
        &self,
        zoom: u8,
        x: usize,
        y: usize,
        width: usize,
        height: usize,
        h: f32,
    ) -> bool {
        let deep = zoom >= 9 && h < DEEP_VOID_SEED_M;
        let coastal = zoom >= 11 && h < COASTAL_VOID_SEED_M;
        if !deep && !coastal {
            return false;
        }
        neighbors_4(x, y, width, height)
            .into_iter()
            .flatten()
            .filter_map(|nidx| self.heights_m.get(nidx).copied())
            .any(|nh| {
                nh.is_finite()
                    && ((deep && nh - h > DEEP_CLIFF_M) || (coastal && nh - h > COASTAL_CLIFF_M))
            })
    }

    fn flood_void_fringe(
        &self,
        zoom: u8,
        width: usize,
        height: usize,
        void_mask: &mut [bool],
        queue: &mut VecDeque<usize>,
        replaced: &mut usize,
    ) {
        let fringe_limit = if zoom >= 10 {
            HIGH_ZOOM_FRINGE_M
        } else {
            DEEP_VOID_SEED_M
        };
        while let Some(idx) = queue.pop_front() {
            let x = idx % width;
            let y = idx / width;
            for nidx in neighbors_4(x, y, width, height).into_iter().flatten() {
                let already_void = void_mask.get(nidx).copied().unwrap_or(true);
                let nh = self.heights_m.get(nidx).copied().unwrap_or(0.0);
                if !already_void
                    && (!nh.is_finite() || nh < fringe_limit)
                    && let Some(slot) = void_mask.get_mut(nidx)
                {
                    *slot = true;
                    queue.push_back(nidx);
                    *replaced = replaced.wrapping_add(1);
                }
            }
        }
    }

    fn inpaint_wavefront(&mut self, width: usize, height: usize, void_mask: &mut [bool]) {
        let len = void_mask.len();
        let mut wave = VecDeque::new();
        let mut queued = vec![false; len];

        for (idx, &is_void) in void_mask.iter().enumerate() {
            if !is_void {
                continue;
            }
            let x = idx % width;
            let y = idx / width;
            let touches_valid = neighbors_4(x, y, width, height)
                .into_iter()
                .flatten()
                .any(|nidx| void_mask.get(nidx) == Some(&false));
            if touches_valid && let Some(q) = queued.get_mut(idx) {
                *q = true;
                wave.push_back(idx);
            }
        }

        while let Some(idx) = wave.pop_front() {
            let x = idx % width;
            let y = idx / width;
            let mut sum = 0.0_f64;
            let mut count = 0_u32;
            for nidx in neighbors_4(x, y, width, height).into_iter().flatten() {
                if void_mask.get(nidx) == Some(&false)
                    && let Some(&nh) = self.heights_m.get(nidx)
                    && nh.is_finite()
                {
                    sum += f64::from(nh);
                    count = count.wrapping_add(1);
                }
            }
            if count > 0 {
                if let Some(h) = self.heights_m.get_mut(idx) {
                    *h = (sum / f64::from(count)) as f32;
                }
                if let Some(v) = void_mask.get_mut(idx) {
                    *v = false;
                }
                for nidx in neighbors_4(x, y, width, height).into_iter().flatten() {
                    if void_mask.get(nidx) == Some(&true)
                        && queued.get(nidx) == Some(&false)
                        && let Some(q) = queued.get_mut(nidx)
                    {
                        *q = true;
                        wave.push_back(nidx);
                    }
                }
            }
        }

        for (idx, &still_void) in void_mask.iter().enumerate() {
            if still_void && let Some(h) = self.heights_m.get_mut(idx) {
                *h = 0.0;
            }
        }
    }
}

fn is_physical_void(h: f32) -> bool {
    !h.is_finite() || !(EARTH_MIN_PHYSICAL_M..=EARTH_MAX_PHYSICAL_M).contains(&h)
}

fn neighbors_4(x: usize, y: usize, width: usize, height: usize) -> [Option<usize>; 4] {
    [
        (x > 0).then(|| y.saturating_mul(width).saturating_add(x.saturating_sub(1))),
        (x.wrapping_add(1) < width)
            .then(|| y.saturating_mul(width).saturating_add(x.wrapping_add(1))),
        (y > 0).then(|| y.saturating_sub(1).saturating_mul(width).saturating_add(x)),
        (y.wrapping_add(1) < height)
            .then(|| y.wrapping_add(1).saturating_mul(width).saturating_add(x)),
    ]
}
