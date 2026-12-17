//! Pose each oleo, wheel, torque link and drag stay from the same hard points.
//! The station drawing fixes the axle locations, and T.O. 01-75FG-2 fixes
//! the main trunnion station. Fold angles, stroke limits, door timing and
//! the nose trunnion are estimates constrained by the well envelope.
use glam::{DMat4, DVec3, Vec3};

use super::{
    MAIN_AXLE_Y, MAIN_AXLE_Z, MAIN_HALF_TREAD_M, MAIN_TYRE_HALF_WIDTH_M, NOSE_AXLE_Y, NOSE_AXLE_Z,
};
use crate::drawing::fs_to_y;

#[derive(Clone, Copy)]
pub(super) struct Leg {
    pub name: &'static str,
    pub wheel: &'static str,
    pub pivot: Vec3,
    pub axle: Vec3,
    pub side: f32,
}
impl Leg {
    pub fn nose() -> Self {
        Self {
            name: "Nose",
            wheel: "NoseWheel",
            pivot: Vec3::new(0.0, 1.742, -0.35),
            axle: Vec3::new(0.0, NOSE_AXLE_Y, NOSE_AXLE_Z),
            side: 0.0,
        }
    }
    pub fn main(side: f32) -> Self {
        let (name, wheel) = if side < 0.0 {
            ("MainLeft", "WheelLeft")
        } else {
            ("MainRight", "WheelRight")
        };
        let x = side * MAIN_HALF_TREAD_M;
        Self {
            name,
            wheel,
            pivot: Vec3::new(
                x - side * (MAIN_TYRE_HALF_WIDTH_M + 0.077),
                fs_to_y(179.875),
                -0.18,
            ),
            axle: Vec3::new(x, MAIN_AXLE_Y, MAIN_AXLE_Z),
            side,
        }
    }
    pub fn axis(self) -> Vec3 {
        (self.axle - self.pivot).with_x(0.0)
    }
    pub fn tube_end(self) -> Vec3 {
        self.axis() * if self.side == 0.0 { 0.55 } else { 0.62 }
    }
    pub fn shoe(self) -> Vec3 {
        self.axis() * if self.side == 0.0 { 0.68 } else { 1.0 }
    }
    pub fn drag(self) -> [Vec3; 2] {
        [
            Vec3::new(0.0, -1.24, if self.side == 0.0 { 0.014 } else { 0.132 }),
            self.axis() * 0.24,
        ]
    }
    pub fn pins(self) -> [Vec3; 3] {
        let a = self.tube_end() - 0.074 * Vec3::Y;
        let b = self.shoe() - 0.074 * Vec3::Y;
        let mid = (a + b) * 0.5;
        let bend = Vec3::X.cross((a - b).normalize());
        let depth = if self.side == 0.0 { 0.095 } else { 0.132 };
        [a, mid + bend * depth, b]
    }
    fn swing(self, retract: f64) -> DMat4 {
        let leg = self.axis().as_dvec3();
        // Centre the folded nose tread between the shut doors and
        // the underside of the trim stand at FS 125.
        let target_z = if self.side == 0.0 { -0.4795 } else { 0.026 };
        let rise = (target_z - f64::from(self.pivot.z)) / leg.length();
        let angle = leg.y.atan2(-leg.z) + rise.asin() + std::f64::consts::FRAC_PI_2;
        DMat4::from_rotation_x(-angle * retract)
    }
    fn scissor(self, shift: DVec3, lower: bool) -> DMat4 {
        let [a, k, b] = self.pins().map(|v| v.as_dvec3());
        let moved = b + shift;
        let chord = moved - a;
        let height = (k.distance_squared(a) - 0.25 * chord.length_squared())
            .max(0.0)
            .sqrt();
        let apex = (a + moved) * 0.5 + DVec3::X.cross(-chord.normalize()) * height;
        let (from, to) = if lower { (b, moved) } else { (a, a) };
        align(from, k, to, apex)
    }
    fn delta(self, leaf: &str, pose: &P38GearPose, index: usize) -> DMat4 {
        let deploy = pose.extension.clamp(0.0, 1.0);
        let fold = 1.0 - ((deploy - DOOR_LEAD) / (1.0 - DOOR_LEAD)).clamp(0.0, 1.0);
        let swing = self.swing(fold);
        let compression = pose.compression_m.get(index).copied().unwrap_or_default();
        let stroke = if index == 0 { 0.116 } else { 0.24 };
        let shift = -self.axis().as_dvec3().normalize() * compression.clamp(0.0, stroke) * deploy;
        let slide = DMat4::from_translation(shift);
        let steer = if index == 0 {
            -pose.steer_rad * deploy.powi(6)
        } else {
            0.0
        };
        let shoe = self.shoe().as_dvec3();
        let fork = swing
            * slide
            * DMat4::from_translation(shoe)
            * DMat4::from_rotation_z(steer)
            * DMat4::from_translation(-shoe);
        if leaf.starts_with(self.wheel) {
            let offset = (self.axle - self.pivot).as_dvec3();
            let phase = pose.phase_rad.get(index).copied().unwrap_or_default();
            return DMat4::from_translation(-offset)
                * fork
                * DMat4::from_translation(offset)
                * DMat4::from_rotation_x(-phase);
        }
        let suffix = leaf.strip_prefix(self.name).unwrap_or_default();
        match suffix {
            "DragBarrel" | "DragRod" => {
                let [fixed, end] = self.drag().map(|v| v.as_dvec3());
                let moved = swing.transform_point3(end);
                if suffix == "DragBarrel" {
                    align(fixed, end, fixed, moved)
                } else {
                    align(end, fixed, moved, fixed)
                }
            }
            "UpperLink" | "LowerLink" => swing * self.scissor(shift, suffix == "LowerLink"),
            "Truck" => fork,
            "Piston" => swing * slide,
            _ => swing,
        }
    }
}

fn align(a: DVec3, b: DVec3, c: DVec3, d: DVec3) -> DMat4 {
    let u = b - a;
    let v = d - c;
    let angle = u.cross(v).x.atan2(u.dot(v));
    DMat4::from_translation(c) * DMat4::from_rotation_x(angle) * DMat4::from_translation(-a)
}

/// Fraction of gear travel reserved for releasing the doors before the wheels descend.
const DOOR_LEAD: f64 = 0.16;

/// Landing gear inputs in nose, port, starboard order.
pub struct P38GearPose {
    /// Gear control travel, 0 stowed to 1 extended.
    pub extension: f64,
    /// Oleo stroke, metres.
    pub compression_m: [f64; 3],
    /// Axle rotations, radians.
    pub phase_rad: [f64; 3],
    /// Nose steering angle, radians.
    pub steer_rad: f64,
}
impl P38GearPose {
    /// Local joint transform relative to the exported P-38 rest pose.
    #[must_use]
    pub fn delta(&self, path: &str) -> Option<DMat4> {
        let leaf = path.strip_prefix("/P38g/Gear/")?;
        [Leg::nose(), Leg::main(-1.0), Leg::main(1.0)]
            .into_iter()
            .enumerate()
            .find(|(_, leg)| leaf.starts_with(leg.name) || leaf.starts_with(leg.wheel))
            .map(|(index, leg)| leg.delta(leaf, self, index))
    }
    /// Fraction of the door's open angle at a given gear extension.
    #[must_use]
    pub fn door_fraction(extension: f64) -> f64 {
        let t = (extension / DOOR_LEAD).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
}

#[cfg(test)]
mod tests;
