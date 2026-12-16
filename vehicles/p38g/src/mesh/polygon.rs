//! Flat polygon fans for clipped plates and loft end caps.

use super::MeshBuilder;
use glam::{Vec2, Vec3};

impl MeshBuilder {
    pub(crate) fn polygon(&mut self, points: &[Vec3], outward: Vec3) {
        let &[p0, p1, _, ..] = points else {
            return;
        };
        // Clipping at a board edge can produce repeated or collinear corners.
        // Choose the first triangle the fan actually draws for the flat normal.
        let mut normal = points
            .iter()
            .zip(points.iter().skip(1))
            .map(|(&a, &b)| (a - p0).cross(b - p0))
            .find(|n| n.length_squared() >= super::MIN_NORMAL_SQUARED)
            .unwrap_or(outward);
        if normal.dot(outward) < 0.0 {
            normal = -normal;
        }
        let first = self.push_vertex(p0, normal, Vec2::ZERO);
        let mut previous = self.push_vertex(p1, normal, Vec2::ZERO);
        for point in points.iter().skip(2) {
            let current = self.push_vertex(*point, normal, Vec2::ZERO);
            self.push_oriented([first, previous, current], outward);
            previous = current;
        }
    }
}
