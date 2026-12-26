use glam::DVec3;

use crate::{BodyEllipsoid, Geodetic, LocalFrame};

#[cfg(test)]
mod tests;

impl BodyEllipsoid {
    /// Where the line through `origin` along `direction`, both body-fixed, crosses this
    /// ellipsoid with `height_m` added to its axes: the two distances in lengths of
    /// `direction`, the lesser first. `None` when it passes beside the ellipsoid.
    ///
    /// The distances have different signs when `origin` is inside, and one of them is zero
    /// when it is on the surface.
    #[must_use]
    pub fn line_crossings(
        &self,
        origin: DVec3,
        direction: DVec3,
        height_m: f64,
    ) -> Option<[f64; 2]> {
        let equatorial = self.semi_major_m + height_m;
        let axes = DVec3::new(equatorial, equatorial, self.semi_minor_m() + height_m);
        let (origin, direction) = (origin / axes, direction / axes);
        // |origin + t direction|² = 1
        let a = direction.length_squared();
        let half_b = origin.dot(direction);
        let c = origin.length_squared() - 1.0;
        let discriminant = half_b * half_b - a * c;
        if !(a > 0.0 && a.is_finite() && discriminant >= 0.0) {
            return None;
        }
        // Adding two numbers of the same sign keeps the root that lies close to `origin` exact.
        let sum = -(half_b + discriminant.sqrt().copysign(half_b));
        let (first, second) = if sum == 0.0 {
            (0.0, 0.0)
        } else {
            (sum / a, c / sum)
        };
        Some([first.min(second), first.max(second)])
    }

    /// The first point ahead of `origin` where a ray meets this ellipsoid, both body-fixed.
    /// From inside, that is where the ray leaves it.
    #[must_use]
    pub fn first_hit(&self, origin: DVec3, direction: DVec3) -> Option<Geodetic> {
        let distances = self.line_crossings(origin, direction, 0.0)?;
        let ahead = distances.into_iter().find(|distance| *distance >= 0.0)?;
        Some(self.fixed_to_geodetic(origin + direction * ahead))
    }

    /// [`Self::first_hit`] for a ray given in the east-north-up frame at `anchor`, metres.
    #[must_use]
    pub fn first_hit_from_enu(
        &self,
        anchor: &Geodetic,
        origin_enu: DVec3,
        direction_enu: DVec3,
    ) -> Option<Geodetic> {
        let to_fixed = LocalFrame::at(anchor).enu_to_ecef();
        self.first_hit(
            self.geodetic_to_fixed(anchor) + to_fixed * origin_enu,
            to_fixed * direction_enu,
        )
    }
}
