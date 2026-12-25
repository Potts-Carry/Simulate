//! Live screens at the size in pixels that the model gives them.
//!
//! A model marks a screen with `sim:liveScreen`, the width and height of its picture. One
//! live face is a fixed square, so the screen is cut into as many faces as the picture needs,
//! named `<screen>_<column>_<row>` from the top left. A face shows up to [`TILE_PX`] pixels of
//! the picture inside a border of [`BORDER_PX`]. The border repeats the pixels next to it, so
//! neither filtering nor a coarser mip level draws a seam between two faces.

use std::collections::BTreeMap;

use glam::{DVec3, Vec3};

use super::atlas::AtlasBuilder;
use super::live::LIVE_FACE_PX;
use super::{DisplayAtlas, FACE_PX};
use crate::MapAdapterError;
use crate::usd_aircraft::{PartSurface, UsdMeshPart};

/// Pixels of a face around the part of the picture it shows.
const BORDER_PX: u32 = 16;
/// Side of the part of a picture that one face shows, pixels.
const TILE_PX: u32 = LIVE_FACE_PX - 2 * BORDER_PX;
/// Bytes in a row of a face.
const ROW_BYTES: usize = LIVE_FACE_PX as usize * 4;
/// Faces that one atlas holds within an 8K texture.
const MOST_FACES: usize = ((8192 / FACE_PX) * (8192 / FACE_PX)) as usize;

/// An airframe's live screens by name.
pub(crate) type LiveScreens = BTreeMap<String, LiveScreen>;

/// One live screen of an airframe.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LiveScreen {
    /// The width and height of its picture, pixels.
    pub(crate) size: [u32; 2],
    /// The top left, top right and bottom left corner of its picture, aircraft frame.
    pub(crate) corners: [DVec3; 3],
}

/// A face's column and row on its screen, and its pixels.
pub(crate) type Tile = ([u32; 2], Vec<u8>);

/// Name of the screen drawn on the part at `prim_path`.
fn screen_name(prim_path: &str) -> Option<&str> {
    prim_path.strip_suffix("/print")?.rsplit('/').next()
}

/// Name of the screen that the face drawn on the part at `prim_path` belongs to.
pub(crate) fn screen_of_face(prim_path: &str) -> Option<&str> {
    screen_name(prim_path)?.rsplitn(3, '_').nth(2)
}

/// The pixels, first and last, that face `tile` shows along a side of `length`.
fn span(tile: u32, length: u32) -> [u32; 2] {
    [tile * TILE_PX, ((tile + 1) * TILE_PX).min(length)]
}

/// The part of `screen` that shows one face. Its corners slide over the screen's plane, so
/// any triangulation and winding carry over.
fn tile_of(
    screen: &UsdMeshPart,
    corners: [Vec3; 3],
    size: [u32; 2],
    tile: [u32; 2],
) -> UsdMeshPart {
    let [origin, right, down] = corners;
    let [[left, end], [top, bottom]] = [span(tile[0], size[0]), span(tile[1], size[1])];
    let slide = |at: f32, from: u32, to: u32| from as f32 + at * (to - from) as f32;
    let mut part = screen.clone();
    for vertex in &mut part.vertices {
        let [u, v] = vertex.uv;
        let [x, y] = [slide(u, left, end), slide(v, top, bottom)];
        let place = origin
            + (right - origin) * (x / size[0] as f32)
            + (down - origin) * (y / size[1] as f32);
        vertex.position = place.into();
        let within = |at: f32, from: u32| (at - from as f32 + BORDER_PX as f32) / FACE_PX as f32;
        vertex.uv = [within(x, left), within(y, top)];
    }
    if let Some(stem) = screen.prim_path.strip_suffix("/print") {
        part.prim_path = format!("{stem}_{}_{}/print", tile[0], tile[1]);
    }
    part
}

/// Replaces each of `screens`, a part and its picture size, by faces of its own, and gives
/// them a dark atlas; `None` without any screen.
pub(crate) fn attach(
    parts: &mut Vec<UsdMeshPart>,
    screens: &[(usize, [u32; 2])],
) -> Result<Option<(DisplayAtlas, LiveScreens)>, MapAdapterError> {
    let refused = |path: &str, detail: &str| MapAdapterError::OpenUsd {
        detail: format!("live screen {path} {detail}"),
    };
    let mut faces = Vec::new();
    let mut named = LiveScreens::new();
    for (index, size) in screens {
        let Some(screen) = parts.get(*index) else {
            continue;
        };
        let path = &screen.prim_path;
        let corner = |uv: [f32; 2]| {
            let found = screen.vertices.iter().find(|vertex| vertex.uv == uv);
            found
                .map(|vertex| Vec3::from(vertex.position))
                .ok_or_else(|| refused(path, "is not a quad with uv from 0 to 1"))
        };
        let corners = [corner([0., 0.])?, corner([1., 0.])?, corner([0., 1.])?];
        let name = screen_name(path).ok_or_else(|| refused(path, "does not end in /print"))?;
        let [columns, rows] = size.map(|side| side.div_ceil(TILE_PX));
        let count = columns as usize * rows as usize;
        if count == 0 || faces.len() + count > MOST_FACES {
            return Err(refused(path, "is empty or too large"));
        }
        let place = |at: Vec3| screen.rest_to_aircraft.transform_point3(at.as_dvec3());
        let placed = LiveScreen {
            size: *size,
            corners: corners.map(place),
        };
        named.insert(name.to_owned(), placed);
        for row in 0..rows {
            faces.extend((0..columns).map(|column| tile_of(screen, corners, *size, [column, row])));
        }
    }
    let count = u32::try_from(faces.len()).unwrap_or(0);
    if count == 0 {
        return Ok(None);
    }
    let mut atlas = AtlasBuilder::new(count, FACE_PX);
    for (cell, face) in (0u32..).zip(&mut faces) {
        let uv_rect = atlas.place(cell, [FACE_PX; 2], &[]);
        face.surface = PartSurface::Screen { uv_rect };
    }
    let mut index = 0..;
    parts.retain(|_| {
        let at = index.next();
        !screens.iter().any(|(screen, _)| Some(*screen) == at)
    });
    parts.append(&mut faces);
    Ok(Some((atlas.finish(), named)))
}

