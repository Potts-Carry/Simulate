//! Select the cloud reconstruction pattern per viewport and frame.

use glam::{DMat4, DVec2};

/// Maximum displacement of a far-plane corner in cloud texels. A cut, large
/// pan or FOV change can expose parts of the sky outside the previous frustum.
pub(super) fn screen_motion(previous_from_current: DMat4, [w, h]: [u32; 2]) -> f64 {
    let extent = DVec2::new(f64::from(w), f64::from(h)) * 0.5;
    let mut motion = 0.0_f64;
    for corner in [DVec2::ONE, DVec2::new(1.0, -1.0)] {
        for ndc in [corner, -corner] {
            let clip = previous_from_current * ndc.extend(0.0).extend(1.0);
            if !clip.is_finite() || clip.w <= 0.0 {
                return f64::INFINITY;
            }
            let prev_ndc = clip.truncate().truncate() / clip.w;
            motion = motion.max(((prev_ndc - ndc) * extent).length());
        }
    }
    motion
}

/// A flash uses both halves of the emission texture in the same frame.
/// At low cadence or during a pan prefer independent full-frame samples.
pub(super) fn pattern(
    [w, h]: [u32; 2],
    valid: bool,
    motion: f64,
    dt: f32,
    flash: bool,
) -> [u32; 4] {
    let staggered = valid && w > 1 && h > 1 && !flash && motion <= 12.0 && dt <= 0.10;
    [w, h, u32::from(valid), u32::from(staggered)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_continuous_views_interleave() {
        let size = [853, 480];
        assert_eq!(pattern(size, true, 1.0, 0.04, false), [853, 480, 1, 1]);
        assert_eq!(pattern(size, false, 0.0, 0.0, false), [853, 480, 0, 0]);
        assert_eq!(pattern(size, true, 1.0, 0.01, true), [853, 480, 1, 0]);
        assert_eq!(pattern(size, true, 16.0, 0.01, false), [853, 480, 1, 0]);
        assert_eq!(pattern(size, true, 0.0, 0.3, false), [853, 480, 1, 0]);
        assert_eq!(pattern([1, 2], true, 0.0, 0.03, false), [1, 2, 1, 0]);
    }

    #[test]
    fn accounts_for_zoom_and_rejects_views_behind_the_eye() {
        let size = [800, 600];
        let zoom = DMat4::from_scale(glam::DVec3::new(1.1, 1.1, 1.0));
        assert!((screen_motion(zoom, size) - 50.0).abs() < 1e-6);
        assert_eq!(screen_motion(DMat4::IDENTITY, size), 0.0);
        assert!(screen_motion(-DMat4::IDENTITY, size).is_infinite());
    }
}
