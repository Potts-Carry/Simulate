//! The entries of a manifest that depend on what is fitted: controls that only some
//! avionics bring or that are on a panel of some aircraft alone, and knobs that push a button.

use sim_aircraft_systems::{Cockpit, Control, ControlId, Travel};

use crate::error::Cockpit3dError;
use crate::schema::ControlSpec;

/// Takes the entries of avionics' controls that `cockpit` does not have, and those on a panel
/// it does not have, out of `specs`, and returns their names. What such a control carries is
/// mounted on whatever carries that one. Any other entry stays, to be refused when it names
/// nothing.
pub(super) fn leave_out_missing(specs: &mut Vec<ControlSpec>, cockpit: &Cockpit) -> Vec<String> {
    let stays = |spec: &ControlSpec| {
        let named = |panel: &String| cockpit.panels.iter().any(|fitted| fitted.id == *panel);
        spec.panel.as_ref().is_none_or(named)
            && (!spec.avionics || cockpit.find(&spec.id).is_some())
    };
    let (fitted, missing): (Vec<_>, Vec<_>) = std::mem::take(specs).into_iter().partition(stays);
    *specs = fitted;
    for spec in specs {
        spec.carried_by = carried_without(&missing, &spec.carried_by);
    }
    missing.into_iter().map(|spec| spec.id).collect()
}

/// The names in `carried_by`, with what carries it in place of each control that is `missing`.
fn carried_without(missing: &[ControlSpec], carried_by: &[String]) -> Vec<String> {
    let mut open: Vec<&String> = carried_by.iter().rev().collect();
    let mut seen: Vec<&String> = Vec::new();
    let mut carriers = Vec::new();
    while let Some(name) = open.pop() {
        if seen.contains(&name) {
            continue;
        }
        seen.push(name);
        match missing.iter().find(|spec| spec.id == *name) {
            Some(spec) => open.extend(spec.carried_by.iter().rev()),
            None => carriers.push(name.clone()),
        }
    }
    carriers
}

/// The button that a click on the knob `inv` of `spec` pushes. That of a knob of avionics may
/// be missing, as the knob itself may.
pub(super) fn push_of(
    spec: &ControlSpec,
    inv: &Control,
    cockpit: &Cockpit,
) -> Result<Option<ControlId>, Cockpit3dError> {
    let Some(push) = &spec.push else {
        return Ok(None);
    };
    let refused = |detail| Cockpit3dError::InvalidPush {
        control: spec.id.clone(),
        push: push.clone(),
        detail,
    };
    if !matches!(inv.travel, Travel::Endless) {
        return Err(refused("only a knob without ends is clicked to push"));
    }
    let Some(id) = cockpit.find(push) else {
        return if spec.avionics {
            Ok(None)
        } else {
            Err(refused("the inventory does not have it"))
        };
    };
    let springs = cockpit.control(id).is_some_and(|button| {
        button.guard.is_none()
            && matches!(&button.travel, Travel::Detents { places, .. }
                if places.iter().any(|place| place.springs_back))
    });
    if springs {
        Ok(Some(id))
    } else {
        Err(refused("it is no button that springs back, or has a guard"))
    }
}
