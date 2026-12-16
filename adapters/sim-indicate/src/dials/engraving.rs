//! Artwork fixed to a plate or a rotating disc. Coordinates are in dial
//! radii from the centre, positive right and down. The printer deliberately
//! has no input for a moving hand, drum position or colour of a live lamp.

use indicate_instrument_descriptor::PanelDrawError;
use indicate_instrument_glyphs::FaceTable;
use indicate_instrument_scene::{
    Anchor, FaceSlot, LayerId, PaintMode, Rgba8, SceneError, SceneWriter,
};
use serde::Deserialize;

use super::FaceBake;
use super::bake::bake;
use super::source::FacePaint;
use crate::PanelError;

/// Pack artwork for a fixed scale or diagram without a simulated pointer.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixedFace {
    paper: Option<[u8; 3]>,
    ink: Option<[u8; 3]>,
    #[serde(default)]
    arcs: Vec<GraduatedArc>,
    #[serde(default)]
    paths: Vec<Stroke>,
    labels: Vec<Label>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stroke {
    daylight: Option<[u8; 3]>,
    width: f32,
    points: Vec<[f32; 2]>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Label {
    at: [f32; 2],
    height: f32,
    text: String,
    #[serde(default)]
    rotation_deg: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GraduatedArc {
    centre: [f32; 2],
    radius: f32,
    degrees: [f32; 2],
    steps: u16,
    major_every: u16,
    lengths: [f32; 2],
    widths: [f32; 2],
}

impl GraduatedArc {
    // Clockwise from the top. An eccentric centre gives a segment
    // scale, as on the two small electrical and temperature cases.
    fn print(&self, w: &mut SceneWriter<'_>, r: f32, ink: Rgba8) -> Result<(), SceneError> {
        let [x, y] = self.centre;
        let [a, b] = self.degrees;
        for i in 0..=self.steps {
            let t = f32::from(i) / f32::from(self.steps.max(1));
            let (s, c) = (a + t * (b - a)).to_radians().sin_cos();
            let [minor, major] = self.lengths;
            let [thin, thick] = self.widths;
            let (length, width) = if i.is_multiple_of(self.major_every.max(1)) {
                (major, thick)
            } else {
                (minor, thin)
            };
            let length = length * r;
            let u = r * (1. + x + s * self.radius);
            let v = r * (1. + y - c * self.radius);
            w.stroke(ink, r * width)?;
            w.line(u, v, u - length * s, v + length * c)?;
        }
        Ok(())
    }
}

impl FixedFace {
    /// Print fixed marks using the panel's pinned face. The alpha plane
    /// stays black where there is no evidence for luminous paint.
    pub fn bake(
        &self,
        side: u32,
        faces: &FaceTable<'_>,
        slot: FaceSlot,
    ) -> Result<FaceBake, PanelError> {
        bake(side, side, faces, |mode, writer| {
            self.print(writer, side as f32, slot, mode)
                .map_err(PanelDrawError::from)
        })
    }

    fn print(
        &self,
        w: &mut SceneWriter<'_>,
        side: f32,
        slot: FaceSlot,
        mode: FacePaint,
    ) -> Result<(), SceneError> {
        let r = side * 0.5;
        let (paper, ink) = match mode {
            FacePaint::Printed => {
                let [r, g, b] = self.paper.unwrap_or([23, 23, 24]);
                let [ir, ig, ib] = self.ink.unwrap_or([232, 225, 199]);
                (Rgba8::rgb(r, g, b), Rgba8::rgb(ir, ig, ib))
            }
            FacePaint::GlowMask => (Rgba8::rgb(0, 0, 0), Rgba8::rgb(0, 0, 0)),
        };
        w.begin_layer(LayerId::Background)?;
        w.fill_color(paper)?;
        w.rect(PaintMode::Fill, 0., 0., side, side)?;
        for arc in &self.arcs {
            arc.print(w, r, ink)?;
        }
        let px = |v: f32| (1. + v) * r;
        for path in &self.paths {
            let colour = match (mode, path.daylight) {
                (FacePaint::Printed, Some([red, green, blue])) => Rgba8::rgb(red, green, blue),
                _ => ink,
            };
            w.stroke(colour, r * path.width)?;
            for edge in path.points.windows(2) {
                if let &[[x, y], [u, v]] = edge {
                    w.line(px(x), px(y), px(u), px(v))?;
                }
            }
        }
        w.font(slot)?;
        w.fill_color(ink)?;
        for label in &self.labels {
            let [x, y] = label.at;
            w.save()?;
            w.translate(px(x), px(y))?;
            w.rotate(label.rotation_deg.to_radians())?;
            w.text(0., 0., label.height * r, Anchor::CENTER, &label.text)?;
            w.restore()?;
        }
        w.end_layer(LayerId::Background)
    }
}
