//! Faces the host redraws while the simulation runs, such as a radar scope.
//!
//! An airframe's faces are baked once into its [`super::DisplayAtlas`]. A
//! [`LiveFace`] is a picture that takes the place of the baked drawing on
//! every screen named after it. It is refreshed in bands of rows, so a host can
//! spread one redraw over several frames.

use super::atlas::{coarser_texel, linear_table};
use super::{FACE_PX, placard};
use crate::MapAdapterError;
use crate::usd_aircraft::{PartSurface, UsdMeshPart};

#[cfg(test)]
mod tests;

/// Side of a live face's square picture, pixels.
pub const LIVE_FACE_PX: u32 = FACE_PX;
/// Rows of a live face redrawn together.
pub const LIVE_FACE_BAND_PX: u32 = 64;
/// Bands in one face.
pub(crate) const BANDS: usize = (FACE_PX / LIVE_FACE_BAND_PX) as usize;
/// Mip levels on which a face still covers whole texels.
const LEVELS: u32 = FACE_PX.trailing_zeros() + 1;
const ROW_BYTES: usize = (FACE_PX * 4) as usize;

/// A square sRGB picture with its mip levels, and which bands changed when.
/// `a` goes unused.
#[derive(Clone, Debug)]
pub(crate) struct LiveFace {
    linear: [f32; 256],
    levels: Vec<Vec<u8>>,
    /// The redraw that last changed each band, counted from one.
    revisions: [u64; BANDS],
    redraws: u64,
}

/// Part of one mip level of a [`LiveFace`]: whole rows, tightly packed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FaceRows<'a> {
    /// Side of the level, texels.
    pub(crate) side: u32,
    pub(crate) first_row: u32,
    pub(crate) rows: u32,
    pub(crate) rgba: &'a [u8],
}

/// Rows of `level` that `band` covers, wholly or in part.
const fn level_rows(level: u32, band: u32) -> [u32; 2] {
    let first = band * LIVE_FACE_BAND_PX;
    let last = first + LIVE_FACE_BAND_PX - 1;
    [first >> level, (last >> level) + 1]
}

impl LiveFace {
    /// An unlit black face.
    pub(crate) fn dark() -> Self {
        Self {
            linear: linear_table(),
            levels: (0..LEVELS)
                .map(|level| vec![0; ((FACE_PX >> level).pow(2) * 4) as usize])
                .collect(),
            revisions: [0; BANDS],
            redraws: 0,
        }
    }

    /// Replaces whole bands from `first_row` down with `rgba`.
    pub(crate) fn redraw(&mut self, first_row: u32, rgba: &[u8]) -> Result<(), MapAdapterError> {
        let band_bytes = ROW_BYTES * LIVE_FACE_BAND_PX as usize;
        let at = first_row as usize * ROW_BYTES;
        let whole = first_row.is_multiple_of(LIVE_FACE_BAND_PX)
            && !rgba.is_empty()
            && rgba.len().is_multiple_of(band_bytes);
        let place = self
            .levels
            .first_mut()
            .and_then(|finest| finest.get_mut(at..at + rgba.len()))
            .filter(|_| whole)
            .ok_or(MapAdapterError::LiveFaceRows {
                first_row,
                bytes: rgba.len(),
            })?;
        self.redraws = self.redraws.wrapping_add(1);
        let mut changed = [false; BANDS];
        let first_band = first_row / LIVE_FACE_BAND_PX;
        for ((band, old), new) in (first_band..)
            .zip(place.chunks_exact_mut(band_bytes))
            .zip(rgba.chunks_exact(band_bytes))
        {
            if *old != *new {
                old.copy_from_slice(new);
                if let Some(flag) = changed.get_mut(band as usize) {
                    *flag = true;
                }
            }
        }
        for (band, _) in (0u32..).zip(changed).filter(|(_, changed)| *changed) {
            self.coarsen(band);
            if let Some(revision) = self.revisions.get_mut(band as usize) {
                *revision = self.redraws;
            }
        }
        Ok(())
    }

    /// Averages `band` of the finest level down through the others.
    fn coarsen(&mut self, band: u32) {
        let mut finer: Option<&Vec<u8>> = None;
        for (level, texels) in (0u32..).zip(&mut self.levels) {
            if let Some(source) = finer {
                let side = FACE_PX >> level;
                let [first, end] = level_rows(level, band);
                let row = (side * 4) as usize;
                let places = texels.chunks_exact_mut(row).zip(0u32..);
                for (out, y) in places.skip(first as usize).take((end - first) as usize) {
                    for (px, x) in out.as_chunks_mut::<4>().0.iter_mut().zip(0u32..) {
                        *px = coarser_texel(source, [side * 2; 2], [x, y], &self.linear);
                    }
                }
            }
            finer = Some(texels);
        }
    }

    /// The redraw that last changed each band; zero where none has.
    pub(crate) const fn revisions(&self) -> [u64; BANDS] {
        self.revisions
    }

    /// `band` as it stands on every mip level, finest first.
    pub(crate) fn band(&self, band: u32) -> impl Iterator<Item = FaceRows<'_>> {
        (0u32..).zip(&self.levels).filter_map(move |(level, all)| {
            let side = FACE_PX >> level;
            let [first, end] = level_rows(level, band);
            let row = (side * 4) as usize;
            Some(FaceRows {
                side,
                first_row: first,
                rows: end - first,
                rgba: all.get(first as usize * row..end as usize * row)?,
            })
        })
    }
}

/// The name of the picture on the screen `part` and where the atlas holds it,
/// as `[u0, v0, du, dv]`; `None` for a part that is no screen.
pub(crate) fn live_place(part: &UsdMeshPart) -> Option<(&str, [f32; 4])> {
    let PartSurface::Screen { uv_rect } = part.surface else {
        return None;
    };
    Some((placard::drawing_key(&part.prim_path)?, uv_rect))
}
