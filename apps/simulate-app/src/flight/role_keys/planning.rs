//! Pure, graphics-free planning helpers for [`super::RoleDriver`].

use sim_aircraft_systems::{
    Cockpit, Control, ControlId, Detent, Keeps, Mark, Place, Positions, Refused, Role, Standing,
    Travel,
};
use sim_core::{ControlWork, CrewAction};

use super::{LegacyMissing, RoleOutcome, RoleTarget};

pub(super) fn target_name(target: RoleTarget) -> String {
    match target {
        RoleTarget::Exact(Role::ThrustLever(n)) => format!("ENGINE {} THRUST", n.saturating_add(1)),
        RoleTarget::Exact(Role::Starter(n)) => format!("ENGINE {} STARTER", n.saturating_add(1)),
        RoleTarget::Exact(Role::FuelCutoff(n)) => format!("ENGINE {} FUEL", n.saturating_add(1)),
        RoleTarget::Exact(Role::GearLever) => "LANDING GEAR".to_owned(),
        RoleTarget::Exact(Role::FlapLever) => "FLAPS".to_owned(),
        RoleTarget::Exact(Role::SpeedBrake) => "SPEED BRAKE".to_owned(),
        RoleTarget::Exact(Role::ParkingBrake) => "PARKING BRAKE".to_owned(),
        RoleTarget::Exact(Role::WheelBrake) => "WHEEL BRAKES".to_owned(),
        RoleTarget::Exact(Role::Pitch) => "PITCH".to_owned(),
        RoleTarget::Exact(Role::Roll) => "ROLL".to_owned(),
        RoleTarget::Exact(Role::Yaw) => "RUDDER".to_owned(),
        RoleTarget::Exact(Role::PitchTrim) => "PITCH TRIM".to_owned(),
        RoleTarget::Exact(Role::RollTrim) => "ROLL TRIM".to_owned(),
        RoleTarget::Exact(Role::YawTrim) => "YAW TRIM".to_owned(),
        RoleTarget::Exact(Role::LandingLight) => "LANDING LIGHT".to_owned(),
        RoleTarget::Exact(Role::PitotHeat) => "PITOT HEAT".to_owned(),
        RoleTarget::Exact(Role::AirframeDeice) => "AIRFRAME DE-ICE".to_owned(),
        RoleTarget::Exact(_) => "CONTROL".to_owned(),
        RoleTarget::AllThrustLevers => "THRUST LEVER".to_owned(),
        RoleTarget::AllStarters => "STARTER".to_owned(),
        RoleTarget::AllFuelCutoffs => "FUEL CUTOFF".to_owned(),
        RoleTarget::AllAntiIce => "ANTI-ICE".to_owned(),
    }
}

pub(super) const fn legacy_name(missing: LegacyMissing) -> &'static str {
    match missing {
        LegacyMissing::Magnetos => "MAGNETO",
        LegacyMissing::TypeSwitch => "TYPE SWITCH",
        LegacyMissing::CoolingFlaps => "COOLING FLAP",
        LegacyMissing::PropFeather => "PROPELLER FEATHER",
        LegacyMissing::CarbHeat => "CARB HEAT",
    }
}

/// Fallback fraction of a continuous range used when stepping a control with no marks.
const RANGE_STEP_FRACTION: f64 = 1.0 / 3.0;
/// Tolerance when comparing a range control against its rest position or mark.
const VALUE_EPS: f64 = 1e-6;

pub(super) fn matching(cockpit: &Cockpit, target: RoleTarget) -> Vec<(ControlId, &Control)> {
    cockpit
        .controls_with_role()
        .filter(|(_, _, role)| target.matches(*role))
        .map(|(id, ctrl, _)| (id, ctrl))
        .collect()
}

pub(super) fn work_action(id: ControlId, work: ControlWork) -> CrewAction {
    CrewAction::WorkControl {
        panel_id: id.panel,
        control_id: id.control,
        work,
    }
}

pub(super) fn guard_notice(ctrl: &Control) -> String {
    format!(
        "{} GUARDED - OPEN GUARD FIRST",
        ctrl.label.to_ascii_uppercase()
    )
}

