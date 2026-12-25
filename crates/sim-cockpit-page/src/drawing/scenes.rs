//! The picture written as scenes of the simulator's drawing of flat things.

use indicate_instrument_scene::{
    Anchor, HAlign, LayerId, PaintMode, SceneError, SceneWriter, VAlign,
};

use super::{Align, Drawing, Rect, Rgba8, Shape, Stroke, Text};

/// The most bytes of one scene; a scene of 64 KiB is still taken.
const SCENE_BYTES: usize = 60_000;
/// The most shapes in one scene. Each takes three commands at most, and a layer of a
/// scene holds 4096.
const SCENE_SHAPES: usize = 1_300;
/// More bytes than any shape takes beside its points and letters.
const SHAPE_BYTES: usize = 96;
/// The most letters of one text, in bytes.
const TEXT_BYTES: usize = 250;

/// The bytes `shape` takes at most.
fn bytes_of(shape: &Shape) -> usize {
    let own = match shape {
        Shape::Area {
            corners: points, ..
        }
        | Shape::Path { points, .. } => points.len() * 8,
        Shape::Text(text) => text.text.len(),
        Shape::Box { .. } | Shape::Disc { .. } | Shape::Bow { .. } => 0,
    };
    SHAPE_BYTES + own
}

/// Sets how the next shape is painted; `None` when nothing of it is seen.
fn paint(
    out: &mut SceneWriter<'_>,
    fill: Option<Rgba8>,
    edge: Option<Stroke>,
) -> Result<Option<PaintMode>, SceneError> {
    if let Some(fill) = fill {
        out.fill_color(fill)?;
    }
    if let Some(edge) = edge {
        out.stroke(edge.colour, edge.width)?;
    }
    Ok(match (fill, edge) {
        (Some(_), Some(_)) => Some(PaintMode::FillStroke),
        (Some(_), None) => Some(PaintMode::Fill),
        (None, Some(_)) => Some(PaintMode::Stroke),
        (None, None) => None,
    })
}

fn write_text(out: &mut SceneWriter<'_>, text: &Text) -> Result<(), SceneError> {
    let mut end = text.text.len().min(TEXT_BYTES);
    while !text.text.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    let written = text.text.get(..end).unwrap_or_default();
    if written.is_empty() {
        return Ok(());
    }
    let anchor = Anchor {
        h: match text.align {
            Align::Left => HAlign::Left,
            Align::Centre => HAlign::Center,
            Align::Right => HAlign::Right,
        },
        v: VAlign::Middle,
    };
    let [x, y] = text.at;
    out.fill_color(text.colour)?;
    out.text(x, y, text.size, anchor, written)
}

fn write(out: &mut SceneWriter<'_>, shape: &Shape) -> Result<(), SceneError> {
    match shape {
        Shape::Box { rect, fill, edge } => match paint(out, *fill, *edge)? {
            Some(mode) => out.rect(mode, rect.x, rect.y, rect.w, rect.h),
            None => Ok(()),
        },
        Shape::Disc {
            centre: [x, y],
            radius,
            fill,
            edge,
        } => match paint(out, *fill, *edge)? {
            Some(mode) => out.circle(mode, *x, *y, *radius),
            None => Ok(()),
        },
        Shape::Area { corners, fill } => {
            out.fill_color(*fill)?;
            out.polygon(PaintMode::Fill, corners)
        }
        Shape::Path { points, stroke } => {
            out.stroke(stroke.colour, stroke.width)?;
            out.polyline(points)
        }
        Shape::Bow {
            centre: [x, y],
            radius,
            start,
            sweep,
            stroke,
        } => {
            out.stroke(stroke.colour, stroke.width)?;
            out.arc(*x, *y, *radius, *start, *sweep)
        }
        Shape::Text(text) => write_text(out, text),
    }
}

/// The scene of the first of `shapes`, as many as one scene holds, and how many they are.
fn scene_of(clip: Rect, shapes: &[Shape]) -> Result<(Vec<u8>, usize), SceneError> {
    let mut bytes = vec![0_u8; SCENE_BYTES];
    let mut out = SceneWriter::new(&mut bytes)?;
    out.begin_layer(LayerId::Background)?;
    out.clip_rect(clip.x, clip.y, clip.w, clip.h)?;
    let mut held = 0_usize;
    for shape in shapes.iter().take(SCENE_SHAPES) {
        // The first is written whatever it takes: one that no scene can hold is an error,
        // and not a picture without end.
        let room = SCENE_BYTES.saturating_sub(out.len() + SHAPE_BYTES);
        if held > 0 && bytes_of(shape) > room {
            break;
        }
        write(&mut out, shape)?;
        held = held.wrapping_add(1);
    }
    out.end_layer(LayerId::Background)?;
    let written = out.finish();
    bytes.truncate(written);
    Ok((bytes, held))
}

impl Drawing {
    /// The picture as encoded scenes, each the size of the whole surface and drawn over
    /// the ones before it. One scene holds a few thousand commands, so a picture of many
    /// shapes is several.
    ///
    /// # Errors
    ///
    /// [`SceneError`] for a shape no scene can hold, such as a line of ten thousand
    /// points.
    pub fn scenes(&self) -> Result<Vec<Vec<u8>>, SceneError> {
        let mut scenes = Vec::new();
        for sheet in &self.sheets {
            let mut rest = sheet.shapes.as_slice();
            while !rest.is_empty() {
                let (scene, held) = scene_of(sheet.clip, rest)?;
                scenes.push(scene);
                rest = rest.get(held..).unwrap_or_default();
            }
        }
        Ok(scenes)
    }
}

#[cfg(test)]
mod tests;
