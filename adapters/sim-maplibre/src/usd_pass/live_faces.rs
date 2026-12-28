//! Copies the host's [`LiveFace`]s over the baked faces of the same name.
//!
//! Only bands that changed since the last copy are uploaded, and only to the finest
//! level; the GPU averages the coarser ones from it. A fresh GPU, or
//! an airframe uploaded later, starts from its baked faces and takes every
//! band again.

use std::collections::BTreeMap;

use tracing::debug;

use super::library::{AircraftLibrary, AssetKey};
use super::textures::TextureUpload;
use crate::usd_aircraft::{BANDS, LIVE_FACE_BAND_PX, LIVE_FACE_PX, LiveFace, live_place};

mod levels;
use levels::{LevelPipeline, Levels, Stripe};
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
    /// when the texture does not hold a live face there, or leaves out more
    /// levels than a band has rows for.
    fn of(uv_rect: [f32; 4], [width, height]: [u32; 2]) -> Option<Self> {
        let [u, v, du, dv] = uv_rect;
        let texels = |part: f32, side: u32| (part * side as f32).round().max(0.0) as u32;
        let side = texels(du, width);
        if side == 0 || side > LIVE_FACE_PX || side != texels(dv, height) {
            return None;
        }
        let dropped = (LIVE_FACE_PX / side).trailing_zeros();
        let origin = [texels(u, width), texels(v, height)];
        let whole = dropped <= LIVE_FACE_BAND_PX.trailing_zeros();
        (whole
            && side << dropped == LIVE_FACE_PX
            && origin.iter().all(|at| at.is_multiple_of(side)))
        .then_some(Self { origin, dropped })
    }
}

/// Where one live face shows on one airframe, and what was copied there.
struct Shown {
    places: Vec<Place>,
    copied: [u64; BANDS],
}

/// An atlas texture live faces are copied into.
struct Atlas {
    texture: wgpu::Texture,
    /// How its coarser levels are drawn, once a face on it has changed.
    levels: Option<Levels>,
}

/// The atlas textures live faces are copied into.
#[derive(Default)]
pub(crate) struct LiveFacesGpu {
    atlases: BTreeMap<AssetKey, Atlas>,
    shown: BTreeMap<AssetKey, BTreeMap<String, Shown>>,
    pipeline: Option<LevelPipeline>,
}

impl LiveFacesGpu {
    /// Notes the atlas `asset` was just uploaded to.
    pub(super) fn track(&mut self, asset: AssetKey, texture: wgpu::Texture) {
        self.shown.remove(&asset);
        let levels = None;
        self.atlases.insert(asset, Atlas { texture, levels });
    }

    /// Brings ownship's faces up to date with the library's live pictures. Uploads what
    /// changed, and returns the commands that average the coarser levels from it. Submit them
    /// before the faces are drawn.
    pub(super) fn refresh(
        &mut self,
        device: &wgpu::Device,
        queue: &impl TextureUpload,
        library: &AircraftLibrary,
    ) -> Option<wgpu::CommandBuffer> {
        let (key, asset) = library.asset_for(true)?;
        let atlas = self.atlases.get_mut(&key)?;
        let shown = self.shown.entry(key).or_default();
        let mut stripes = Vec::new();
        for (name, face) in library.live_faces() {
            if !shown.contains_key(name) {
                let size = [atlas.texture.width(), atlas.texture.height()];
                let faces = asset.parts().iter().filter_map(live_place);
                let places: Vec<_> = faces
                    .filter(|(face, _)| *face == *name)
                    .filter_map(|(_, rect)| Place::of(rect, size))
                    .collect();
                if places.is_empty() {
                    debug!(face = %name, "ownship carries no such screen");
                }
                let copied = [0; BANDS];
                shown.insert(name.clone(), Shown { places, copied });
            }
            if let Some(target) = shown.get_mut(name) {
                stripes.extend(copy_changed(queue, &atlas.texture, face, target));
            }
        }
        atlas.average(device, &mut self.pipeline, &stripes)
    }
}

impl Atlas {
    /// The commands that average the coarser levels of `stripes`, if there are any.
    fn average(
        &mut self,
        device: &wgpu::Device,
        pipeline: &mut Option<LevelPipeline>,
        stripes: &[Stripe],
    ) -> Option<wgpu::CommandBuffer> {
        if stripes.is_empty() {
            return None;
        }
        let texture = &self.texture;
        let pipeline = pipeline.get_or_insert_with(|| LevelPipeline::new(device, texture.format()));
        let levels = self
            .levels
            .get_or_insert_with(|| Levels::of(device, pipeline, texture));
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("live face levels"),
        });
        levels.draw(&mut encoder, pipeline, stripes);
        Some(encoder.finish())
    }
}

/// Uploads the bands of `face` that `shown` does not hold yet to the finest level, and
/// returns the rows from the first of them to the last in every place.
fn copy_changed(
    queue: &impl TextureUpload,
    atlas: &wgpu::Texture,
    face: &LiveFace,
    shown: &mut Shown,
) -> Vec<Stripe> {
    let mut changed: Option<[u32; 2]> = None;
    for ((band, revision), copied) in (0u32..).zip(face.revisions()).zip(&mut shown.copied) {
        if revision == *copied {
            continue;
        }
        *copied = revision;
        changed = Some([changed.map_or(band, |[first, _]| first), band + 1]);
        for place in &shown.places {
            let Some(rows) = face.band(band, place.dropped) else {
                continue;
            };
            let [x, y] = place.origin;
            let at = [x, y + rows.first_row];
            queue.write_rows(atlas, 0, at, [rows.side, rows.rows], &rows.rgba);
        }
    }
    let places = shown.places.iter().filter_map(|place| {
        Some(Stripe {
            face: place.origin,
            side: LIVE_FACE_PX >> place.dropped,
            rows: changed?.map(|band| (band * LIVE_FACE_BAND_PX) >> place.dropped),
        })
    });
    places.collect()
}
