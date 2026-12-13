//! Per-part uniforms shared by direct and reflected aircraft draws.

use super::{AssetKey, DRAW_BYTES};
use glam::Mat4;

/// One packed draw of one part in one slot.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PackedDraw {
    pub(crate) asset: AssetKey,
    pub(crate) part_index: usize,
    pub(crate) translucent: bool,
    pub(crate) double_sided: bool,
    /// Ownship's opaque parts fill the slot's shadow map.
    pub(crate) casts_shadow: bool,
    /// The small dial stack can be omitted from the water mirror.
    pub(crate) dial_detail: bool,
    pub(crate) cabin_occluder: bool,
    /// Exterior cockpit/canopy glazing on ownship that receives windshield rain & ice.
    pub(crate) exterior_windshield: bool,
    pub(crate) uniform: DrawBlock,
}

/// The shader's `Draw` block, packed little-endian without `unsafe`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DrawBlock {
    pub(crate) clip_from_part: Mat4,
    pub(crate) enu_from_part: Mat4,
    pub(crate) base_color: [f32; 4],
    pub(crate) emissive: [f32; 4],
    pub(crate) params: [f32; 4],
    pub(crate) sun: [f32; 4],
    /// [`crate::SurfaceDetail`] rows: panel pitch and weathering, then soot.
    pub(crate) detail: [[f32; 4]; 2],
    /// Where a display part's `uv` lands in the atlas, `[u0, v0, du, dv]`.
    pub(crate) display: [f32; 4],
    /// The ultraviolet flood lamp lighting the part's luminous paint: its
    /// position in the slot's ENU frame and level, `w < 0` for none.
    pub(crate) lamp: [f32; 4],
}

impl DrawBlock {
    pub(crate) fn to_le_bytes(&self) -> [u8; DRAW_BYTES] {
        let floats = self
            .clip_from_part
            .to_cols_array()
            .into_iter()
            .chain(self.enu_from_part.to_cols_array())
            .chain(self.base_color)
            .chain(self.emissive)
            .chain(self.params)
            .chain(self.sun)
            .chain(self.detail.into_iter().flatten())
            .chain(self.display)
            .chain(self.lamp);
        let mut out = [0_u8; DRAW_BYTES];
        for (chunk, value) in out.as_chunks_mut::<4>().0.iter_mut().zip(floats) {
            *chunk = value.to_le_bytes();
        }
        out
    }
}

/// Four printable ASCII codes fit exactly in a 24-bit float mantissa.
/// The shader looks them up in the same alphabet for both radios.
pub(super) fn radio_codes(line: [u8; 16]) -> [f32; 4] {
    let mut words = [0.; 4];
    for (word, bytes) in words.iter_mut().zip(line.as_chunks::<4>().0) {
        let code = bytes.iter().rev().fold(0_u32, |v, &c| {
            v * 64 + u32::from(c.saturating_sub(32).min(63))
        });
        *word = code as f32;
    }
    words
}
