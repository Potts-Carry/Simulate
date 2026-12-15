//! Rasterize vector cover at texel centres in a whole tile or a selected
//! sub-tile. Process all rings of each polygon together to preserve holes.

/// Contours in source coordinates. All rings of one feature use even-odd fill.
#[derive(Clone, Debug)]
pub(crate) struct CoverArea {
    pub(crate) extent: f64,
    pub(crate) rings: Vec<Vec<[f64; 2]>>,
}

#[derive(Clone, Copy)]
pub(crate) struct RasterGrid {
    pub(crate) side: usize,
    pub(crate) scale: f64,
    pub(crate) offset: [f64; 2],
}

impl RasterGrid {
    pub(crate) fn fill<'a>(
        self,
        mask: &mut [bool],
        value: bool,
        extent: f64,
        rings: impl Iterator<Item = &'a Vec<[f64; 2]>>,
    ) {
        let Self {
            side,
            scale,
            offset: [dx, dy],
        } = self;
        let project = |[x, y]: [f64; 2]| [x * scale / extent - dx, y * scale / extent - dy];
        // Most features cover only a few texels. A single list of (row, x)
        // avoids allocating a full tile of scanlines for each small polygon.
        let mut crossings = Vec::new();
        for ring in rings {
            let Some(&last) = ring.last() else {
                continue;
            };
            let mut a = project(last);
            for b in ring.iter().copied().map(project) {
                let [ax, ay] = a;
                let [bx, by] = b;
                a = b;
                let start = (ay.min(by) - 0.5).ceil() as usize;
                let end = (ay.max(by) - 0.5).ceil() as usize;
                for y in start..end.min(side) {
                    let x = ax + (bx - ax) * (y as f64 + 0.5 - ay) / (by - ay);
                    crossings.push((y, (x - 0.5).ceil() as usize));
                }
            }
        }
        crossings.sort_unstable();
        for xs in crossings.chunk_by(|a, b| a.0 == b.0) {
            for &[(y, start), (_, end)] in xs.as_chunks::<2>().0 {
                let base = y * side;
                if let Some(run) = mask.get_mut(base + start.min(side)..base + end.min(side)) {
                    run.fill(value);
                }
            }
        }
    }
}

pub(crate) type TileSet = std::collections::BTreeMap<(u32, u32), std::sync::Arc<LandCover>>;

pub(crate) const COVER_SIDE: usize = 512;
pub(crate) mod atlas;

/// One bit per cell for each class present, 32 KiB per occupied plane.
/// The shader reads the rock, ice, sand and grass planes in that order.
pub(crate) struct LandCover {
    trees: Plane,
    materials: [Plane; 4],
}

#[derive(Default)]
struct Plane(Box<[u64]>);

impl Plane {
    fn compress(mask: &[bool]) -> Self {
        if !mask.iter().any(|&v| v) {
            return Self::default();
        }
        let bits = mask
            .as_chunks::<64>()
            .0
            .iter()
            .map(|chunk| {
                chunk
                    .iter()
                    .enumerate()
                    .fold(0_u64, |bits, (bit, &set)| bits | (u64::from(set) << bit))
            })
            .collect();
        Self(bits)
    }

    fn at(&self, index: usize) -> bool {
        self.0
            .get(index / 64)
            .is_some_and(|word| word & (1 << (index % 64)) != 0)
    }
}

