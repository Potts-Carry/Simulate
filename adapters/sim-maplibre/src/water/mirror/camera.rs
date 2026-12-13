//! Fit the aircraft above the plane as seen from the reflected eye.

use glam::{Mat4, Vec3, camera::rh};

use super::super::smoothstep;

const CLOSE: f32 = 1.05;
const CROPPED: f32 = 1.02;

pub(super) fn projection(eye: Vec3, offset: Vec3, radius: f32) -> (Mat4, Vec3) {
    let distance = offset.length();
    let axis = offset / distance;
    let up = if axis.z.abs() > 0.99 {
        Vec3::Y
    } else {
        Vec3::Z
    };
    if distance >= CLOSE * radius {
        let view = rh::view::look_to_mat4(eye, axis, up);
        let fov = 2.0 * (radius / distance).asin();
        let projection =
            rh::proj::directx::perspective(fov, 1.0, distance - radius, distance + radius);
        // Inside the sphere the centre plane can lie behind the receiver.
        // Ease the ray intersection towards a horizontal plane on approach.
        let weight = smoothstep(CLOSE, CLOSE + 0.20, distance / radius);
        return (projection * view, Vec3::Z.lerp(axis, weight));
    }

    // Crop the submerged part continuously while the whole sphere is
    // still in front of the eye. Then tilt up, keeping the same pinhole.
    let height = -eye.z * 0.5;
    let crop = 1.0 - smoothstep(CROPPED, CLOSE, distance / radius);
    let bottom = offset.z - radius;
    let cap = Cap {
        offset,
        radius,
        floor: bottom + (height - bottom).max(0.0) * crop,
    };
    // Every remaining x has dot(axis,x) >= distance - radius and z >= height
    // once the tilt starts. The unnormalized depth is thus at least 0.02 R.
    let tilt = (CROPPED * radius - distance).max(0.0) / height;
    let forward = (axis + Vec3::Z * tilt).normalize();
    let view = rh::view::look_to_mat4(eye, forward, up);
    (cap.frustum(&view) * view, Vec3::Z)
}

struct Cap {
    offset: Vec3,
    radius: f32,
    floor: f32,
}

impl Cap {
    // Maximum dot(n,x) over the sphere clipped by the horizontal plane.
    // If the tangent is underwater the extremum is on the circular rim.
    fn support(&self, n: Vec3) -> f32 {
        let len = n.length();
        let depth = self.offset.z - self.floor;
        if self.radius * n.z >= -depth * len {
            return self.offset.dot(n) + self.radius * len;
        }
        let rim = (self.radius * self.radius - depth * depth).max(0.0).sqrt();
        self.offset.with_z(self.floor).dot(n) + rim * n.truncate().length()
    }

    fn frustum(&self, view: &Mat4) -> Mat4 {
        let forward = -view.row(2).truncate();
        let right = view.row(0).truncate();
        let up = view.row(1).truncate();
        let near = -self.support(-forward);
        let far = self.support(forward);
        let limit = (self.offset.length() + self.radius) / near;
        // Each side touches the cap where max(dot(side - slope * forward, x))
        // crosses zero. Positive depth makes this monotone even inside the ball.
        let side = |dir: Vec3| {
            let (mut lo, mut hi) = (-limit, limit);
            for _ in 0..24 {
                let slope = 0.5 * (lo + hi);
                if self.support(dir - forward * slope) > 0.0 {
                    lo = slope;
                } else {
                    hi = slope;
                }
            }
            hi * near
        };
        rh::proj::directx::frustum(-side(-right), side(right), -side(-up), side(up), near, far)
    }
}
