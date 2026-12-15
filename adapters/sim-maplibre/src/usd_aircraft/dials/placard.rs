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

/// A row in a cell of plates. The lettering occupies only the middle
/// half of a strip so its two dark margins also serve as mip gutters.
pub(super) struct Sheet {
    height: u32,
    rgba: Vec<u8>,
    rows: Vec<(usize, u32, u32)>,
}

/// Stack narrow placards in a cell instead of allocating an entire
/// instrument-sized cell and mip chain for each short line of lettering.
pub(super) fn bake(
    parts: &[UsdMeshPart],
    placards: &Placards,
    faces: &FaceTable<'_>,
) -> Vec<Sheet> {
    let baked = parts
        .iter()
        .enumerate()
        .filter(|(_, part)| part.role == PartRole::DisplaySurface)
        .filter_map(|(index, part)| {
            if let Some(key) = part
                .prim_path
                .strip_suffix("/empty")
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
            let height = ((FACE_PX as f32 / aspect(part).max(1.0)).round() as u32).max(8);
            match bake_placard(text, FACE_PX, height, faces, placards.slot) {
                Ok(bake) => Some((index, bake)),
                Err(err) => {
                    warn!(placard = %part.prim_path, error = %err, "placard did not bake");
                    None
                }
            }
        });
    let mut sheets: Vec<Sheet> = Vec::new();
    for (index, FaceBake { height, rgba, .. }) in baked {
        if sheets.last().is_none_or(|s| s.height + height > FACE_PX) {
            sheets.push(Sheet {
                height: 0,
                rgba: Vec::new(),
                rows: Vec::new(),
            });
        }
        if let Some(sheet) = sheets.last_mut() {
            sheet.rows.push((index, sheet.height, height));
            sheet.rgba.extend(rgba);
            sheet.height += height;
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
        for (index, y, height) in sheet.rows {
            if let Some(part) = parts.get_mut(index) {
                part.surface = PartSurface::Display {
                    uv_rect: [u, v + scale * y as f32, du, scale * height as f32],
                    glow_rgb: [0.0; 3],
                };
            }
        }
    }
}
