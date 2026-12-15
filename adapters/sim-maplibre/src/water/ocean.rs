//! Rasterize only the ocean class at DEM pixel centres. Process polygon
//! rings together so mapped islands and nested lagoons keep their relief.

use sim_scenery::{ShoreSample, TerrariumTile, TileId};

use super::mvt::{WaterPolygon, decode_surface};
use super::triangulate::Shore;
use crate::landcover::{CoverArea, RasterGrid};

/// A tile or an overzoomed sub-tile expressed in vector tile coordinates.
pub(crate) struct OceanDrape {
    pub(super) mask: Vec<bool>,
    polygons: Vec<WaterPolygon>,
    sand: Vec<CoverArea>,
    grid: RasterGrid,
    detailed: bool,
}

pub(crate) fn ocean_mask(
    bytes: &[u8],
    tile: TileId,
    vector_zoom: u8,
    side: usize,
) -> Option<OceanDrape> {
    let ratio = 1_u32.checked_shl(u32::from(tile.zoom.checked_sub(vector_zoom)?))?;
    let scale = f64::from(ratio) * side as f64;
    let offset = [tile.x % ratio, tile.y % ratio].map(|n| f64::from(n) * side as f64);
    let grid = RasterGrid {
        side,
        scale,
        offset,
    };
    let mut mask = vec![false; side.checked_mul(side)?];
    let mut data = decode_surface(bytes, false);
    data.polygons.retain(|p| p.ocean);
    if data.polygons.is_empty() {
        return None;
    }
    for poly in &data.polygons {
        grid.fill(
            &mut mask,
            true,
            poly.extent,
            std::iter::once(&poly.exterior).chain(&poly.holes),
        );
    }
    // At fine zoom a child can lie entirely on the dry side of a
    // beach. The parent's buffered shoreline still governs the grade.
    (vector_zoom >= 13 || mask.iter().any(|&water| water)).then_some(OceanDrape {
        mask,
        polygons: data.polygons,
        sand: data.sand,
        grid,
        detailed: vector_zoom >= 13,
    })
}

impl OceanDrape {
    pub(crate) fn apply(&self, dem: &mut TerrariumTile, pixel_m: f32) -> bool {
        if !self.detailed || self.mask.iter().all(|&wet| wet) {
            return dem.drape_ocean_surface(Some(&self.mask), pixel_m);
        }
        let samples = self.samples(pixel_m);
        dem.drape_mapped_coast(&samples, pixel_m)
    }

    fn samples(&self, pixel_m: f32) -> Vec<ShoreSample> {
        let RasterGrid {
            side,
            scale,
            offset: [dx, dy],
        } = self.grid;
        let tile_m = scale * f64::from(pixel_m);
        let coast = Shore::new(tile_m, &self.polygons);
        let beach = Shore::from_rings(
            tile_m,
            self.sand
                .iter()
                .flat_map(|area| area.rings.iter().map(|ring| (ring.as_slice(), area.extent))),
        );
        let mut sand = vec![false; self.mask.len()];
        for area in &self.sand {
            self.grid
                .fill(&mut sand, true, area.extent, area.rings.iter());
        }
        self.mask
            .iter()
            .zip(&sand)
            .enumerate()
            .map(|(i, (&ocean, &on_beach))| {
                let uv = [
                    ((i % side) as f64 + dx + 0.5) / scale,
                    ((i / side) as f64 + dy + 0.5) / scale,
                ];
                let distance_m = if ocean { 0.0 } else { coast.distance(uv) };
                let sand = if on_beach {
                    1.0
                } else if distance_m < 110.0 && !self.sand.is_empty() && !ocean {
                    (1.0 - beach.distance(uv) / 24.0).max(0.0)
                } else {
                    0.0
                };
                ShoreSample {
                    ocean,
                    distance_m,
                    sand,
                }
            })
            .collect()
    }
}
