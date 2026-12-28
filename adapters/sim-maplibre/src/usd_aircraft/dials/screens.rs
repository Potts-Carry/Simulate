//! Live screens at the size in pixels that the model gives them.
//!
//! A model marks a flat quad, uv (0, 0) at its top left, as a screen with `sim:liveScreen`,
//! the width and height of its picture. Its path says what the screen is called:
//!
//! - `.../<name>/print` is the screen `<name>`, as it stands there;
//! - `.../<Unit>/Screen`, the lit area of a modelled unit, is called after the unit, in snake
//!   case: `.../MainDisplay/Screen` is `main_display`, as the controls of that unit are.
//!
//! One live face is a fixed square, so the screen is cut into as many faces as the picture
//! needs. `_<column>_<row>`, counted from the top left, is added to the part of the path that
//! has the name, which makes it the end of the name too. A face shows up to [`TILE_PX`] pixels
//! of the picture inside a border of [`BORDER_PX`]. The border repeats the pixels next to it,
//! so neither filtering nor a coarser mip level draws a seam between two faces.

use std::borrow::Cow;
use std::collections::BTreeMap;

use glam::Vec3;

use super::atlas::AtlasBuilder;
use super::live::LIVE_FACE_PX;
use super::{DisplayAtlas, FACE_PX};
use crate::MapAdapterError;
use crate::usd_aircraft::{PartSurface, UsdMeshPart};

/// Pixels of a face around the part of the picture it shows.
pub(crate) const BORDER_PX: u32 = 16;
/// Side of the part of a picture that one face shows, pixels.
pub(crate) const TILE_PX: u32 = LIVE_FACE_PX - 2 * BORDER_PX;
/// Bytes in a row of a face.
const ROW_BYTES: usize = LIVE_FACE_PX as usize * 4;
/// Faces that one atlas holds within an 8K texture.
const MOST_FACES: usize = ((8192 / FACE_PX) * (8192 / FACE_PX)) as usize;

/// An airframe's live screens: the picture size of each, by name.
pub(crate) type LiveScreens = BTreeMap<String, [u32; 2]>;

/// A face's column and row on its screen, and its pixels.
pub(crate) type Tile = ([u32; 2], Vec<u8>);

/// Name of the screen, or of a screen's face, drawn on the part at `prim_path`.
pub(super) fn screen_name(prim_path: &str) -> Option<Cow<'_, str>> {
    let (stem, leaf) = prim_path.rsplit_once('/')?;
    let named = stem.rsplit('/').next().filter(|name| !name.is_empty())?;
    match leaf {
        "print" => Some(Cow::Borrowed(named)),
        "Screen" => Some(Cow::Owned(snake_case(named))),
        _ => None,
    }
}

/// `MainDisplay` as `main_display`. Capitals in a row are one word.
fn snake_case(name: &str) -> String {
    let mut snake = String::with_capacity(name.len() + 4);
    let mut letters = name.chars().peekable();
    let mut before = '_';
    while let Some(letter) = letters.next() {
        let ends_capitals = letters.peek().is_some_and(char::is_ascii_lowercase);
        let begins_word = before.is_ascii_lowercase()
            || before.is_ascii_digit()
            || (before.is_ascii_uppercase() && ends_capitals);
        if letter.is_ascii_uppercase() && begins_word {
            snake.push('_');
        }
        snake.push(letter.to_ascii_lowercase());
        before = letter;
    }
    snake
}

/// Column and row of the face of the live screen `name` that is drawn on the part at
/// `prim_path`; `None` for a part that shows something else.
pub(crate) fn tile_on(name: &str, prim_path: &str) -> Option<[u32; 2]> {
    let face = screen_name(prim_path)?;
    let tile = face.strip_prefix(name)?.strip_prefix('_')?;
    let (column, row) = tile.split_once('_')?;
    Some([column.parse().ok()?, row.parse().ok()?])
}

/// Column and row of every face of a picture of `size` pixels, row by row.
pub(crate) fn tiles_of(size: [u32; 2]) -> impl Iterator<Item = [u32; 2]> {
    let [columns, rows] = size.map(|side| side.div_ceil(TILE_PX));
    (0..rows).flat_map(move |row| (0..columns).map(move |column| [column, row]))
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
    if let Some((stem, leaf)) = screen.prim_path.rsplit_once('/') {
        part.prim_path = format!("{stem}_{}_{}/{leaf}", tile[0], tile[1]);
    }
    part
}

/// The faces that an airframe's live screens are cut into, until an atlas has a place for
/// each of them.
#[derive(Default)]
pub(in crate::usd_aircraft) struct Cut {
    faces: Vec<UsdMeshPart>,
    named: LiveScreens,
}

