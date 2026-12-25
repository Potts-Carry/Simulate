//! How long a millimetre is on the screen.

/// Logical pixels to the millimetre: 163 to the inch, as on the tablet with the finest
/// logical pixels. On every other screen a logical pixel is longer, and so is everything
/// on the page.
const LOGICAL_PX_PER_MM: f32 = 163.0 / 25.4;

/// The shortest side of anything a finger works, millimetres.
pub const FINGER_MM: f32 = 9.0;

/// How many pixels of the surface make a millimetre of the page.
///
/// A window knows its pixels and how many of them make one logical pixel, but not how
/// large the screen is. The page takes a logical pixel to be 1/163 inch, the least that any
/// tablet makes it, so that what is meant to be [`FINGER_MM`] wide is that wide or wider
/// under a finger. On a desk, where a logical pixel is about 1/100 inch, the page comes out
/// larger than it says and is read from further away.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale {
    px_per_mm: f32,
}

impl Scale {
    /// The scale of a window with `scale_factor` pixels to a logical pixel. A factor that
    /// is no positive number counts as one.
    #[must_use]
    pub fn of_window(scale_factor: f64) -> Self {
        let factor = scale_factor as f32;
        let usable = factor.is_finite() && factor > 0.0;
        Self {
            px_per_mm: LOGICAL_PX_PER_MM * if usable { factor } else { 1.0 },
        }
    }

    /// `mm` millimetres in pixels.
    #[must_use]
    pub fn px(self, mm: f32) -> f32 {
        mm * self.px_per_mm
    }

    /// `px` pixels in millimetres.
    #[must_use]
    pub fn mm(self, px: f32) -> f32 {
        px / self.px_per_mm
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finger_is_at_least_nine_millimetres_on_the_finest_tablet() {
        // 9 mm are 0.3543 inch, at 163 to the inch 57.76 logical pixels.
        let once = Scale::of_window(1.0).px(FINGER_MM);
        assert!((once - 57.755).abs() < 0.01, "{once}");
        // Two pixels to the logical pixel make twice as many.
        assert!((Scale::of_window(2.0).px(FINGER_MM) - 2.0 * once).abs() < 0.01);
        assert!((Scale::of_window(2.0).mm(2.0 * once) - FINGER_MM).abs() < 1e-4);
    }

    #[test]
    fn a_window_without_a_scale_is_drawn_at_one() {
        for odd in [0.0, -2.0, f64::NAN, f64::INFINITY] {
            assert_eq!(Scale::of_window(odd), Scale::of_window(1.0));
        }
    }
}
