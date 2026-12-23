//! Exact forward-retraction kinematics for the WP-3D Orion dual-wheel tricycle landing gear.
//!
//! All three legs (nose `FS 265`, port main `FS 621 BL -187`, starboard main `FS 621 BL +187`)
//! retract forward into their recessed bays (`FS 195..272` nose, `FS 515..635` inboard nacelles
//! `#2`/`#3`) with timed door sequencing so tyres clear doors, roofs, and bulkheads across
//! `extension ∈ [0.0, 1.0]`.

use glam::{DMat4, DVec3, Vec3};

use crate::drawing::{
    INBOARD_NACELLE_BL_IN, INCH_M, LF_RADOME_TRAVEL_IN, MAIN_AXLE_FS_IN, MAIN_AXLE_WL_IN,
    NOSE_AXLE_FS_IN, NOSE_AXLE_WL_IN, station_to_m, wl_to_z,
};

/// Fraction of normalized gear travel reserved for opening doors before the legs swing down.
pub(crate) const DOOR_LEAD: f64 = 0.16;

/// Vertical offset (metres, negative down) of the lower-fuselage radome at normalized gear
/// `extension`: tucked against the belly with the wheels down, lowered clear of it in flight.
///
/// The radome starts down once the legs are half retracted. The travel is read off ground and
/// airborne photographs; the timing is an assumption.
#[must_use]
pub fn lf_radome_offset_m(extension: f64) -> f64 {
    let t = (1.0 - extension.clamp(0.0, 1.0) * 2.0).clamp(0.0, 1.0);
    -f64::from(LF_RADOME_TRAVEL_IN * INCH_M) * t * t * (3.0 - 2.0 * t)
}

/// Hardpoint geometry for one landing gear leg in aircraft coordinates (`+X` right, `+Y` fwd, `+Z` up).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Leg {
    /// Prim-path prefix (`"Nose"`, `"MainLeft"`, `"MainRight"`).
    pub name: &'static str,
    /// Wheel prim-path prefix (`"NoseWheel"`, `"WheelLeft"`, `"WheelRight"`).
    pub wheel: &'static str,
    /// Upper trunnion pivot in aircraft metres.
    pub pivot: Vec3,
    /// Static dual-wheel axle midpoint in aircraft metres.
    pub axle: Vec3,
    /// Side indicator: `0.0` nose, `-1.0` port main, `+1.0` starboard main.
    pub side: f32,
}

impl Leg {
    /// Dual-wheel nose landing gear (`FS 265.0`, `BL 0.0`, `WL 43.2` static axle).
    pub(crate) fn nose() -> Self {
        Self {
            name: "Nose",
            wheel: "NoseWheel",
            pivot: station_to_m(263.0, 0.0, 96.0),
            axle: station_to_m(NOSE_AXLE_FS_IN, 0.0, NOSE_AXLE_WL_IN),
            side: 0.0,
        }
    }

    /// Dual-wheel main landing gear (`FS 621.0`, `BL ±187.0`, `WL 42.1` static axle).
    pub(crate) fn main(side: f32) -> Self {
        let (name, wheel) = if side < 0.0 {
            ("MainLeft", "WheelLeft")
        } else {
            ("MainRight", "WheelRight")
        };
        let bl = side.signum() * INBOARD_NACELLE_BL_IN;
        Self {
            name,
            wheel,
            pivot: station_to_m(616.0, bl, 101.0),
            axle: station_to_m(MAIN_AXLE_FS_IN, bl, MAIN_AXLE_WL_IN),
            side: side.signum(),
        }
    }

    /// Vector from trunnion pivot to static axle in the leg's vertical plane.
    pub(crate) fn axis(self) -> Vec3 {
        (self.axle - self.pivot).with_x(0.0)
    }

    /// Lower end of the fixed outer shock cylinder relative to `pivot`.
    pub(crate) fn tube_end(self) -> Vec3 {
        self.axis() * if self.side == 0.0 { 0.56 } else { 0.60 }
    }

    /// Lower axle-fork collar (`shoe`) relative to `pivot`.
    pub(crate) fn shoe(self) -> Vec3 {
        self.axis() * if self.side == 0.0 { 0.86 } else { 0.90 }
    }

    /// Forward drag-brace `[bay_anchor, strut_collar]` relative to `pivot`.
    pub(crate) fn drag(self) -> [Vec3; 2] {
        if self.side == 0.0 {
            [
                Vec3::new(0.0, 56.0 * INCH_M, 14.0 * INCH_M),
                self.axis() * 0.44,
            ]
        } else {
            [
                Vec3::new(0.0, 82.0 * INCH_M, 12.0 * INCH_M),
                self.axis() * 0.42,
            ]
        }
    }

