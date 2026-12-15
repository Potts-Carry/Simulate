//! Conservative pixel coverage of an articulated part. The cockpit refresh
//! uses the same clip transform as the mesh and includes a guard for MSAA.

use glam::{Mat4, Vec2, Vec3};

pub(super) struct Bounds {
    min: Vec3,
    max: Vec3,
}

impl Bounds {
    pub(super) fn of(vertices: &[crate::UsdMeshVertex]) -> Self {
        let mut min = Vec3::INFINITY;
        let mut max = Vec3::NEG_INFINITY;
        for v in vertices {
            let p = Vec3::from(v.position);
            min = min.min(p);
            max = max.max(p);
        }
        Self { min, max }
    }
}

pub(super) struct Coverage {
    min: Vec2,
    max: Vec2,
}

impl Coverage {
    pub(super) fn empty() -> Self {
        Self {
            min: Vec2::INFINITY,
            max: Vec2::NEG_INFINITY,
        }
    }

    pub(super) fn include(&mut self, bounds: &Bounds, clip: Mat4) {
        let mut in_front = false;
        let mut behind = false;
        for x in [bounds.min.x, bounds.max.x] {
            for y in [bounds.min.y, bounds.max.y] {
                for z in [bounds.min.z, bounds.max.z] {
                    let p = clip * Vec3::new(x, y, z).extend(1.0);
                    if p.w <= 1e-6 {
                        behind = true;
                        continue;
                    }
                    in_front = true;
                    let uv = p.truncate().truncate() * Vec2::new(0.5, -0.5) / p.w + 0.5;
                    self.min = self.min.min(uv);
                    self.max = self.max.max(uv);
                }
            }
        }
        // Near the eye plane a projected box can extend beyond its corners.
        if in_front && behind {
            self.min = Vec2::ZERO;
            self.max = Vec2::ONE;
        }
    }

    pub(super) fn pixels(&self, [w, h]: [u32; 2]) -> Option<[u32; 4]> {
        let size = Vec2::new(w as f32, h as f32);
        if self.min.cmpgt(Vec2::ONE).any() || self.max.cmplt(Vec2::ZERO).any() {
            return None;
        }
        let [x, y] = (self.min * size - 2.0)
            .max(Vec2::ZERO)
            .floor()
            .as_uvec2()
            .to_array();
        let [r, b] = (self.max * size + 2.0)
            .min(size)
            .ceil()
            .as_uvec2()
            .to_array();
        Some([x, y, r - x, b - y])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn y_down_scissor_with_guard_and_clip() {
        let mut region = Coverage::empty();
        assert_eq!(region.pixels([200, 100]), None);
        let bounds = Bounds {
            min: Vec3::new(-1.0, 0.0, 0.0),
            max: Vec3::new(-0.5, 0.5, 0.0),
        };
        region.include(&bounds, Mat4::IDENTITY);
        assert_eq!(region.pixels([200, 100]), Some([0, 23, 52, 29]));
        let mut hidden = Coverage::empty();
        hidden.include(&bounds, Mat4::from_translation(4.0 * Vec3::X));
        assert_eq!(hidden.pixels([200, 100]), None);
    }

    #[test]
    fn crossing_the_eye_plane_keeps_full_coverage() {
        let mut region = Coverage::empty();
        let clip = glam::camera::rh::proj::directx::perspective(1.0, 1.0, 0.01, 100.0);
        region.include(
            &Bounds {
                min: -Vec3::ONE,
                max: Vec3::ONE,
            },
            clip,
        );
        assert_eq!(region.pixels([320, 180]), Some([0, 0, 320, 180]));
    }
}
