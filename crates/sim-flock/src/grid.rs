//! Zero-allocation counting-sort uniform 3D spatial hash grid.

const HASH_PX: i32 = 73_856_093;
const HASH_PY: i32 = 19_349_663;
const HASH_PZ: i32 = 83_492_791;
const MAX_K_SHELL: i32 = 4;
const MAX_METRIC_SHELL: i32 = 2;
const BUCKET_DEDUP_CAP: usize = 27;

/// Reusable counting-sort 3D spatial hash grid supporting exact topological
/// `k`-nearest-neighbor search and bounded metric radius queries.
#[derive(Debug, Clone)]
pub struct SpatialGrid {
    cell_size: f32,
    inv_cell_size: f32,
    mask: usize,
    counts: Vec<u32>,
    offsets: Vec<u32>,
    cursor: Vec<u32>,
    sorted_indices: Vec<u32>,
    agent_count: usize,
}

impl SpatialGrid {
    /// Allocates a grid sized for at least `capacity` agents with zero per-step reallocation.
    #[must_use]
    pub fn with_capacity(capacity: usize, cell_size: f32) -> Self {
        let cs = cell_size.max(0.25);
        let table_size = capacity.max(64).saturating_mul(2).next_power_of_two();
        Self {
            cell_size: cs,
            inv_cell_size: 1.0 / cs,
            mask: table_size.saturating_sub(1),
            counts: vec![0; table_size],
            offsets: vec![0; table_size],
            cursor: vec![0; table_size],
            sorted_indices: vec![0; capacity],
            agent_count: 0,
        }
    }

    /// Current cell edge length in metres.
    #[must_use]
    pub fn cell_size(&self) -> f32 {
        self.cell_size
    }

    /// Rebuilds the counting-sort index over `pos_x/y/z` with zero heap allocations
    /// when `pos_x.len()` fits within the preallocated capacity.
    pub fn rebuild(&mut self, pos_x: &[f32], pos_y: &[f32], pos_z: &[f32], cell_size: f32) {
        let n = pos_x.len().min(pos_y.len()).min(pos_z.len());
        self.cell_size = cell_size.max(0.25);
        self.inv_cell_size = 1.0 / self.cell_size;
        self.agent_count = n;

        let needed_table = n.max(64).saturating_mul(2).next_power_of_two();
        if self.counts.len() < needed_table {
            self.counts.resize(needed_table, 0);
            self.offsets.resize(needed_table, 0);
            self.cursor.resize(needed_table, 0);
            self.mask = needed_table.saturating_sub(1);
        }
        if self.sorted_indices.len() < n {
            self.sorted_indices.resize(n, 0);
        }

        self.counts.fill(0);
        let inv = self.inv_cell_size;
        let mask = self.mask;

        for ((&px, &py), &pz) in pos_x.iter().zip(pos_y.iter()).zip(pos_z.iter()).take(n) {
            let bucket = hash_bucket(
                cell_coord(px, inv),
                cell_coord(py, inv),
                cell_coord(pz, inv),
                mask,
            );
            if let Some(slot) = self.counts.get_mut(bucket) {
                *slot = slot.wrapping_add(1);
            }
        }

        let mut running: u32 = 0;
        for ((&cnt, off), cur) in self
            .counts
            .iter()
            .zip(self.offsets.iter_mut())
            .zip(self.cursor.iter_mut())
        {
            *off = running;
            *cur = running;
            running = running.wrapping_add(cnt);
        }

        for (idx, ((&px, &py), &pz)) in pos_x
            .iter()
            .zip(pos_y.iter())
            .zip(pos_z.iter())
            .take(n)
            .enumerate()
        {
            let bucket = hash_bucket(
                cell_coord(px, inv),
                cell_coord(py, inv),
                cell_coord(pz, inv),
                mask,
            );
            if let Some(cur) = self.cursor.get_mut(bucket) {
                let dst = *cur as usize;
                *cur = cur.wrapping_add(1);
                if let Some(slot) = self.sorted_indices.get_mut(dst) {
                    *slot = idx as u32;
                }
            }
        }
    }

    /// Finds up to `7` exact nearest neighbors for `agent_idx` using expanding 3D shells.
    ///
    /// Returns the number of neighbors written into `out_idx` and `out_d2`.
    pub fn find_k_nearest(
        &self,
        agent_idx: usize,
        query: [f32; 3],
        coords: (&[f32], &[f32], &[f32]),
        out_idx: &mut [u32; 7],
        out_d2: &mut [f32; 7],
    ) -> usize {
        let [qx, qy, qz] = query;
        let (pos_x, pos_y, pos_z) = coords;
        let mut topk = TopK::new(out_idx, out_d2);
        let inv = self.inv_cell_size;
        let cx = cell_coord(qx, inv);
        let cy = cell_coord(qy, inv);
        let cz = cell_coord(qz, inv);
        let min_frac = min_cell_margin(qx * inv - cx as f32)
            .min(min_cell_margin(qy * inv - cy as f32))
            .min(min_cell_margin(qz * inv - cz as f32));

        let mut seen_r1 = [usize::MAX; BUCKET_DEDUP_CAP];
        let mut seen_r1_len: usize = 0;

        for radius in 0..=MAX_K_SHELL {
            self.visit_shell(cx, cy, cz, radius, &mut seen_r1, &mut seen_r1_len, |j| {
                if j != agent_idx
                    && let (Some(&nx), Some(&ny), Some(&nz)) =
                        (pos_x.get(j), pos_y.get(j), pos_z.get(j))
                {
                    let dx = nx - qx;
                    let dy = ny - qy;
                    let dz = nz - qz;
                    let d2 = dx * dx + dy * dy + dz * dz;
                    topk.insert(j as u32, d2, radius >= 2);
                }
            });
            if topk.count >= 7 {
                let next_lower = ((radius as f32) + min_frac) * self.cell_size;
                if topk.max_d2 <= next_lower * next_lower {
                    break;
                }
            }
        }
        topk.count
    }