    /// Scissor torque-link pins `[upper_a, knee_k, lower_b]` relative to `pivot`.
    pub(crate) fn pins(self) -> [Vec3; 3] {
        // Nose torque links face forward (+Y, visible in `ext_05`); main links face aft (-Y).
        let dir_y = if self.side == 0.0 { 1.0_f32 } else { -1.0_f32 };
        let offset_y = if self.side == 0.0 { 0.095 } else { 0.115 };
        let a = self.tube_end() + Vec3::Y * (dir_y * offset_y);
        let b = self.shoe() + Vec3::Y * (dir_y * offset_y);
        let mid = 0.5 * (a + b);
        let depth = if self.side == 0.0 { 0.145 } else { 0.175 };
        [a, mid + Vec3::Y * (dir_y * depth), b]
    }

    /// Target stowed axle waterline in metres (clears closed doors and bay ceiling).
    fn stowed_axle_z(self) -> f64 {
        f64::from(wl_to_z(if self.side == 0.0 { 101.8 } else { 104.5 }))
    }

    /// Forward retraction rotation about `+X` (`+angle` swings downward leg forward into `+Y`).
    pub(crate) fn swing(self, fold: f64) -> DMat4 {
        let leg = self.axis().as_dvec3();
        let len = leg.length().max(1e-6);
        let target_dz = self.stowed_axle_z() - f64::from(self.pivot.z);
        let target_ang = (target_dz / len).clamp(-0.99, 0.99).asin();
        let rest_ang = leg.z.atan2(leg.y);
        let full_angle = target_ang - rest_ang;
        DMat4::from_rotation_x(full_angle * fold)
    }

    fn scissor(self, shift: DVec3, lower: bool) -> DMat4 {
        let [a, k, b] = self.pins().map(|v| v.as_dvec3());
        let moved = b + shift;
        let chord = moved - a;
        let link_len_sq = k.distance_squared(a);
        let height = (link_len_sq - 0.25 * chord.length_squared())
            .max(0.0)
            .sqrt();
        let dir_y = if self.side == 0.0 { 1.0_f64 } else { -1.0_f64 };
        let bend = DVec3::X.cross(chord.normalize_or(DVec3::NEG_Z)) * dir_y;
        let apex = 0.5 * (a + moved) + bend * height;
        let (from, to) = if lower { (b, moved) } else { (a, a) };
        align_x_plane(from, k, to, apex)
    }

    fn delta_for_leaf(self, leaf: &str, pose: &Wp3dGearPose, index: usize) -> DMat4 {
        let deploy = pose.extension.clamp(0.0, 1.0);
        let fold = 1.0 - ((deploy - DOOR_LEAD) / (1.0 - DOOR_LEAD)).clamp(0.0, 1.0);
        let swing = self.swing(fold);
        let comp = pose.compression_m.get(index).copied().unwrap_or_default();
        let max_stroke = if index == 0 { 0.28 } else { 0.36 };
        let shift = -self.axis().as_dvec3().normalize() * comp.clamp(0.0, max_stroke) * deploy;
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
                let [anchor, collar] = self.drag().map(|v| v.as_dvec3());
                let moved = swing.transform_point3(collar);
                if suffix == "DragBarrel" {
                    align_x_plane(anchor, collar, anchor, moved)
                } else {
                    align_x_plane(collar, anchor, moved, anchor)
                }
            }
            "UpperLink" | "LowerLink" => swing * self.scissor(shift, suffix == "LowerLink"),
            "Truck" | "Brakes" => fork,
            "Piston" => swing * slide,
            "Strut" | "SideStay" | "HydLine" | "TaxiLightHousing" | "TaxiLightLenses" => swing,
            _ => DMat4::IDENTITY,
        }
    }
}

fn align_x_plane(a: DVec3, b: DVec3, c: DVec3, d: DVec3) -> DMat4 {
    let u = b - a;
    let v = d - c;
    let angle = u.cross(v).x.atan2(u.dot(v));
    DMat4::from_translation(c) * DMat4::from_rotation_x(angle) * DMat4::from_translation(-a)
}

