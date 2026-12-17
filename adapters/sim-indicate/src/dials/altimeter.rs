//! Annular pressure subscale of a sensitive altimeter. The curved
//! aperture, five subdivisions per tenth and split legends follow the
//! C-12 face. Pitch is estimated from successive labels on that ring.

use indicate_instrument_analog::{ArcLegend, DialUnit, Mark, Paint, Shape};
use indicate_instrument_descriptor::PanelDrawError;
use indicate_instrument_glyphs::FaceTable;
use indicate_instrument_scene::{
    Anchor, ArcSense, LayerId, PaintMode, Rgba8, SceneError, SceneWriter,
};
use serde::Deserialize;

use super::bake::{bake, lighting};
use super::source::FacePaint;
use super::{DialSource, FaceBake};
use crate::PanelError;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub(super) enum PressureScale {
    C12,
}

const DATUM: f32 = 29.92;
const PITCH: f32 = 10_f32.to_radians();
const LIMITS: [f32; 2] = [28.1, 31.0];

impl PressureScale {
    pub(super) fn install(self, dial: &mut DialSource) -> Option<()> {
        let (window, lane) = dial.window?;
        if lane.unit != DialUnit::InchesOfMercury
            || window.range != LIMITS
            || dial.builtin.is_some()
        {
            return None;
        }
        dial.pressure_scale = Some(self);
        Some(())
    }

    pub(super) fn turn(self, value: f32) -> f32 {
        // Higher readings lie below the index, so a rising setting
        // turns the printed card counter-clockwise under the slot.
        -(value.clamp(LIMITS[0], LIMITS[1]) - DATUM) * 10. * PITCH
    }
}

impl DialSource {
    /// Inner and outer radii in face units and half-angle in radians
    /// of a barometric window centred on three o'clock.
    #[must_use]
    pub fn pressure_sector(&self) -> Option<[f32; 3]> {
        self.pressure_scale
            .map(|PressureScale::C12| [0.594, 0.837, 12.6_f32.to_radians()])
    }

    pub(super) fn altimeter_indices(&self, mode: FacePaint) -> Vec<Mark<'static>> {
        let (Some(PressureScale::C12), Some(ring)) = (self.pressure_scale, self.rings.first())
        else {
            return vec![];
        };
        let paint = mode.paint(ring.paint);
        [
            Shape::Rect([0.838, -0.013, 0.117, 0.026]),
            Shape::Rect([-0.016, -0.943, 0.032, 0.107]),
            Shape::Polygon(&[[-0.046, -0.962], [0.046, -0.962], [0., -0.861]]),
        ]
        .map(|shape| Mark { shape, paint })
        .into()
    }

    pub(super) fn altimeter_units(&self, mode: FacePaint) -> Vec<ArcLegend<'static>> {
        let (Some(PressureScale::C12), Some(ring)) = (self.pressure_scale, self.rings.first())
        else {
            return vec![];
        };
        [
            ("100", 0.757, -16., 0.043),
            ("FEET", 0.757, 16., 0.043),
            ("1000 FEET", 0.461, 0., 0.046),
            ("10000 FEET", 0.346, 0., 0.046),
        ]
        .map(|(text, radius, angle_deg, size)| ArcLegend {
            text,
            radius,
            angle_deg,
            size,
            sense: ArcSense::Clockwise,
            paint: mode.paint(ring.paint),
        })
        .to_vec()
    }

    /// Pressure scale across the full face diameter, in the same day
    /// and luminous channels as the dial. Its first card is concentric
    /// with the altitude hands. The setting comes from the window lane.
    pub fn bake_pressure_card(
        &self,
        side: u32,
        faces: &FaceTable<'_>,
    ) -> Result<Option<FaceBake>, PanelError> {
        let (Some(PressureScale::C12), Some(ring)) = (self.pressure_scale, self.rings.first())
        else {
            return Ok(None);
        };
        let r = side as f32 * 0.5;
        bake(side, side, faces, |mode, w| {
            let paper = mode
                .paint(Paint::plain(Rgba8::rgb(19, 19, 20)))
                .under(lighting(mode));
            let ink = mode.paint(ring.paint).under(lighting(mode));
            let draw = |w: &mut SceneWriter<'_>| -> Result<(), SceneError> {
                w.begin_layer(LayerId::Background)?;
                w.fill_color(paper)?;
                w.rect(PaintMode::Fill, 0., 0., 2. * r, 2. * r)?;
                w.end_layer(LayerId::Background)?;
                w.begin_layer(LayerId::Tapes)?;
                w.font(self.numerals_slot())?;
                w.fill_color(ink)?;
                w.stroke(ink, 0.009 * r)?;
                w.save()?;
                w.translate(r, r)?;
                graduation(w, r)?;
                w.restore()?;
                w.end_layer(LayerId::Tapes)
            };
            draw(w).map_err(PanelDrawError::from)
        })
        .map(Some)
    }
}

fn graduation(w: &mut SceneWriter<'_>, r: f32) -> Result<(), SceneError> {
    // Number in hundredths, so the tick at each tenth coincides
    // exactly with its legend and both endpoints are included.
    for step in (2810_u16..=3100).step_by(2) {
        let v = f32::from(step) * 0.01;
        w.save()?;
        w.rotate(-PressureScale::C12.turn(v))?;
        let start = if step % 10 == 0 {
            w.text(0.681 * r, 0., 0.077 * r, Anchor::CENTER, &format!("{v:.1}"))?;
            0.783
        } else {
            0.794
        };
        w.line(start * r, 0., 0.826 * r, 0.)?;
        w.restore()?;
    }
    Ok(())
}