    /// Calls `visitor(neighbor_idx)` for each candidate within `radius` metres (may include
    /// points slightly beyond `radius`; caller checks exact squared distance).
    pub fn for_each_in_radius<F>(&self, qx: f32, qy: f32, qz: f32, radius: f32, mut visitor: F)
    where
        F: FnMut(usize),
    {
        let inv = self.inv_cell_size;
        let cx = cell_coord(qx, inv);
        let cy = cell_coord(qy, inv);
        let cz = cell_coord(qz, inv);
        let max_shell = (radius * inv).ceil().max(1.0) as i32;
        let shell = max_shell.min(MAX_METRIC_SHELL);
        let mut seen = [usize::MAX; BUCKET_DEDUP_CAP];
        let mut seen_len: usize = 0;

        for dz in -shell..=shell {
            for dy in -shell..=shell {
                for dx in -shell..=shell {
                    let bucket = hash_bucket(
                        cx.wrapping_add(dx),
                        cy.wrapping_add(dy),
                        cz.wrapping_add(dz),
                        self.mask,
                    );
                    if shell <= 1 && !insert_unique_bucket(&mut seen, &mut seen_len, bucket) {
                        continue;
                    }
                    self.visit_bucket(bucket, &mut visitor);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn visit_shell<F>(
        &self,
        cx: i32,
        cy: i32,
        cz: i32,
        radius: i32,
        seen_r1: &mut [usize; BUCKET_DEDUP_CAP],
        seen_r1_len: &mut usize,
        mut visitor: F,
    ) where
        F: FnMut(usize),
    {
        for dz in -radius..=radius {
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    if dx.abs().max(dy.abs()).max(dz.abs()) != radius {
                        continue;
                    }
                    let bucket = hash_bucket(
                        cx.wrapping_add(dx),
                        cy.wrapping_add(dy),
                        cz.wrapping_add(dz),
                        self.mask,
                    );
                    if radius <= 1 && !insert_unique_bucket(seen_r1, seen_r1_len, bucket) {
                        continue;
                    }
                    self.visit_bucket(bucket, &mut visitor);
                }
            }
        }
    }

    fn visit_bucket<F>(&self, bucket: usize, visitor: &mut F)
    where
        F: FnMut(usize),
    {
        let (Some(&start), Some(&count)) = (self.offsets.get(bucket), self.counts.get(bucket))
        else {
            return;
        };
        let begin = start as usize;
        let end = begin.saturating_add(count as usize).min(self.agent_count);
        for &raw in self
            .sorted_indices
            .iter()
            .skip(begin)
            .take(end.saturating_sub(begin))
        {
            visitor(raw as usize);
        }
    }
}

#[inline]
fn cell_coord(value: f32, inv_cell_size: f32) -> i32 {
    (value * inv_cell_size).floor() as i32
}

#[inline]
fn min_cell_margin(frac: f32) -> f32 {
    let f = frac.clamp(0.0, 1.0);
    f.min(1.0 - f)
}

#[inline]
fn hash_bucket(ix: i32, iy: i32, iz: i32, mask: usize) -> usize {
    let h = ix.wrapping_mul(HASH_PX) ^ iy.wrapping_mul(HASH_PY) ^ iz.wrapping_mul(HASH_PZ);
    (h as u32 as usize) & mask
}

#[inline]
fn insert_unique_bucket(seen: &mut [usize; BUCKET_DEDUP_CAP], len: &mut usize, b: usize) -> bool {
    for &existing in seen.iter().take(*len) {
        if existing == b {
            return false;
        }
    }
    if let Some(slot) = seen.get_mut(*len) {
        *slot = b;
        *len = len.saturating_add(1);
    }
    true
}

struct TopK<'a> {
    idx: &'a mut [u32; 7],
    d2: &'a mut [f32; 7],
    count: usize,
    max_slot: usize,
    max_d2: f32,
}

impl<'a> TopK<'a> {
    fn new(idx: &'a mut [u32; 7], d2: &'a mut [f32; 7]) -> Self {
        *idx = [u32::MAX; 7];
        *d2 = [f32::INFINITY; 7];
        Self {
            idx,
            d2,
            count: 0,
            max_slot: 0,
            max_d2: f32::INFINITY,
        }
    }

    #[inline]
    fn insert(&mut self, j: u32, dist2: f32, check_dup: bool) {
        if self.count >= 7 && dist2 >= self.max_d2 {
            return;
        }
        if check_dup {
            for &existing in self.idx.iter().take(self.count) {
                if existing == j {
                    return;
                }
            }
        }
        if self.count < 7 {
            let slot = self.count;
            if let (Some(is), Some(ds)) = (self.idx.get_mut(slot), self.d2.get_mut(slot)) {
                *is = j;
                *ds = dist2;
            }
            self.count = self.count.saturating_add(1);
            if self.count == 7 {
                self.recompute_max();
            }
            return;
        }
        let slot = self.max_slot;
        if let (Some(is), Some(ds)) = (self.idx.get_mut(slot), self.d2.get_mut(slot)) {
            *is = j;
            *ds = dist2;
        }
        self.recompute_max();
    }

    #[inline]
    fn recompute_max(&mut self) {
        let mut best_slot = 0usize;
        let mut best_d2 = -1.0f32;
        for (slot, &d2) in self.d2.iter().enumerate() {
            if d2 > best_d2 {
                best_d2 = d2;
                best_slot = slot;
            }
        }
        self.max_slot = best_slot;
        self.max_d2 = best_d2;
    }
}
