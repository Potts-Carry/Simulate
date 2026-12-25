//! Press classification and click-target resolution for pointer gestures.

use sim_aircraft_systems::{Control, ControlId, ControlKind, Place, Travel};
use sim_core::{ControlWork, CrewAction};

use super::steps::{CockpitWork, click_side_up, pushed, step_detent_one, work_all};
use crate::geometry::CockpitScene;
use crate::pick::PickDetail;
use crate::pose::PoseBuffer;

pub(super) struct PressOutcome {
    pub(super) is_guard: bool,
    pub(super) button_press: bool,
    pub(super) momentary_press: bool,
    pub(super) toggled_guard_open: bool,
}

pub(super) fn anchor_of(place: Place) -> (u8, f64) {
    match place {
        Place::Detent(d) => (d, f64::from(d)),
        Place::At(v) => (0, v),
        Place::Turned(steps) => (0, f64::from(steps)),
        Place::Fixed => (0, 0.0),
    }
}

pub(super) fn detent_click_target(
    ctrl: &Control,
    scene: &CockpitScene,
    detail: &PickDetail,
    now_detent: u8,
    poses: &PoseBuffer,
) -> Option<u8> {
    let Travel::Detents { places, .. } = &ctrl.travel else {
        return None;
    };
    if ctrl.kind == ControlKind::Breaker && places.len() == 2 {
        return Some(u8::from(now_detent == 0));
    }
    if let Some(up) = click_side_up(scene, detail, now_detent, poses) {
        return step_detent_one(ctrl, now_detent, up);
    }
    if places.len() == 2 && !places.iter().any(|p| p.springs_back) {
        return Some(u8::from(now_detent == 0));
    }
    None
}

pub(super) fn apply_guard_press(
    id: ControlId,
    ctrl: &Control,
    inv: &mut CockpitWork<'_>,
    out: &mut Vec<CrewAction>,
) -> PressOutcome {
    let mut toggled_guard_open = false;
    if let Some(guard) = &ctrl.guard
        && guard.kind.springs_shut()
        && let Some(standing) = inv.ahead.standing(id)
        && !standing.guard_open
        && work_all(&id, inv, [ControlWork::Guard { open: true }], out)
    {
        toggled_guard_open = true;
    }
    PressOutcome {
        is_guard: true,
        button_press: false,
        momentary_press: false,
        toggled_guard_open,
    }
}

pub(super) fn apply_control_press(
    ctrl: &Control,
    scene: &CockpitScene,
    detail: &PickDetail,
    poses: &PoseBuffer,
    inv: &mut CockpitWork<'_>,
    out: &mut Vec<CrewAction>,
) -> PressOutcome {
    let id = detail.hit.control;
    let mut outcome = PressOutcome {
        is_guard: false,
        button_press: false,
        momentary_press: false,
        toggled_guard_open: false,
    };
    let Some(Place::Detent(start_detent)) = inv.ahead.standing(id).map(|s| s.at) else {
        return outcome;
    };
    let Travel::Detents { places, .. } = &ctrl.travel else {
        return outcome;
    };
    if ctrl.kind == ControlKind::Button {
        let det = pushed(ctrl, start_detent);
        outcome.button_press = true;
        if work_all(&id, inv, [ControlWork::ToDetent(det)], out) {
            outcome.momentary_press = places.get(usize::from(det)).is_some_and(|p| p.springs_back);
        }
        return outcome;
    }
    let momentary_target = if places.len() == 2 {
        places
            .iter()
            .position(|p| p.springs_back)
            .and_then(|pos| u8::try_from(pos).ok())
    } else {
        click_side_up(scene, detail, start_detent, poses)
            .and_then(|up| step_detent_one(ctrl, start_detent, up))
            .filter(|&next| {
                places
                    .get(usize::from(next))
                    .is_some_and(|p| p.springs_back)
            })
    };
    if let Some(det) = momentary_target
        && work_all(&id, inv, [ControlWork::ToDetent(det)], out)
    {
        outcome.momentary_press = true;
    }
    outcome
}