pub(super) fn try_work(
    cockpit: &Cockpit,
    scratch: &mut Positions,
    id: ControlId,
    ctrl: &Control,
    work: ControlWork,
    out: &mut RoleOutcome,
) -> bool {
    match cockpit.work(scratch, id, work) {
        Ok(()) => {
            out.actions.push(work_action(id, work));
            true
        }
        Err(Refused::GuardShut) => {
            if out.notice.is_none() {
                out.notice = Some(guard_notice(ctrl));
            }
            false
        }
        Err(_) => false,
    }
}

pub(super) fn is_active(ctrl: &Control, standing: Standing) -> bool {
    match (&ctrl.travel, standing.at) {
        (Travel::Detents { rest, .. }, Place::Detent(now)) => now != *rest,
        (Travel::Range { .. }, Place::At(val)) => match ctrl.at_rest().at {
            Place::At(rest) => (val - rest).abs() > VALUE_EPS,
            _ => false,
        },
        _ => false,
    }
}

fn active_detent(places: &[Detent], rest: u8) -> Option<u8> {
    if rest == 0 {
        if places.get(1).is_some_and(|d| !d.springs_back) {
            return Some(1);
        }
    } else if places.first().is_some_and(|d| !d.springs_back) {
        return Some(0);
    }
    let idx = places
        .iter()
        .enumerate()
        .position(|(i, d)| u8::try_from(i).ok() != Some(rest) && !d.springs_back)
        .or_else(|| {
            places
                .iter()
                .enumerate()
                .position(|(i, _)| u8::try_from(i).ok() != Some(rest))
        })?;
    u8::try_from(idx).ok()
}

fn range_rest(least: f64, most: f64) -> f64 {
    0.0_f64.clamp(least, most)
}

fn active_range(least: f64, most: f64) -> f64 {
    let rest = range_rest(least, most);
    if (most - rest).abs() >= (rest - least).abs() {
        most
    } else {
        least
    }
}

pub(super) fn toggle_target(positions: &Positions, matched: &[(ControlId, &Control)]) -> bool {
    let mut unguarded = matched.iter().filter(|(id, ctrl)| {
        positions.standing(*id).is_some_and(|s| {
            !ctrl
                .guard
                .is_some_and(|g| !s.guard_open && matches!(g.keeps, Keeps::Every))
        })
    });
    if let Some(first) = unguarded.next() {
        let all_on = std::iter::once(first)
            .chain(unguarded)
            .all(|(id, ctrl)| positions.standing(*id).is_some_and(|s| is_active(ctrl, s)));
        return !all_on;
    }
    let all_on = matched
        .iter()
        .all(|(id, ctrl)| positions.standing(*id).is_some_and(|s| is_active(ctrl, s)));
    !all_on
}

pub(super) fn apply_active(
    cockpit: &Cockpit,
    scratch: &mut Positions,
    matched: &[(ControlId, &Control)],
    want: bool,
    out: &mut RoleOutcome,
) {
    for &(id, ctrl) in matched {
        let work = match &ctrl.travel {
            Travel::Fixed | Travel::Endless => continue,
            Travel::Detents { places, rest } => {
                let place = if want {
                    let Some(target) = active_detent(places, *rest) else {
                        continue;
                    };
                    target
                } else {
                    *rest
                };
                ControlWork::ToDetent(place)
            }
            Travel::Range { least, most, .. } => {
                let val = if want {
                    active_range(*least, *most)
                } else {
                    range_rest(*least, *most)
                };
                ControlWork::To(val)
            }
        };
        let _ = try_work(cockpit, scratch, id, ctrl, work, out);
    }
}

