//! Share the resident elevation tile and projection between tree scatter
//! and light-space terrain. A revision can change after a border backfill.

use glam::DVec3;
use maplibre::{
    coords::{EXTENT, WorldTileCoords},
    tcs::tiles::Tiles,
    terrain::{DemTile, DemTileComponent, LoadedDem, TerrainCoverageIndex},
};
use std::sync::{Arc, Weak};

#[derive(Clone, Copy)]
pub(super) struct Surface<'a> {
    dem: &'a LoadedDem,
    coords: WorldTileCoords,
    scale: f64,
    exaggeration: f64,
    radius: f64,
}

/// Weak identity keeps the cache from pinning old imagery or DEMs.
pub(super) struct Revision {
    dem: Weak<DemTile>,
    revision: u32,
    coords: WorldTileCoords,
    exaggeration: f64,
    radius: f64,
}

impl Revision {
    pub(super) fn matches(&self, source: &Surface<'_>) -> bool {
        self.coords == source.coords
            && self.revision == source.dem.revision
            && self.dem.as_ptr() == Arc::as_ptr(source.dem.as_ref())
            && self.radius == source.radius
            && self.exaggeration == source.exaggeration
    }
}

impl<'a> Surface<'a> {
    pub(super) fn get(
        tile: WorldTileCoords,
        cover: &TerrainCoverageIndex,
        tiles: &'a Tiles,
        radius: f64,
    ) -> Option<Self> {
        let coords = cover.loaded_dem_for(tile)?;
        let zoom = u8::from(coords.z);
        if zoom < 11 {
            return None;
        }
        let DemTileComponent::Loaded(dem) = tiles.query::<&DemTileComponent>(coords)? else {
            return None;
        };
        Some(Self {
            dem,
            coords,
            scale: 2.0_f64.powi(i32::from(zoom)),
            exaggeration: cover.exaggeration(),
            radius,
        })
    }

    pub(super) fn revision(&self) -> Revision {
        Revision {
            dem: Arc::downgrade(self.dem.as_ref()),
            revision: self.dem.revision,
            coords: self.coords,
            exaggeration: self.exaggeration,
            radius: self.radius,
        }
    }

    pub(super) fn sample(&self, [u, v]: [f64; 2]) -> (DVec3, f64) {
        let h = self.dem.elevation_at_tile_coords(
            (u * self.scale - f64::from(self.coords.x)) * EXTENT,
            (v * self.scale - f64::from(self.coords.y)) * EXTENT,
        ) * self.exaggeration;
        (globe([u, v]) * (self.radius + h), h)
    }
}

pub(super) fn globe([u, v]: [f64; 2]) -> DVec3 {
    let (sin, cos) = ((u - 0.5) * std::f64::consts::TAU).sin_cos();
    let y = ((0.5 - v) * std::f64::consts::TAU).sinh();
    DVec3::new(sin, y, cos).normalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile() -> Result<LoadedDem, Box<dyn std::error::Error>> {
        let flat = DemTile::from_raw_parts(1, 5, vec![13; 100], [1.0, 0.0, 0.0, 0.0], 13.0, 13.0)?;
        Ok(LoadedDem::new(flat))
    }

    fn surface(dem: &LoadedDem) -> Surface<'_> {
        Surface {
            dem,
            coords: WorldTileCoords::default(),
            scale: 1.0,
            radius: 6371000.0,
            exaggeration: 1.0,
        }
    }

    #[test]
    fn invalidate_on_reload_backfill_or_new_vertical_scale()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut dem = tile()?;
        let key = surface(&dem).revision();
        let same = dem.clone();
        assert!(key.matches(&surface(&same)));
        assert!(!key.matches(&surface(&tile()?)));
        dem.revision = dem.revision.wrapping_add(1);
        assert!(!key.matches(&surface(&dem)));
        let mut raised = surface(&same);
        raised.exaggeration = 2.0;
        assert!(!key.matches(&raised));
        let (p, h) = raised.sample([0.5, 0.5]);
        assert_eq!(h, 26.0);
        assert_eq!(p, DVec3::Z * (6371000.0 + h));
        drop(dem);
        drop(same);
        assert!(key.dem.upgrade().is_none());
        Ok(())
    }
}
