//! The same part-local control contract used by the procedural aircraft's USD export.

use glam::DVec3;
use openusd::{gf, tf::Token, usd::Prim};

use super::PartRole;
use crate::MapAdapterError;
use crate::usd_aircraft::{ControlChannel, ControlJoint};

/// A control has an ordered chain of slide or hinge axes. Read contiguous
/// numbered attributes only on parts that actually support these joints.
pub(super) fn joints(prim: &Prim, role: PartRole) -> Result<Vec<ControlJoint>, MapAdapterError> {
    if !matches!(
        role,
        PartRole::CockpitControl
            | PartRole::CabinGlass
            | PartRole::CabinExterior
            | PartRole::CabinInterior
            | PartRole::WingHardware
            | PartRole::DisplaySurface
            | PartRole::GearStruts
            | PartRole::AileronLeft
            | PartRole::AileronRight
            | PartRole::Elevator
            | PartRole::Rudder
            | PartRole::FlapLeft
            | PartRole::FlapRight
            | PartRole::SpringLeft
            | PartRole::SpringRight
            | PartRole::NoseWheel
            | PartRole::NoseFork
            | PartRole::WheelLeft
            | PartRole::WheelRight
            | PartRole::BrakeLeft
            | PartRole::BrakeRight
    ) {
        return Ok(Vec::new());
    }
    let mut joints = Vec::new();
    for index in 0_usize.. {
        let attr = |name| prim.attribute(format!("sim:control{index}:{name}"));
        let invalid = || MapAdapterError::OpenUsd {
            detail: format!(
                "invalid or incomplete sim:control{index} on {}",
                prim.path()
            ),
        };
        let Some(token) = attr("channel").get::<Token>().map_err(|_| invalid())? else {
            break;
        };
        let vector = |name| {
            let v = attr(name).get::<gf::Vec3d>().ok().flatten()?;
            let v = DVec3::new(v.x, v.y, v.z);
            v.is_finite().then_some(v)
        };
        let scalar = |name| {
            attr(name)
                .get::<f64>()
                .ok()
                .flatten()
                .filter(|v| v.is_finite())
        };
        joints.push(ControlJoint {
            channel: ControlChannel::from_token(token.as_str()).ok_or_else(invalid)?,
            origin: vector("origin").ok_or_else(invalid)?,
            axis: vector("axis")
                .and_then(DVec3::try_normalize)
                .ok_or_else(invalid)?,
            per_unit: scalar("perUnit").ok_or_else(invalid)?,
            rest: scalar("rest").ok_or_else(invalid)?,
            slides: attr("slides")
                .get::<bool>()
                .ok()
                .flatten()
                .ok_or_else(invalid)?,
        });
    }
    Ok(joints)
}
