//! Copies the host's [`LiveFace`]s over the baked faces of the same name.
//!
//! Only bands that changed since the last copy are uploaded. A fresh GPU, or
//! an airframe uploaded later, starts from its baked faces and takes every
//! band again.

use std::collections::BTreeMap;

use tracing::debug;

use super::library::{AircraftLibrary, AssetKey};
use super::textures::TextureUpload;
use crate::usd_aircraft::{BANDS, LIVE_FACE_PX, LiveFace, live_place};

#[cfg(test)]
mod tests;

/// A face's square in an atlas texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Place {
    /// Top left texel on the texture's finest level.
    origin: [u32; 2],
    /// Finest levels of the face the texture leaves out, for memory or for the
    /// device's size limit.
    dropped: u32,
}

impl Place {
    /// The place of `uv_rect` in a texture of `width` x `height`, or `None`
    /// when the texture does not hold a live face there.
    fn of(uv_rect: [f32; 4], [width, height]: [u32; 2]) -> Option<Self> {
        let [u, v, du, dv] = uv_rect;
        let texels = |part: f32, side: u32| (part * side as f32).round().max(0.0) as u32;
        let side = texels(du, width);
        if side == 0 || side > LIVE_FACE_PX || side != texels(dv, height) {
            return None;
        }
        let dropped = (LIVE_FACE_PX / side).trailing_zeros();
        let origin = [texels(u, width), texels(v, height)];
        (side << dropped == LIVE_FACE_PX && origin.iter().all(|at| at.is_multiple_of(side)))
            .then_some(Self { origin, dropped })
    }
}

/// Where one live face shows on one airframe, and what was copied there.
struct Shown {
    places: Vec<Place>,
    copied: [u64; BANDS],
}

/// The atlas textures live faces are copied into.
#[derive(Default)]
pub(crate) struct LiveFacesGpu {
    atlases: BTreeMap<AssetKey, wgpu::Texture>,
    shown: BTreeMap<AssetKey, BTreeMap<String, Shown>>,
}

impl LiveFacesGpu {
    /// Notes the atlas `asset` was just uploaded to.
    pub(super) fn track(&mut self, asset: AssetKey, atlas: wgpu::Texture) {
        self.shown.remove(&asset);
        self.atlases.insert(asset, atlas);
    }

    /// Brings ownship's faces up to date with the library's live pictures.
    pub(super) fn refresh(&mut self, queue: &impl TextureUpload, library: &AircraftLibrary) {
        let Some((key, asset)) = library.asset_for(true) else {
            return;
        };
        let Some(atlas) = self.atlases.get(&key) else {
            return;
        };
        let shown = self.shown.entry(key).or_default();
        for (name, face) in library.live_faces() {
            if !shown.contains_key(name) {
                let size = [atlas.width(), atlas.height()];
                let faces = asset.parts().iter().filter_map(live_place);
                let places: Vec<_> = faces
                    .filter(|(face, _)| face == name)
                    .filter_map(|(_, rect)| Place::of(rect, size))
                    .collect();
                if places.is_empty() {
                    debug!(face = %name, "ownship carries no such screen");
                }
                let copied = [0; BANDS];
                shown.insert(name.clone(), Shown { places, copied });
            }
            if let Some(target) = shown.get_mut(name) {
                copy_changed(queue, atlas, face, target);
            }
        }
    }
}

/// Uploads the bands of `face` that `shown` does not hold yet.
fn copy_changed(
    queue: &impl TextureUpload,
    atlas: &wgpu::Texture,
    face: &LiveFace,
    shown: &mut Shown,
) {
    for ((band, revision), copied) in (0u32..).zip(face.revisions()).zip(&mut shown.copied) {
        if revision == *copied {
            continue;
        }
        *copied = revision;
        for place in &shown.places {
            let [x, y] = place.origin;
            let kept = face.band(band).skip(place.dropped as usize);
            for (rows, mip) in kept.zip(0..atlas.mip_level_count()) {
                let at = [x >> mip, (y >> mip) + rows.first_row];
                queue.write_rows(atlas, mip, at, [rows.side, rows.rows], rows.rgba);
            }
        }
    }
}
