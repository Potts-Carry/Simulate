//! Anti-aliased RGBA canvas and smooth rounded-stroke technical font for showcase PNGs.
//!
//! Renders publication-grade titles, legends, gridlines, curves, bars, and corner labels
//! directly in pure Rust with zero external font or runtime dependencies.

/// Tight RGBA8 sRGB image canvas used for 2×2 composites and metric charts.
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// RGBA colour in `[0..=255]` sRGB bytes.
#[derive(Clone, Copy, Debug)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    /// Creates an opaque sRGB colour.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Creates a translucent sRGB colour.
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

impl Canvas {
    /// Allocates a canvas filled with `bg`.
    pub fn filled(width: u32, height: u32, bg: Color) -> Self {
        let count = (width as usize).saturating_mul(height as usize);
        let mut pixels = Vec::with_capacity(count.saturating_mul(4));
        for _ in 0..count {
            pixels.extend_from_slice(&[bg.r, bg.g, bg.b, bg.a]);
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    /// Blends `color` scaled by coverage `cov` (`0.0..=1.0`) onto `(x, y)`.
    pub fn blend_px(&mut self, x: i32, y: i32, color: Color, cov: f32) {
        if x < 0 || y < 0 {
            return;
        }
        let ux = x as u32;
        let uy = y as u32;
        if ux >= self.width || uy >= self.height {
            return;
        }
        let alpha = (f32::from(color.a) / 255.0 * cov).clamp(0.0, 1.0);
        if alpha <= 0.002 {
            return;
        }
        let idx =
            ((uy as usize).saturating_mul(self.width as usize) + ux as usize).saturating_mul(4);
        let Some(dst) = self.pixels.get_mut(idx..idx.saturating_add(4)) else {
            return;
        };
        let inv = 1.0 - alpha;
        if let [dr, dg, db, da] = dst {
            *dr = (f32::from(*dr) * inv + f32::from(color.r) * alpha)
                .round()
                .clamp(0.0, 255.0) as u8;
            *dg = (f32::from(*dg) * inv + f32::from(color.g) * alpha)
                .round()
                .clamp(0.0, 255.0) as u8;
            *db = (f32::from(*db) * inv + f32::from(color.b) * alpha)
                .round()
                .clamp(0.0, 255.0) as u8;
            *da = 255;
        }
    }

    /// Draws an anti-aliased filled rounded rectangle.
    pub fn fill_round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
        let min_x = (x - 1.0).floor().max(0.0) as i32;
        let max_x = (x + w + 1.0).ceil().min(self.width as f32) as i32;
        let min_y = (y - 1.0).floor().max(0.0) as i32;
        let max_y = (y + h + 1.0).ceil().min(self.height as f32) as i32;
        let rad = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let hx = w * 0.5 - rad;
        let hy = h * 0.5 - rad;
        for py in min_y..max_y {
            for px in min_x..max_x {
                let qx = (px as f32 + 0.5 - cx).abs() - hx;
                let qy = (py as f32 + 0.5 - cy).abs() - hy;
                let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
                let inside = qx.max(qy).min(0.0);
                let sdf = outside + inside - rad;
                let cov = (0.5 - sdf).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(px, py, color, cov);
                }
            }
        }
    }