/// Kinematic pose inputs for the WP-3D retractable dual-wheel tricycle landing gear.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wp3dGearPose {
    /// Gear extension normalized `0.0` (stowed) to `1.0` (down and locked).
    pub extension: f64,
    /// Oleo compression per leg `[nose, port_main, stbd_main]`, metres.
    pub compression_m: [f64; 3],
    /// Wheel spin angle per leg `[nose, port_main, stbd_main]`, radians.
    pub phase_rad: [f64; 3],
    /// Nose-wheel steering deflection, radians (`+` right).
    pub steer_rad: f64,
}

impl Wp3dGearPose {
    /// Returns whether a leaf name under `/Wp3d/Gear/` is a moving leg/wheel part
    /// (excluding static wheel-well bays and hinged gear doors articulated separately).
    fn is_moving_leaf(leaf: &str) -> bool {
        !leaf.contains('/') && !leaf.contains("Bay") && !leaf.contains("Door")
    }

    /// Computes the local articulation delta transform for a gear part `leaf` at this pose.
    #[must_use]
    pub fn part_delta(&self, leaf: &str) -> DMat4 {
        let trimmed = leaf.strip_prefix("/Wp3d/Gear/").unwrap_or(leaf);
        if !Self::is_moving_leaf(trimmed) {
            return DMat4::IDENTITY;
        }
        [Leg::nose(), Leg::main(-1.0), Leg::main(1.0)]
            .into_iter()
            .enumerate()
            .find(|(_, leg)| trimmed.starts_with(leg.name) || trimmed.starts_with(leg.wheel))
            .map_or(DMat4::IDENTITY, |(idx, leg)| {
                leg.delta_for_leaf(trimmed, self, idx)
            })
    }

    /// Computes the local articulation delta transform for a full USD path under `/Wp3d/Gear/`.
    #[must_use]
    pub fn delta(&self, path: &str) -> Option<DMat4> {
        let leaf = path.strip_prefix("/Wp3d/Gear/")?;
        if !Self::is_moving_leaf(leaf) {
            return None;
        }
        [Leg::nose(), Leg::main(-1.0), Leg::main(1.0)]
            .into_iter()
            .enumerate()
            .find(|(_, leg)| leaf.starts_with(leg.name) || leaf.starts_with(leg.wheel))
            .map(|(idx, leg)| leg.delta_for_leaf(leaf, self, idx))
    }

