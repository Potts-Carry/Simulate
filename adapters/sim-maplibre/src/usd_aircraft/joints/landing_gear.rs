//! How the wheels, forks and springs of a landing gear move.

use glam::{DMat4, DVec3};
use sim_core::AirframeArticulation;

use super::nose_links;
use crate::usd_aircraft::{PartRole, UsdMeshPart, controls, suspension};

/// A main leg's spring, carried by its joints where it has any.
pub(super) fn spring(part: &UsdMeshPart, comp: f64, art: &AirframeArticulation) -> DMat4 {
    let leg = spring_leg(part, comp);
    if part.control_joints.is_empty() {
        leg
    } else {
        controls::control_matrix(&part.control_joints, art) * leg
    }
}

/// The nose wheel and its fork: extension, stroke, steering and spin.
pub(super) fn nose(
    part: &UsdMeshPart,
    art: &AirframeArticulation,
    comp_nose: f64,
    spin_nose: f64,
) -> DMat4 {
    let spin = if part.role == PartRole::NoseWheel {
        spin_nose
    } else {
        0.0
    };
    let comp_nose = suspension::nose_stroke(part, comp_nose);
    let turned = DMat4::from_rotation_z(-art.nosewheel_steer_rad)
        * DMat4::from_rotation_x(-spin)
        * nose_links::delta(&part.prim_path, comp_nose, art.nosewheel_steer_rad);
    if !part.control_joints.is_empty() {
        return controls::control_matrix(&part.control_joints, art)
            * DMat4::from_translation(DVec3::Z * comp_nose)
            * turned;
    }
    let retract = (1.0 - art.gear_leg_pos(0).clamp(0.0, 1.0)).max(0.0);
    DMat4::from_translation(DVec3::new(0.0, -retract * 0.72, comp_nose + retract * 1.16))
        * DMat4::from_rotation_x(-retract * 1.35)
        * turned
}

/// A main wheel and its brake: extension, stroke and spin.
pub(super) fn main(
    part: &UsdMeshPart,
    art: &AirframeArticulation,
    [comp_left, comp_right]: [f64; 2],
    [spin_left, spin_right]: [f64; 2],
) -> DMat4 {
    let (leg, comp, spin) = match part.role {
        PartRole::WheelLeft => (1, comp_left, spin_left),
        PartRole::WheelRight => (2, comp_right, spin_right),
        PartRole::BrakeLeft => (1, comp_left, 0.0),
        _ => (2, comp_right, 0.0),
    };
    let lift = suspension::main_lift(part, comp);
    if !part.control_joints.is_empty() {
        return controls::control_matrix(&part.control_joints, art)
            * DMat4::from_translation(lift)
            * DMat4::from_rotation_x(-spin);
    }
    let retract = (1.0 - art.gear_leg_pos(leg).clamp(0.0, 1.0)).max(0.0);
    let t = lift + DVec3::new(0.0, -retract * 0.78, retract * 1.22);
    DMat4::from_translation(t) * DMat4::from_rotation_x(-retract * 1.35 - spin)
}

/// A rigid approximation to the deflected spring chord. Its origin follows
/// the axle. The inboard end slides into the sill as the leg levels out.
fn spring_leg(part: &UsdMeshPart, travel: f64) -> DMat4 {
    if travel.abs() < 1e-8 {
        return DMat4::IDENTITY;
    }
    if let Some(delta) = suspension::spring(part, travel) {
        return delta;
    }
    // On a spring the signed Y hinge vector is scaled by the lever arm.
    // This keeps the cuff, fasteners and hose in the same axle frame. Older
    // single-piece legs supply their own span through their local extent.
    let span = part.custom_hinge_axis.map_or_else(
        || {
            part.vertices
                .iter()
                .map(|v| {
                    let [x, _, _] = v.position;
                    f64::from(x)
                })
                .fold(0.0_f64, |a, b| if a.abs() > b.abs() { a } else { b })
        },
        |axis| axis.y,
    );
    let angle = if span.abs() > 1e-6 {
        (travel / span).atan()
    } else {
        0.0
    };
    DMat4::from_translation(DVec3::Z * travel) * DMat4::from_rotation_y(angle)
}
