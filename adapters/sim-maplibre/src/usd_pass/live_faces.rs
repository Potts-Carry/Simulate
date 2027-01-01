//! Copies the host's [`LiveFace`]s over the baked faces of the same name.
//!
//! Only bands that changed since the last copy are uploaded, and only to the finest
//! level; the GPU averages the coarser ones from it. A picture that is on the GPU already
//! is drawn there, and nothing is uploaded for it. A fresh GPU, or
//! an airframe uploaded later, starts from its baked faces and takes every
//! band again.

use std::collections::BTreeMap;

use tracing::{debug, warn};

use super::library::{AircraftLibrary, AssetKey};
use super::textures::TextureUpload;
use crate::usd_aircraft::{BANDS, Card, LIVE_FACE_BAND_PX, LIVE_FACE_PX, LiveFace, live_place};

mod cards;
use cards::CardPipeline;
pub(crate) use cards::unfit;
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
    pipelines: Pipelines,
}

/// What draws on atlases, each built when it is first needed.
#[derive(Default)]
struct Pipelines {
    cards: Option<CardPipeline>,
    levels: Option<LevelPipeline>,
}

impl LiveFacesGpu {
    /// Notes the atlas `asset` was just uploaded to.
    pub(super) fn track(&mut self, asset: AssetKey, texture: wgpu::Texture) {
        self.shown.remove(&asset);
        let levels = None;
        self.atlases.insert(asset, Atlas { texture, levels });
    }

    /// Brings ownship's faces up to date with the library's live pictures: uploads and draws
    /// what changed, and averages the coarser levels from it.
    pub(super) fn refresh(
        &mut self,
        device: &wgpu::Device,
        queue: &impl TextureUpload,
        library: &AircraftLibrary,
    ) {
        let Some((key, asset)) = library.asset_for(true) else {
            return;
        };
        let Some(atlas) = self.atlases.get_mut(&key) else {
            return;
        };
        let shown = self.shown.entry(key).or_default();
        let mut changes = Changes::default();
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
                changes.copy(queue, &atlas.texture, face, target);
            }
        }
        atlas.finish(device, queue, &mut self.pipelines, &changes);
    }
}

/// What of an atlas is new in a frame.
#[derive(Default)]
struct Changes<'a> {
    /// Faces that are still to be drawn from pictures on the card.
    cards: Vec<(Place, &'a Card)>,
    /// The rows to average the coarser levels from.
    stripes: Vec<Stripe>,
}

impl Atlas {
    /// Draws what of `changes` is on the card, and averages the coarser levels.
    fn finish(
        &mut self,
        device: &wgpu::Device,
        queue: &impl TextureUpload,
        pipelines: &mut Pipelines,
        changes: &Changes<'_>,
    ) {
        if changes.stripes.is_empty() {
            return;
        }
        let (texture, format) = (&self.texture, self.texture.format());
        if !changes.cards.is_empty() {
            let cards = &mut pipelines.cards;
            let cards = cards.get_or_insert_with(|| CardPipeline::new(device, format));
            let gpu = (device, queue.queue());
            if let Some(error) = cards.draw(gpu, texture, &changes.cards) {
                warn!(%error, "pictures on the graphics card were not drawn on their screens");
            }
        }
        let levels = &mut pipelines.levels;
        let pipeline = levels.get_or_insert_with(|| LevelPipeline::new(device, format));
        let levels = self
            .levels
            .get_or_insert_with(|| Levels::of(device, pipeline, texture));
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("live face levels"),
        });
        levels.draw(&mut encoder, pipeline, &changes.stripes);
        queue.queue().submit([encoder.finish()]);
    }
}

impl<'a> Changes<'a> {
    /// Uploads the bands of `face` that `shown` does not hold yet to the finest level, or
    /// notes that they are to be drawn there, and notes the rows from the first of them to
    /// the last in every place.
    fn copy(
        &mut self,
        queue: &impl TextureUpload,
        atlas: &wgpu::Texture,
        face: &'a LiveFace,
        shown: &mut Shown,
    ) {
        let mut changed: Option<[u32; 2]> = None;
        for ((band, revision), copied) in (0u32..).zip(face.revisions()).zip(&mut shown.copied) {
            if revision == *copied {
                continue;
            }
            *copied = revision;
            changed = Some([changed.map_or(band, |[first, _]| first), band + 1]);
            if face.card().is_some() {
                continue;
            }
            for place in &shown.places {
                let Some(rows) = face.band(band, place.dropped) else {
                    continue;
                };
                let [x, y] = place.origin;
                let at = [x, y + rows.first_row];
                queue.write_rows(atlas, 0, at, [rows.side, rows.rows], &rows.rgba);
            }
        }
        let Some(changed) = changed else {
            return;
        };
        if let Some(card) = face.card() {
            self.cards
                .extend(shown.places.iter().map(|place| (*place, card)));
        }
        self.stripes.extend(shown.places.iter().map(|place| Stripe {
            face: place.origin,
            side: LIVE_FACE_PX >> place.dropped,
            rows: changed.map(|band| (band * LIVE_FACE_BAND_PX) >> place.dropped),
        }));
    }
}