pub(super) fn apply_step(
    cockpit: &Cockpit,
    scratch: &mut Positions,
    matched: &[(ControlId, &Control)],
    delta: i8,
    out: &mut RoleOutcome,
) {
    if delta == 0 {
        return;
    }
    let up = delta > 0;
    for &(id, ctrl) in matched {
        let Some(standing) = scratch.standing(id) else {
            continue;
        };
        let work = match (&ctrl.travel, standing.at) {
            (Travel::Detents { places, .. }, Place::Detent(now)) => {
                let max_idx = u8::try_from(places.len().saturating_sub(1)).unwrap_or(0);
                let next = if up {
                    now.saturating_add(1).min(max_idx)
                } else {
                    now.saturating_sub(1)
                };
                if next == now {
                    continue;
                }
                ControlWork::ToDetent(next)
            }
            (
                Travel::Range {
                    least, most, marks, ..
                },
                Place::At(now),
            ) => {
                let next = step_range(now, *least, *most, marks, up);
                if (next - now).abs() <= VALUE_EPS {
                    continue;
                }
                ControlWork::To(next)
            }
            (Travel::Endless, _) => ControlWork::Turn(if up { 1 } else { -1 }),
            _ => continue,
        };
        let _ = try_work(cockpit, scratch, id, ctrl, work, out);
    }
}

fn step_range(now: f64, least: f64, most: f64, marks: &[Mark], up: bool) -> f64 {
    if !marks.is_empty() {
        let chosen = if up {
            marks
                .iter()
                .filter(|m| m.at > now + m.catch.max(VALUE_EPS))
                .map(|m| m.at)
                .fold(f64::INFINITY, f64::min)
        } else {
            marks
                .iter()
                .filter(|m| m.at < now - m.catch.max(VALUE_EPS))
                .map(|m| m.at)
                .fold(f64::NEG_INFINITY, f64::max)
        };
        if chosen.is_finite() {
            return chosen.clamp(least, most);
        }
        return now;
    }
    let step = (most - least) * RANGE_STEP_FRACTION;
    let next = if up { now + step } else { now - step };
    next.clamp(least, most)
}

pub(super) fn hold_work(ctrl: &Control) -> Option<ControlWork> {
    match &ctrl.travel {
        Travel::Fixed | Travel::Endless => None,
        Travel::Detents { places, rest } => {
            let spring = places
                .iter()
                .enumerate()
                .position(|(i, d)| d.springs_back && u8::try_from(i).ok() != Some(*rest))
                .and_then(|i| u8::try_from(i).ok());
            spring
                .or_else(|| active_detent(places, *rest))
                .map(ControlWork::ToDetent)
        }
        Travel::Range { most, .. } => Some(ControlWork::To(*most)),
    }
}

pub(super) fn release_work(ctrl: &Control, standing: Standing) -> ControlWork {
    match &ctrl.travel {
        Travel::Fixed | Travel::Endless => ControlWork::Release,
        Travel::Detents { places, rest } => {
            if ctrl.is_held(standing.at) || places.iter().any(|d| d.springs_back) {
                ControlWork::Release
            } else {
                ControlWork::ToDetent(*rest)
            }
        }
        Travel::Range { least, most, .. } => ControlWork::To(range_rest(*least, *most)),
    }
}

pub(super) fn axis_value(
    ctrl: &Control,
    standing: Standing,
    bipolar: bool,
    norm: f64,
) -> Option<f64> {
    let Travel::Range {
        least, most, marks, ..
    } = &ctrl.travel
    else {
        return None;
    };
    let (least, most) = (*least, *most);
    if bipolar {
        let rest = range_rest(least, most);
        let val = if norm < 0.0 {
            rest + norm * (rest - least)
        } else {
            rest + norm * (most - rest)
        };
        return Some(val.clamp(least, most));
    }
    let floor = if let (Some(guard), Place::At(now)) = (ctrl.guard, standing.at)
        && !standing.guard_open
        && let Keeps::Crossing(line) = guard.keeps
        && now >= line
    {
        let mark_floor = marks
            .iter()
            .filter(|m| m.at >= line)
            .map(|m| m.at)
            .fold(f64::INFINITY, f64::min);
        let base = if mark_floor.is_finite() {
            mark_floor
        } else {
            line
        };
        base.clamp(least, most)
    } else {
        least
    };
    Some((floor + norm * (most - floor)).clamp(least, most))
}
