//! Placards lettered onto their plates: each [`PartRole::DisplaySurface`]
//! named after a placard gets its wording baked once into the dial atlas, in
//! the panel's own typeface.

use glam::Vec3;
use indicate_instrument_scene::FaceSlot;
use sim_indicate::{FaceBake, FaceTable, bake_placard};
use tracing::warn;

use super::FACE_PX;
use super::atlas::AtlasBuilder;
use crate::usd_aircraft::{PartRole, PartSurface, UsdMeshPart};

/// An airframe's placards and the face slot they are lettered in.
#[derive(Debug, Clone, Default)]
pub(crate) struct Placards {
    /// `(prim path, wording)` of each placard plate.
    pub(crate) plates: Vec<(String, String)>,
    /// Pack drawings indexed by the case slot. These have no moving hand.
    pub(crate) fixed: std::collections::BTreeMap<String, sim_indicate::FixedFace>,
    /// The slot of the face they are lettered in.
    pub(crate) slot: FaceSlot,
}

/// The plate's width over its height, from its quad.
fn aspect(part: &UsdMeshPart) -> f32 {
    let corner = |i: usize| {
        part.vertices
            .get(i)
            .map_or(Vec3::ZERO, |v| Vec3::from(v.position))
    };
    let width = corner(1).distance(corner(0));
    let height = corner(3).distance(corner(0));
    if height > 0.0 { width / height } else { 1.0 }
}

/// Placards share cells with a narrow dark border on all four sides.
/// Full-size round dials keep their own cell and UV span.
#[derive(Default)]
pub(super) struct Sheet {
    height: u32,
    rgba: Vec<u8>,
    tiles: Vec<(usize, [u32; 4])>,
    x: u32,
    y: u32,
}

impl Sheet {
    fn fits(&self, w: u32, h: u32) -> bool {
        let y = if self.x + w > FACE_PX {
            self.height
        } else {
            self.y
        };
        y + h <= FACE_PX
    }

    fn push(&mut self, index: usize, image: FaceBake) {
        let FaceBake {
            width: w,
            height: h,
            rgba,
        } = image;
        if self.x + w > FACE_PX {
            self.x = 0;
            self.y = self.height;
        }
        self.height = self.height.max(self.y + h);
        self.rgba.resize((self.height * FACE_PX * 4) as usize, 0);
        for (row, line) in rgba.chunks_exact((4 * w) as usize).enumerate() {
            let offset = (((self.y + row as u32) * FACE_PX + self.x) * 4) as usize;
            if let Some(dst) = self.rgba.get_mut(offset..offset + line.len()) {
                dst.copy_from_slice(line);
            }
        }
        self.tiles.push((index, [self.x, self.y, w, h]));
        self.x += w;
    }
}

/// Give short legends the same letter resolution as longer strips.
/// Clamping both dimensions together preserves the glyph proportions on tall plates.
fn dimensions(part: &UsdMeshPart, text: &str) -> [u32; 2] {
    let ratio = aspect(part).max(0.05);
    let h = (text.lines().count().max(1) as f32 * 64.).min(FACE_PX as f32 / ratio.max(1.));
    [(ratio * h).round().max(8.) as u32, h.round().max(8.) as u32]
}

pub(super) fn bake(
    parts: &[UsdMeshPart],
    placards: &Placards,
    faces: &FaceTable<'_>,
) -> Vec<Sheet> {
    let mut baked: Vec<_> = parts
        .iter()
        .enumerate()
        .filter(|(_, part)| part.role == PartRole::DisplaySurface)
        .filter_map(|(index, part)| {
            if let Some(key) = part
                .prim_path
                .strip_suffix("/empty")
                .or_else(|| part.prim_path.strip_suffix("/rotor"))
                .and_then(|s| s.rsplit('/').next())
                && let Some(drawing) = placards.fixed.get(key)
            {
                return match drawing.bake(FACE_PX, faces, placards.slot) {
                    Ok(face) => Some((index, face)),
                    Err(err) => {
                        warn!(slot = key, error = %err, "fixed dial did not bake");
                        None
                    }
                };
            }
            let (_, text) = placards
                .plates
                .iter()
                .find(|(path, _)| *path == part.prim_path)?;
            let [width, height] = dimensions(part, text);
            match bake_placard(text, width, height, faces, placards.slot) {
                Ok(bake) => Some((index, bake)),
                Err(err) => {
                    warn!(placard = %part.prim_path, error = %err, "placard did not bake");
                    None
                }
            }
        })
        .collect();
    baked.sort_by_key(|(_, image)| std::cmp::Reverse((image.height, image.width)));
    let mut sheets: Vec<Sheet> = Vec::new();
    for (index, image) in baked {
        if let Some(sheet) = sheets
            .iter_mut()
            .find(|s| s.fits(image.width, image.height))
        {
            sheet.push(index, image);
        } else {
            let mut sheet = Sheet::default();
            sheet.push(index, image);
            sheets.push(sheet);
        }
    }
    sheets
}

/// Places each baked placard in `atlas` and prints its plate with it.
pub(super) fn apply(
    parts: &mut [UsdMeshPart],
    atlas: &mut AtlasBuilder,
    cell: &mut impl Iterator<Item = u32>,
    baked: Vec<Sheet>,
) {
    for (cell, sheet) in cell.zip(baked) {
        let [u, v, du, dv] = atlas.place(cell, [FACE_PX, sheet.height], &sheet.rgba);
        let scale = dv / sheet.height as f32;
        let sx = du / FACE_PX as f32;
        for (index, [x, y, w, h]) in sheet.tiles {
            if let Some(part) = parts.get_mut(index) {
                part.surface = PartSurface::Display {
                    uv_rect: [
                        u + sx * x as f32,
                        v + scale * y as f32,
                        sx * w as f32,
                        scale * h as f32,
                    ],
                    glow_rgb: [0.0; 3],
                };
            }
        }
    }
}