/// Cuts an sRGB picture of `width` x `height` pixels into its faces, each with its column
/// and row.
pub(crate) fn faces_of(
    [width, height]: [u32; 2],
    rgba: &[u8],
) -> Result<Vec<Tile>, MapAdapterError> {
    let refused = || MapAdapterError::LiveScreenPicture {
        width,
        height,
        bytes: rgba.len(),
    };
    let pixels = u64::from(width) * u64::from(height);
    if pixels == 0 || rgba.len() as u64 != pixels * 4 {
        return Err(refused());
    }
    let rows: Vec<&[[u8; 4]]> = rgba
        .chunks_exact(width as usize * 4)
        .map(|row| row.as_chunks::<4>().0)
        .collect();
    let within = |tile: u32, at: u32, side: u32| {
        (tile * TILE_PX + at)
            .saturating_sub(BORDER_PX)
            .min(side - 1) as usize
    };
    let last = LIVE_FACE_PX - 1;
    let mut faces = Vec::new();
    for row in 0..height.div_ceil(TILE_PX) {
        for column in 0..width.div_ceil(TILE_PX) {
            let mut face = Vec::with_capacity((LIVE_FACE_PX * LIVE_FACE_PX * 4) as usize);
            for y in 0..LIVE_FACE_PX {
                let line = rows.get(within(row, y, height)).ok_or_else(refused)?;
                let [from, to] = [0, last].map(|x| within(column, x, width));
                let shown = line.get(from..=to).ok_or_else(refused)?;
                let (Some(first), Some(end)) = (shown.first(), shown.last()) else {
                    return Err(refused());
                };
                // Past the picture's left and right edge its outermost pixels go on.
                let before = if column == 0 { BORDER_PX as usize } else { 0 };
                let full = face.len() + ROW_BYTES;
                face.extend(first.repeat(before));
                face.extend_from_slice(shown.as_flattened());
                face.extend(end.repeat(full.saturating_sub(face.len()) / 4));
            }
            faces.push(([column, row], face));
        }
    }
    Ok(faces)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each pixel holds its own column and row, in steps of eight.
    fn picture([width, height]: [u32; 2]) -> Vec<u8> {
        (0..height)
            .flat_map(|y| (0..width).flat_map(move |x| [(x / 8) as u8, (y / 8) as u8, 0, 255]))
            .collect()
    }

    fn pixel(face: &[u8], x: u32, y: u32) -> [u8; 2] {
        let at = ((y * LIVE_FACE_PX + x) * 4) as usize;
        [face[at], face[at + 1]]
    }

    #[test]
    fn a_picture_continues_from_one_face_to_the_next() {
        let faces = faces_of([1920, 1200], &picture([1920, 1200])).unwrap();
        let tiles: Vec<_> = faces.iter().map(|(tile, _)| *tile).collect();
        assert_eq!(tiles, [[0, 0], [1, 0], [2, 0], [0, 1], [1, 1], [2, 1]]);
        let of = |x: u32, y: u32| [(x / 8) as u8, (y / 8) as u8];
        let last = LIVE_FACE_PX - 1;
        for ([column, row], face) in &faces {
            let [x, y] = [column * TILE_PX, row * TILE_PX];
            assert_eq!(pixel(face, BORDER_PX, BORDER_PX), of(x, y));
            // The border shows what lies across the seam, or repeats the picture's edge.
            let before = [x, y].map(|at| at.saturating_sub(BORDER_PX));
            assert_eq!(pixel(face, 0, 0), of(before[0], before[1]));
            let after = [
                (x + last - BORDER_PX).min(1919),
                (y + last - BORDER_PX).min(1199),
            ];
            assert_eq!(pixel(face, last, last), of(after[0], after[1]));
        }
    }

    #[test]
    fn a_picture_of_another_size_than_stated_is_refused() {
        assert!(faces_of([4, 4], &[0; 63]).is_err());
        assert!(faces_of([0, 4], &[]).is_err());
    }
}