    /// Draws an anti-aliased rounded-rect border.
    #[allow(clippy::too_many_arguments)]
    pub fn stroke_round_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        thickness: f32,
        color: Color,
    ) {
        let pad = thickness + 2.0;
        let min_x = (x - pad).floor().max(0.0) as i32;
        let max_x = (x + w + pad).ceil().min(self.width as f32) as i32;
        let min_y = (y - pad).floor().max(0.0) as i32;
        let max_y = (y + h + pad).ceil().min(self.height as f32) as i32;
        let rad = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let hx = w * 0.5 - rad;
        let hy = h * 0.5 - rad;
        let half_t = thickness * 0.5;
        for py in min_y..max_y {
            for px in min_x..max_x {
                let qx = (px as f32 + 0.5 - cx).abs() - hx;
                let qy = (py as f32 + 0.5 - cy).abs() - hy;
                let sdf =
                    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad;
                let cov = (half_t + 0.6 - sdf.abs()).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(px, py, color, cov);
                }
            }
        }
    }

    /// Draws a smooth anti-aliased rounded-cap line segment.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: Color) {
        let half = width * 0.5;
        let pad = half + 1.5;
        let min_x = x0.min(x1).sub(pad).floor().max(0.0) as i32;
        let max_x = x0.max(x1).add(pad).ceil().min(self.width as f32) as i32;
        let min_y = y0.min(y1).sub(pad).floor().max(0.0) as i32;
        let max_y = y0.max(y1).add(pad).ceil().min(self.height as f32) as i32;
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len_sq = dx * dx + dy * dy;
        for py in min_y..max_y {
            for px in min_x..max_x {
                let fx = px as f32 + 0.5;
                let fy = py as f32 + 0.5;
                let t = if len_sq > 1e-6 {
                    (((fx - x0) * dx + (fy - y0) * dy) / len_sq).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let dist = ((fx - (x0 + t * dx)).powi(2) + (fy - (y0 + t * dy)).powi(2)).sqrt();
                let cov = (half + 0.55 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(px, py, color, cov);
                }
            }
        }
    }

    /// Draws an anti-aliased filled circle.
    pub fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, color: Color) {
        let pad = radius + 1.5;
        let min_x = (cx - pad).floor().max(0.0) as i32;
        let max_x = (cx + pad).ceil().min(self.width as f32) as i32;
        let min_y = (cy - pad).floor().max(0.0) as i32;
        let max_y = (cy + pad).ceil().min(self.height as f32) as i32;
        for py in min_y..max_y {
            for px in min_x..max_x {
                let dist = ((px as f32 + 0.5 - cx).powi(2) + (py as f32 + 0.5 - cy).powi(2)).sqrt();
                let cov = (radius + 0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(px, py, color, cov);
                }
            }
        }
    }

    /// Blits a bilinearly downsampled copy of `src` into `(dx, dy, dw, dh)`.
    #[allow(clippy::too_many_arguments)]
    pub fn blit_scaled(
        &mut self,
        src: &[u8],
        src_w: u32,
        src_h: u32,
        dx: u32,
        dy: u32,
        dw: u32,
        dh: u32,
    ) {
        if dw == 0 || dh == 0 || src_w == 0 || src_h == 0 {
            return;
        }
        for oy in 0..dh {
            let ty = dy.saturating_add(oy);
            if ty >= self.height {
                break;
            }
            let sy_f = (oy as f32 + 0.5) * src_h as f32 / dh as f32 - 0.5;
            let sy = sy_f.clamp(0.0, (src_h.saturating_sub(1)) as f32) as u32;
            for ox in 0..dw {
                let tx = dx.saturating_add(ox);
                if tx >= self.width {
                    break;
                }
                let sx_f = (ox as f32 + 0.5) * src_w as f32 / dw as f32 - 0.5;
                let sx = sx_f.clamp(0.0, (src_w.saturating_sub(1)) as f32) as u32;
                let si =
                    ((sy as usize).saturating_mul(src_w as usize) + sx as usize).saturating_mul(4);
                let di = ((ty as usize).saturating_mul(self.width as usize) + tx as usize)
                    .saturating_mul(4);
                if let (Some(sp), Some(dp)) = (
                    src.get(si..si.saturating_add(4)),
                    self.pixels.get_mut(di..di.saturating_add(4)),
                ) {
                    dp.copy_from_slice(sp);
                }
            }
        }
    }

    /// Draws smooth technical uppercase/numeric text anchored at top-left `(x, y)`.
    pub fn draw_text(&mut self, text: &str, x: f32, y: f32, cap_h: f32, stroke: f32, color: Color) {
        let char_w = cap_h * 0.62;
        let advance = cap_h * 0.80;
        let mut cursor_x = x;
        for ch in text.chars() {
            if ch == ' ' {
                cursor_x += advance * 0.72;
                continue;
            }
            for &[x0, y0, x1, y1] in super::stroke_font::glyph_segments(ch) {
                self.draw_line(
                    cursor_x + x0 * char_w,
                    y + (1.0 - y0) * cap_h,
                    cursor_x + x1 * char_w,
                    y + (1.0 - y1) * cap_h,
                    stroke,
                    color,
                );
            }
            cursor_x += advance;
        }
    }

    /// Estimated pixel width for `draw_text(text, ..., cap_h, ...)`.
    pub fn measure_text(text: &str, cap_h: f32) -> f32 {
        let advance = cap_h * 0.80;
        let mut w = 0.0_f32;
        for ch in text.chars() {
            w += if ch == ' ' { advance * 0.72 } else { advance };
        }
        (w - cap_h * 0.18).max(0.0)
    }

    /// Draws horizontally right-aligned text ending at `right_x`.
    pub fn draw_text_right(
        &mut self,
        text: &str,
        right_x: f32,
        y: f32,
        cap_h: f32,
        stroke: f32,
        color: Color,
    ) {
        let w = Self::measure_text(text, cap_h);
        self.draw_text(text, right_x - w, y, cap_h, stroke, color);
    }

    /// Draws horizontally centred text around `center_x`.
    pub fn draw_text_center(
        &mut self,
        text: &str,
        center_x: f32,
        y: f32,
        cap_h: f32,
        stroke: f32,
        color: Color,
    ) {
        let w = Self::measure_text(text, cap_h);
        self.draw_text(text, center_x - w * 0.5, y, cap_h, stroke, color);
    }
}

trait FloatAddSub {
    fn add(self, rhs: Self) -> Self;
    fn sub(self, rhs: Self) -> Self;
}

impl FloatAddSub for f32 {
    fn add(self, rhs: Self) -> Self {
        self + rhs
    }

    fn sub(self, rhs: Self) -> Self {
        self - rhs
    }
}
