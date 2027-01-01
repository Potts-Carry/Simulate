//! Where a ray meets the glass of a screen in the cockpit.

use glam::DVec3;

use crate::pick::Ray;

/// The glass of a screen: a flat picture in the airframe rest frame (metres), by three of
/// its corners as whoever reads it sees them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glass {
    /// The top left corner.
    pub top_left: DVec3,
    /// The top right corner.
    pub top_right: DVec3,
    /// The bottom left corner.
    pub bottom_left: DVec3,
}

/// Where a ray meets the plane of a [`Glass`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlassHit {
    /// The place as parts of the picture's width and height from its top left corner. Beside
    /// the picture it is below zero or from one up.
    pub at: [f64; 2],
    /// Distance along the normalized ray, metres.
    pub distance_m: f64,
}

impl GlassHit {
    /// Whether the place is on the picture.
    #[must_use]
    pub fn on_picture(&self) -> bool {
        self.at.iter().all(|part| (0.0..1.0).contains(part))
    }
}

impl Glass {
    /// The point of the glass at these parts of the picture's width and height from its top
    /// left corner.
    #[must_use]
    pub fn point(&self, at: [f64; 2]) -> DVec3 {
        let [x, y] = at;
        let right = self.top_right - self.top_left;
        let down = self.bottom_left - self.top_left;
        self.top_left + right * x + down * y
    }

    /// Where `ray` meets the plane of the glass, on the picture or beside it. A ray that
    /// comes from behind, or that runs along the plane or away from it, does not meet it.
    #[must_use]
    pub fn met_by(&self, ray: Ray) -> Option<GlassHit> {
        let direction = ray.direction.try_normalize()?;
        let right = self.top_right - self.top_left;
        let down = self.bottom_left - self.top_left;
        // Points away from whoever reads the picture.
        let inward = right.cross(down);
        let area_sq = inward.length_squared();
        let approach = direction.dot(inward);
        if area_sq <= 0.0 || approach <= 1e-9 * area_sq.sqrt() {
            return None;
        }
        let distance_m = (self.top_left - ray.origin).dot(inward) / approach;
        let place = ray.origin + direction * distance_m - self.top_left;
        let at = [
            place.cross(down).dot(inward) / area_sq,
            right.cross(place).dot(inward) / area_sq,
        ];
        let met = distance_m >= 0.0 && distance_m.is_finite() && at.iter().all(|x| x.is_finite());
        met.then_some(GlassHit { at, distance_m })
    }
}
