//! Which parts of a retracting gear stand in their bay, leg by leg.

use sim_core::AirframeArticulation;

use super::{ControlChannel, PartRole, UsdMeshPart};

/// The leg `part` moves with: by its channel, else by its role.
fn part_gear_leg(part: &UsdMeshPart) -> Option<usize> {
    if let Some(leg) = part
        .control_joints
        .iter()
        .find_map(|joint| match joint.channel {
            ControlChannel::GearLegPosition(leg) => Some(leg),
            _ => None,
        })
    {
        return Some(leg);
    }
    match part.role {
        PartRole::NoseWheel | PartRole::NoseFork => Some(0),
        PartRole::SpringLeft | PartRole::WheelLeft | PartRole::BrakeLeft => Some(1),
        PartRole::SpringRight | PartRole::WheelRight | PartRole::BrakeRight => Some(2),
        _ => None,
    }
}

/// Whether `part` belongs to a gear leg that is up, and so is not drawn.
pub(super) fn gear_part_stowed(part: &UsdMeshPart, articulation: &AirframeArticulation) -> bool {
    if !is_retracting_gear(part.role) {
        return false;
    }
    let pos = if let Some(leg) = part_gear_leg(part) {
        articulation.gear_leg_pos(leg)
    } else if let Some([nose, left, right]) = articulation.gear_leg_pos_norm {
        nose.max(left).max(right)
    } else {
        articulation.gear_pos_norm
    };
    pos < 0.03
}

const fn is_retracting_gear(role: PartRole) -> bool {
    matches!(
        role,
        PartRole::GearStruts
            | PartRole::SpringLeft
            | PartRole::SpringRight
            | PartRole::NoseWheel
            | PartRole::NoseFork
            | PartRole::BrakeLeft
            | PartRole::BrakeRight
            | PartRole::WheelLeft
            | PartRole::WheelRight
            | PartRole::LandingLight
    )
}
