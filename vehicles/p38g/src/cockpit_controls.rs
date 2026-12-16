//! Flight and engine controls in reach of the seat, each moving with the control it
//! is: the open-top control wheel on its arm from the starboard column, the left
//! console's throttle quadrant, elevator tab wheel and gear lever, the right side's
//! flap lever, column-mounted aileron trim, rudder trim, pedals and the fuel
//! selector valves on the floor.
//!
//! Placement and shapes follow two period Lockheed photographs of a P-38G cockpit
//! (<https://commons.wikimedia.org/wiki/File:Lockheed_P-38G_cockpit_looking_in_from_left_wing_061019-F-1234P-004.jpg>,
//! <https://commons.wikimedia.org/wiki/File:Lockheed_P-38G_cockpit_looking_in_from_right_wing_061019-F-1234P-003.jpg>)
//! and the P-38H/J/L pilot's flight operating instructions
//! (<http://www.airwar.ru/other/bibl/p-38pilot.pdf>, figures 4, 7 and 9). Travel maps
//! flight model commands to visual positions. Where the early limits
//! are unknown, estimates and other variants are identified at the joint.

use glam::Vec3;

use crate::mesh::{
    Inside, MeshBuilder, P38ControlJoint, P38Material, P38MeshPrim, P38PartRole, fixed, mat,
};

pub(crate) mod column;
mod floor;
pub(crate) mod left_console;
mod map_light;
pub(crate) mod right_side;

pub use column::p38g_uv_flood_lamp_m;
pub(crate) use floor::pedestal::legends as pedestal_legends;

// Early K-1 and A-1 units share the same square pattern on the
// two completed panels in Hangar Thirteen’s oxygen gauge comparison.
// Nominal 1⅞ inch pitch estimated from the four exposed A-1 heads.
const OXYGEN_STUD: f32 = 0.0238125;

/// Black phenolic or hard-rubber grips and small knobs.
const GRIP_BLACK: P38Material = mat([0.012, 0.011, 0.011], 0.0, 0.26);
/// Polished steel on the upright and lever shafts in Z-4972.
const POLISHED: P38Material = mat([0.19, 0.18, 0.17], 0.88, 0.19);
/// Hard rubber worn brown-grey and polished where the hands grip.
const GRIP_WORN: P38Material = mat([0.012, 0.0105, 0.009], 0.0, 0.16);
/// The throttles' light ball knobs; the photographs show them pale, read as ivory phenolic.
const KNOB_IVORY: P38Material = mat([0.62, 0.58, 0.48], 0.0, 0.35);
/// Black enamel on the column, arm and levers, worn semi-gloss.
const ENAMEL_BLACK: P38Material = mat([0.05, 0.05, 0.052], 0.2, 0.5);
/// Steel where hands and boots have worn the paint through.
const WORN_STEEL: P38Material = mat([0.50, 0.50, 0.49], 0.9, 0.36);
/// Cadmium-plated fittings: the hub boss, pivots and pedal frames.
const CADMIUM: P38Material = mat([0.30, 0.30, 0.29], 0.8, 0.5);
/// The canvas boot where the column passes through the floor.
const CANVAS: P38Material = mat([0.68, 0.66, 0.6], 0.0, 0.9);

pub(crate) fn polyline(mesh: &mut MeshBuilder, points: &[Vec3], radius: f32, sides: u32) {
    for pair in points.windows(2) {
        if let [a, b] = pair {
            mesh.tube(*a, *b, radius, radius, sides);
        }
    }
    // Spheres at the bends close the tubes' open joints.
    for p in points.iter().skip(1).take(points.len().saturating_sub(2)) {
        mesh.ellipsoid(*p, Vec3::splat(radius), sides, sides / 2);
    }
}

/// A smooth tube of `radius` swept along `points`, which lie in a plane whose normal
/// is `normal` (a wheel rim's axis): one shaded surface, without the facets of
/// joined straight tubes.
pub(crate) fn sweep(
    mesh: &mut MeshBuilder,
    points: &[Vec3],
    radius: f32,
    normal: Vec3,
    sides: u32,
) {
    let tangent = |i: usize| {
        let before = points.get(i.saturating_sub(1)).or(points.get(i));
        let after = points.get(i + 1).or(points.get(i));
        match (before, after) {
            (Some(a), Some(b)) => (*b - *a).normalize_or(Vec3::X),
            _ => Vec3::X,
        }
    };
    let rings: Vec<Vec<Vec3>> = points
        .iter()
        .enumerate()
        .map(|(i, centre)| {
            let side = tangent(i).cross(normal).normalize_or(Vec3::Z);
            (0..sides)
                .map(|k| {
                    let a = std::f32::consts::TAU * k as f32 / sides as f32;
                    *centre + (normal * a.cos() + side * a.sin()) * radius
                })
                .collect()
        })
        .collect();
    mesh.loft(&rings, true, Inside::Axis);
}

/// A joint turning about `axis` through `origin`, in aircraft axes: the controls
/// are modelled in place, so their part-local frame is the aircraft's.
pub(crate) const fn turn(
    channel: &'static str,
    origin: Vec3,
    axis: Vec3,
    per_unit: f32,
    rest: f32,
) -> P38ControlJoint {
    P38ControlJoint {
        channel,
        origin_m: [origin.x, origin.y, origin.z],
        axis: [axis.x, axis.y, axis.z],
        per_unit,
        rest,
        slides: false,
    }
}

/// A moving control part of one material on `joints`, outermost first.
pub(crate) fn control(
    path: &str,
    material: P38Material,
    mesh: MeshBuilder,
    joints: &[P38ControlJoint],
) -> P38MeshPrim {
    let mut prim = fixed(path, P38PartRole::CockpitControl, material, mesh);
    prim.control_joints = joints.to_vec();
    prim
}

pub(crate) fn cockpit_control_prims() -> Vec<P38MeshPrim> {
    let mut prims = column::prims();
    prims.extend(map_light::prims());
    prims.extend(left_console::prims());
    prims.extend(right_side::prims());
    prims.extend(floor::prims());
    prims
}

#[cfg(test)]
mod tests;