impl Cut {
    /// Cuts up each of `screens`, a part and its picture size.
    pub(in crate::usd_aircraft) fn new(
        screens: &[(UsdMeshPart, [u32; 2])],
    ) -> Result<Self, MapAdapterError> {
        let mut cut = Self::default();
        for (screen, size) in screens {
            cut.add(screen, *size)
                .map_err(|detail| refused(&screen.prim_path, detail))?;
        }
        Ok(cut)
    }

    fn add(&mut self, screen: &UsdMeshPart, size: [u32; 2]) -> Result<(), &'static str> {
        let corner = |uv: [f32; 2]| {
            let found = screen.vertices.iter().find(|vertex| vertex.uv == uv);
            found
                .map(|vertex| Vec3::from(vertex.position))
                .ok_or("is not a quad with uv from 0 to 1")
        };
        let corners = [corner([0., 0.])?, corner([1., 0.])?, corner([0., 1.])?];
        let name = screen_name(&screen.prim_path).ok_or("is not called print or Screen")?;
        let [columns, rows] = size.map(|side| side.div_ceil(TILE_PX));
        let count = columns as usize * rows as usize;
        if count == 0 || self.faces.len() + count > MOST_FACES {
            return Err("is empty or too large");
        }
        // The host knows a screen by its name alone.
        if *self.named.entry(name.into_owned()).or_insert(size) != size {
            return Err("has the name of a screen of another size");
        }
        self.faces
            .extend(tiles_of(size).map(|tile| tile_of(screen, corners, size, tile)));
        Ok(())
    }

    /// The cells the faces need in an atlas that has `taken` others; none when the faces do
    /// not fit beside them, which leaves them without a place.
    pub(super) fn cells_beside(&self, taken: usize) -> usize {
        let fits = self.faces.len() + taken <= MOST_FACES;
        if fits { self.faces.len() } else { 0 }
    }

    /// Gives each face the next of `cells` of `atlas`, unlit.
    pub(super) fn place(&mut self, atlas: &mut AtlasBuilder, cells: impl Iterator<Item = u32>) {
        for (cell, face) in cells.zip(&mut self.faces) {
            let uv_rect = atlas.place(cell, [FACE_PX; 2], &[]);
            face.surface = PartSurface::Screen { uv_rect };
        }
    }

    /// Adds the faces to `parts`. They have their places in `printed`, the atlas of the
    /// instruments, or get an atlas of their own in an airframe that prints none. Returns
    /// the atlas and the screens.
    pub(in crate::usd_aircraft) fn finish(
        mut self,
        printed: Option<DisplayAtlas>,
        parts: &mut Vec<UsdMeshPart>,
    ) -> Result<(Option<DisplayAtlas>, LiveScreens), MapAdapterError> {
        let count = u32::try_from(self.faces.len()).unwrap_or(0);
        let atlas = if count > 0 && printed.is_none() {
            let mut own = AtlasBuilder::new(count, FACE_PX);
            self.place(&mut own, 0..);
            Some(own.finish())
        } else {
            printed
        };
        let homeless = |face: &&UsdMeshPart| !matches!(face.surface, PartSurface::Screen { .. });
        if let Some(face) = self.faces.iter().find(homeless) {
            return Err(refused(
                &face.prim_path,
                "does not fit in one texture with the instruments",
            ));
        }
        parts.append(&mut self.faces);
        Ok((atlas, self.named))
    }
}

fn refused(path: &str, detail: &str) -> MapAdapterError {
    MapAdapterError::OpenUsd {
        detail: format!("live screen {path} {detail}"),
    }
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

    #[test]
    fn a_screen_is_called_as_the_model_or_the_unit_is() {
        for (path, name) in [
            ("/Jet/Displays/pfd_left/print", Some("pfd_left")),
            ("/Jet/Displays/pfd_left_1_0/print", Some("pfd_left_1_0")),
            ("/C172/Avionics/MainDisplay/Screen", Some("main_display")),
            (
                "/C172/Avionics/MainDisplay_1_0/Screen",
                Some("main_display_1_0"),
            ),
            ("/C172/Avionics/Transponder/Screen", Some("transponder")),
            ("/Jet/Avionics/PFDLeft/Screen", Some("pfd_left")),
            ("/Jet/Avionics/Com2Radio/Screen", Some("com2_radio")),
            ("/C172/Avionics/MainDisplay/Bezel", None),
            ("/Screen", None),
        ] {
            assert_eq!(screen_name(path).as_deref(), name, "{path}");
        }
        assert_eq!(
            tile_on("main_display", "/A/MainDisplay_1_0/Screen"),
            Some([1, 0])
        );
        assert_eq!(tile_on("pfd", "/A/pfd_left_1_0/print"), None);
        assert_eq!(tile_on("pfd_left", "/A/pfd_left/print"), None);
    }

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