impl LandCover {
    pub(crate) fn from_areas(
        forest: &[CoverArea],
        layers: [&[CoverArea]; 4],
        clear_water: impl Fn(&mut [bool], RasterGrid),
    ) -> Option<Self> {
        if forest.is_empty() && layers.iter().all(|v| v.is_empty()) {
            return None;
        }
        let grid = RasterGrid {
            side: COVER_SIDE,
            scale: COVER_SIDE as f64,
            offset: [0.0; 2],
        };
        let mut mask = vec![false; COVER_SIDE * COVER_SIDE];
        let [rock, ice, sand, grass] = layers;
        let materials =
            [(rock, true), (ice, false), (sand, false), (grass, false)].map(|(areas, dry_only)| {
                if areas.is_empty() {
                    return Plane::default();
                }
                mask.fill(false);
                for area in areas {
                    grid.fill(&mut mask, true, area.extent, area.rings.iter());
                }
                if dry_only {
                    clear_water(&mut mask, grid);
                }
                Plane::compress(&mask)
            });
        let trees = if forest.is_empty() {
            Plane::default()
        } else {
            mask.fill(false);
            for area in forest {
                grid.fill(&mut mask, true, area.extent, area.rings.iter());
            }
            for area in rock.iter().chain(ice).chain(sand) {
                grid.fill(&mut mask, false, area.extent, area.rings.iter());
            }
            clear_water(&mut mask, grid);
            Plane::compress(&mask)
        };
        let tile = Self { trees, materials };
        (tile.has_trees() || tile.has_materials()).then_some(tile)
    }

    pub(crate) fn has_trees(&self) -> bool {
        !self.trees.0.is_empty()
    }

    pub(crate) fn has_objects(&self) -> bool {
        let [stone, ..] = &self.materials;
        self.has_trees() || !stone.0.is_empty()
    }

    pub(crate) fn exposed_rock(&self, x: usize, y: usize) -> bool {
        if x >= COVER_SIDE || y >= COVER_SIDE {
            return false;
        }
        let [stone, ice, sand, _] = &self.materials;
        let index = y * COVER_SIDE + x;
        stone.at(index) && !ice.at(index) && !sand.at(index)
    }

    fn has_materials(&self) -> bool {
        self.materials.iter().any(|p| !p.0.is_empty())
    }

    pub(crate) fn contains(&self, x: usize, y: usize) -> bool {
        x < COVER_SIDE && y < COVER_SIDE && self.trees.at(y * COVER_SIDE + x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outcrops_require_dry_bare_rock() -> Result<(), &'static str> {
        let patch = |lo, hi| CoverArea {
            extent: 4.0,
            rings: vec![vec![[lo, lo], [hi, lo], [hi, hi], [lo, hi]]],
        };
        let map = LandCover::from_areas(
            &[],
            [&[patch(-1., 5.)], &[patch(0., 1.)], &[patch(1., 2.)], &[]],
            |mask, grid| grid.fill(mask, false, 4.0, patch(2., 3.).rings.iter()),
        )
        .ok_or("missing outcrop")?;
        assert!(!map.exposed_rock(64, 64));
        assert!(!map.exposed_rock(192, 192));
        assert!(!map.exposed_rock(320, 320));
        assert!(map.exposed_rock(448, 448));
        assert!(!map.exposed_rock(COVER_SIDE, 448));
        assert!(!map.exposed_rock(448, usize::MAX));
        Ok(())
    }

    #[test]
    fn water_sand_and_clearings_exclude_roots_even_on_different_extents() -> Result<(), &'static str>
    {
        let square = |lo, hi| vec![[lo, lo], [hi, lo], [hi, hi], [lo, hi]];
        let forest = CoverArea {
            extent: 100.0,
            rings: vec![square(0., 100.), square(40., 60.)],
        };
        let sand = CoverArea {
            extent: 20.0,
            rings: vec![square(0., 5.)],
        };
        let map = LandCover::from_areas(&[forest], [&[], &[], &[sand], &[]], |mask, grid| {
            grid.fill(mask, false, 4.0, std::iter::once(&square(3., 4.)));
        })
        .ok_or("land_cover")?;
        assert!(map.contains(160, 220) && map.contains(166, 30));
        assert!(!map.contains(4, 4));
        assert!(!map.contains(256, 256));
        assert!(!map.contains(490, 450));
        assert!(!map.contains(COVER_SIDE, 0));
        Ok(())
    }
}