    /// Smooth door-opening fraction `[0.0, 1.0]` at a given normalized gear `extension`.
    #[must_use]
    pub fn door_fraction(extension: f64) -> f64 {
        let t = (extension / DOOR_LEAD).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::{y_to_fs, z_to_wl};

    #[test]
    fn forward_retraction_stows_wheels_cleanly_inside_bays() {
        let stowed = Wp3dGearPose {
            extension: 0.0,
            ..Default::default()
        };
        // Nose dual 28x7.7 wheels (unloaded R = 14.0 in) inside nose bay FS 195..272, WL 85.5..122.0.
        let nose = Leg::nose();
        let nose_m = stowed.part_delta("NoseWheel");
        let nose_axle = nose_m.transform_point3(DVec3::ZERO) + nose.axle.as_dvec3();
        let nose_fs = y_to_fs(nose_axle.y as f32);
        let nose_wl = z_to_wl(nose_axle.z as f32);
        assert!(
            nose_fs - 14.0 > 195.0,
            "nose tire fwd {nose_fs} clears FS 195"
        );
        assert!(
            nose_fs + 14.0 < 272.0,
            "nose tire aft {nose_fs} clears FS 272"
        );
        assert!(
            nose_wl - 14.0 > 86.0,
            "nose tire bottom {nose_wl} clears closed doors"
        );
        assert!(
            nose_wl + 14.0 < 122.0,
            "nose tire top {nose_wl} clears bay roof"
        );

        // Main dual 40x14 wheels (unloaded R = 20.0 in) inside inboard nacelle bay FS 515..635, WL 82..126.5.
        let main = Leg::main(-1.0);
        let main_m = stowed.part_delta("WheelLeft");
        let main_axle = main_m.transform_point3(DVec3::ZERO) + main.axle.as_dvec3();
        let main_fs = y_to_fs(main_axle.y as f32);
        let main_wl = z_to_wl(main_axle.z as f32);
        assert!(
            main_fs - 20.0 > 515.0,
            "main tire fwd {main_fs} clears FS 515"
        );
        assert!(
            main_fs + 20.0 < 635.0,
            "main tire aft {main_fs} clears FS 635"
        );
        assert!(
            main_wl - 20.0 > 82.0,
            "main tire bottom {main_wl} clears closed doors"
        );
        assert!(
            main_wl + 20.0 < 126.5,
            "main tire top {main_wl} clears nacelle roof"
        );
    }

    #[test]
    fn doors_open_completely_before_legs_descend() {
        assert!((Wp3dGearPose::door_fraction(0.0) - 0.0).abs() < 1e-9);
        assert!((Wp3dGearPose::door_fraction(DOOR_LEAD) - 1.0).abs() < 1e-9);
        assert!((Wp3dGearPose::door_fraction(1.0) - 1.0).abs() < 1e-9);
        let at_lead = Wp3dGearPose {
            extension: DOOR_LEAD,
            ..Default::default()
        };
        let stowed = Wp3dGearPose {
            extension: 0.0,
            ..Default::default()
        };
        let diff = (at_lead.part_delta("NoseWheel") - stowed.part_delta("NoseWheel"))
            .to_cols_array()
            .iter()
            .map(|v| v.abs())
            .fold(0.0_f64, f64::max);
        assert!(diff < 1e-9, "legs stay stowed until doors reach full open");
    }

    #[test]
    fn articulated_prims_hit_axle_landmarks_and_have_valid_buffers() {
        let prims = crate::articulated::articulated_prims();
        assert!(
            prims.len() >= 60,
            "expected rich gear+surface prims, got {}",
            prims.len()
        );
        let nose = prims.iter().find(|p| p.prim_path == "/Wp3d/Gear/NoseWheel");
        assert!(nose.is_some());
        if let Some(nose) = nose {
            let nt = nose.rest_to_aircraft.w_axis.truncate();
            assert!((y_to_fs(nt.y as f32) - NOSE_AXLE_FS_IN).abs() < 1e-3);
            assert!((z_to_wl(nt.z as f32) - NOSE_AXLE_WL_IN).abs() < 1e-3);
        }
        let left = prims.iter().find(|p| p.prim_path == "/Wp3d/Gear/WheelLeft");
        assert!(left.is_some());
        if let Some(left) = left {
            let lt = left.rest_to_aircraft.w_axis.truncate();
            assert!((y_to_fs(lt.y as f32) - MAIN_AXLE_FS_IN).abs() < 1e-3);
            assert!((z_to_wl(lt.z as f32) - MAIN_AXLE_WL_IN).abs() < 1e-3);
        }

        for p in &prims {
            assert!(!p.vertices.is_empty(), "{} empty vertices", p.prim_path);
            assert!(!p.indices.is_empty(), "{} empty indices", p.prim_path);
            assert_eq!(p.indices.len() % 3, 0, "{} non-tri indices", p.prim_path);
            let n = p.vertices.len() as u32;
            assert!(
                p.indices.iter().all(|&i| i < n),
                "{} OOB index",
                p.prim_path
            );
            assert!(
                p.vertices
                    .iter()
                    .all(|v| v.position.iter().all(|c| c.is_finite())),
                "{} non-finite vertex",
                p.prim_path
            );
        }
    }

    #[test]
    fn static_bays_and_doors_are_never_swung_by_gear_pose() {
        let stowed = Wp3dGearPose {
            extension: 0.0,
            ..Default::default()
        };
        let prims = crate::articulated::articulated_prims();
        let mut bay_count = 0_usize;
        let mut door_count = 0_usize;
        for p in prims
            .iter()
            .filter(|p| p.prim_path.starts_with("/Wp3d/Gear/"))
        {
            if p.prim_path.contains("Bay") {
                bay_count = bay_count.wrapping_add(1);
                assert_eq!(
                    stowed.delta(&p.prim_path),
                    None,
                    "{} must stay fixed",
                    p.prim_path
                );
                assert_eq!(stowed.part_delta(&p.prim_path), DMat4::IDENTITY);
            } else if p.prim_path.contains("GearDoor") {
                door_count = door_count.wrapping_add(1);
                assert_eq!(
                    stowed.delta(&p.prim_path),
                    None,
                    "{} uses hinge door_fraction",
                    p.prim_path
                );
                assert!(
                    p.custom_hinge_axis.is_some(),
                    "{} needs door hinge axis",
                    p.prim_path
                );
            } else {
                let d = stowed.delta(&p.prim_path);
                assert!(
                    d.is_some(),
                    "moving gear part {} must articulate",
                    p.prim_path
                );
                assert_ne!(
                    d,
                    Some(DMat4::IDENTITY),
                    "{} must retract when stowed",
                    p.prim_path
                );
            }
        }
        assert_eq!(bay_count, 12, "3 bays x 4 static prims");
        assert_eq!(door_count, 12, "6 doors x (outer skin + zinc liner)");
    }
}
