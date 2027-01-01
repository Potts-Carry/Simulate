//! Faces the host redraws while the simulation runs, such as a radar scope.
//!
//! An airframe's faces are baked once into its [`super::DisplayAtlas`]. A
//! [`LiveFace`] is a picture that takes the place of the baked drawing on
//! every screen named after it. It is refreshed in bands of rows, so a host can
//! spread one redraw over several frames. A picture that is on the graphics card already
//! stays there: the face keeps a handle to it, a [`Card`].

use std::borrow::Cow;

use super::atlas::{downsample, linear_table};
use super::{FACE_PX, placard, screens};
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
const ROW_BYTES: usize = (FACE_PX * 4) as usize;

/// A square sRGB picture, and which bands of it changed when.
/// `a` goes unused.
#[derive(Clone, Debug)]
pub(crate) struct LiveFace {
    linear: [f32; 256],
    /// The picture in memory; empty while there never was one.
    picture: Vec<u8>,
    /// What the face shows in its place.
    card: Option<Card>,
    /// The redraw that last changed each band, counted from one.
    revisions: [u64; BANDS],
    redraws: u64,
}

/// The picture of a whole screen on the graphics card, and the face's part of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Card {
    /// The picture, at the size of its screen.
    pub(crate) texture: wgpu::Texture,
    /// Column and row of the face on that screen.
    pub(crate) tile: [u32; 2],
}

/// Part of one mip level of a [`LiveFace`]: whole rows, tightly packed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FaceRows<'a> {
    /// Side of the level, texels.
    pub(crate) side: u32,
    pub(crate) first_row: u32,
    pub(crate) rows: u32,
    pub(crate) rgba: Cow<'a, [u8]>,
}

impl LiveFace {
    /// An unlit black face.
    pub(crate) fn dark() -> Self {
        Self {
            linear: linear_table(),
            picture: Vec::new(),
            card: None,
            revisions: [0; BANDS],
            redraws: 0,
        }
    }

    /// Shows `card` as it is drawn now.
    pub(crate) fn show(&mut self, card: Card) {
        self.redraws = self.redraws.wrapping_add(1);
        self.revisions = [self.redraws; BANDS];
        self.card = Some(card);
    }

    /// What the face shows, while that is on the graphics card.
    pub(crate) const fn card(&self) -> Option<&Card> {
        self.card.as_ref()
    }

    /// Replaces whole bands from `first_row` down with `rgba`.
    pub(crate) fn redraw(&mut self, first_row: u32, rgba: &[u8]) -> Result<(), MapAdapterError> {
        let band_bytes = ROW_BYTES * LIVE_FACE_BAND_PX as usize;
        let at = first_row as usize * ROW_BYTES;
        self.picture.resize(ROW_BYTES * FACE_PX as usize, 0);
        let whole = first_row.is_multiple_of(LIVE_FACE_BAND_PX)
            && !rgba.is_empty()
            && rgba.len().is_multiple_of(band_bytes);
        let place = self
            .picture
            .get_mut(at..at + rgba.len())
            .filter(|_| whole)
            .ok_or(MapAdapterError::LiveFaceRows {
                first_row,
                bytes: rgba.len(),
            })?;
        self.redraws = self.redraws.wrapping_add(1);
        if self.card.take().is_some() {
            // The atlas has the other picture on every band, whatever this one had before.
            self.revisions = [self.redraws; BANDS];
        }
        let first_band = (first_row / LIVE_FACE_BAND_PX) as usize;
        let bands = place
            .chunks_exact_mut(band_bytes)
            .zip(rgba.chunks_exact(band_bytes));
        for ((old, new), revision) in bands.zip(self.revisions.iter_mut().skip(first_band)) {
            if *old != *new {
                old.copy_from_slice(new);
                *revision = self.redraws;
            }
        }
        Ok(())
    }

    /// The redraw that last changed each band; zero where none has.
    pub(crate) const fn revisions(&self) -> [u64; BANDS] {
        self.revisions
    }

    /// `band` averaged down to a face that leaves out its `dropped` finest levels; `None`
    /// for a band off the face, or with too few rows for that.
    pub(crate) fn band(&self, band: u32, dropped: u32) -> Option<FaceRows<'_>> {
        if dropped > LIVE_FACE_BAND_PX.trailing_zeros() {
            return None;
        }
        let bytes = ROW_BYTES * LIVE_FACE_BAND_PX as usize;
        let finest = self.picture.chunks_exact(bytes).nth(band as usize)?;
        let mut rgba = Cow::Borrowed(finest);
        for level in 0..dropped {
            let coarser = downsample(
                &rgba,
                FACE_PX >> level,
                LIVE_FACE_BAND_PX >> level,
                &self.linear,
            );
            rgba = Cow::Owned(coarser);
        }
        Some(FaceRows {
            side: FACE_PX >> dropped,
            first_row: (band * LIVE_FACE_BAND_PX) >> dropped,
            rows: LIVE_FACE_BAND_PX >> dropped,
            rgba,
        })
    }
}

/// The name of the picture on the screen `part` and where the atlas holds it,
/// as `[u0, v0, du, dv]`; `None` for a part that is no screen.
pub(crate) fn live_place(part: &UsdMeshPart) -> Option<(Cow<'_, str>, [f32; 4])> {
    let PartSurface::Screen { uv_rect } = part.surface else {
        return None;
    };
    let printed = || placard::drawing_key(&part.prim_path).map(Cow::Borrowed);
    let name = screens::screen_name(&part.prim_path).or_else(printed)?;
    Some((name, uv_rect))
}
