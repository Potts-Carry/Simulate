//! A dial face rasterised once by Indicate's reference rasteriser, for a 3D
//! backend to map onto the gauge's face.

use indicate_instrument_analog::{Lighting, draw_face_scene};
use indicate_instrument_descriptor::DesignFrame;
use indicate_instrument_raster::{FrameId, FramebufferDims, render};
use indicate_instrument_scene::{MAX_SCENE_BYTES, SceneWriter};

use super::DialSource;
use super::source::FacePaint;
use crate::PanelError;

/// A square face image spanning the case diameter: printed colour in
/// `rgb` (sRGB), and in `a` how strongly the luminous paint there glows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceBake {
    /// Side, pixels.
    pub side: u32,
    /// Tightly packed RGBA8 rows, top row first.
    pub rgba: Vec<u8>,
}

/// Darkest channel the glow pass draws for paint that does not glow:
/// Indicate dims unlit paint, such as a red limit line, rather than
/// blacking it out. Anything at or below it is not luminous.
const UNLIT_CEILING: u8 = 48;

fn raster(source: &DialSource, mode: FacePaint, side: u32) -> Result<Vec<u8>, PanelError> {
    let lighting = match mode {
        FacePaint::Printed => Lighting::Day,
        FacePaint::GlowMask => Lighting::Night,
    };
    let mut scene = vec![0_u8; MAX_SCENE_BYTES];
    let mut writer = SceneWriter::new(&mut scene).map_err(|cause| PanelError::Scene {
        panel: "analog dial",
        capacity: MAX_SCENE_BYTES,
        cause,
    })?;
    let frame = DesignFrame {
        width: side as f32,
        height: side as f32,
    };
    source
        .with_spec(mode, |spec| {
            draw_face_scene(spec, lighting, frame, &mut writer)
        })
        .map_err(|source| PanelError::DialDraw { source })?;
    let used = writer.finish();
    let mut pixels = vec![0_u8; (side as usize).pow(2).saturating_mul(4)];
    render(
        scene.get(..used).unwrap_or(&[]),
        &mut pixels,
        FramebufferDims::tight(side, side),
        FrameId {
            frame_generation: 1,
            render_generation: 1,
        },
    )
    .map_err(|source| PanelError::Raster {
        panel: "analog dial",
        source,
    })?;
    Ok(pixels)
}

/// The face of `source` at `side` pixels: printed under daylight, with the
/// luminous paint's glow strength in alpha. Drawn twice and never again:
/// the glow is lit by the cockpit's lamps, not redrawn per lighting.
pub fn bake_face(source: &DialSource, side: u32) -> Result<FaceBake, PanelError> {
    let mut rgba = raster(source, FacePaint::Printed, side)?;
    let glow = raster(source, FacePaint::GlowMask, side)?;
    let span = f32::from(u8::MAX - UNLIT_CEILING);
    for (printed, lit) in rgba
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(glow.as_chunks::<4>().0)
    {
        let [r, g, b, _] = *lit;
        let strength = f32::from(r.max(g).max(b).saturating_sub(UNLIT_CEILING)) / span;
        printed[3] = (strength * 255.0).round() as u8;
    }
    Ok(FaceBake { side, rgba })
}
