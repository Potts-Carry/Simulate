//! Formatting a concise hover or active sign for a cockpit control under the pointer.

use sim_aircraft_systems::{Cockpit, ControlId, Place, Positions, Travel};

use crate::pick::HitTarget;

fn format_range_value(value: f64, span: f64) -> String {
    let span = span.abs();
    if span >= 10.0 {
        format!("{value:.0}")
    } else if span >= 1.0 {
        format!("{value:.1}")
    } else {
        format!("{value:.2}")
    }
}

/// Formats a short sign showing `control`'s inventory label and where it currently stands
/// (or its guard state when `target` is [`HitTarget::Guard`]).
///
/// Returns `None` if `control` is missing from `cockpit` or `positions`.
#[must_use]
pub fn control_sign(
    cockpit: &Cockpit,
    positions: &Positions,
    control: ControlId,
    target: HitTarget,
) -> Option<String> {
    let ctrl = cockpit.control(control)?;
    let standing = positions.standing(control)?;
    if target == HitTarget::Guard {
        let state = if standing.guard_open { "OPEN" } else { "SHUT" };
        return Some(format!("{} GUARD - {state}", ctrl.label));
    }
    let place = match (&ctrl.travel, standing.at) {
        (Travel::Detents { places, .. }, Place::Detent(now)) => places
            .get(usize::from(now))
            .map(|det| det.name.clone())
            .unwrap_or_default(),
        (
            Travel::Range {
                least, most, unit, ..
            },
            Place::At(val),
        ) => {
            let formatted = format_range_value(val, most - least);
            if unit.is_empty() {
                formatted
            } else {
                format!("{formatted} {unit}")
            }
        }
        _ => String::new(),
    };
    let mut text = if place.is_empty() {
        ctrl.label.clone()
    } else {
        format!("{} - {place}", ctrl.label)
    };
    if ctrl.guard.is_some() && !standing.guard_open {
        text.push_str(" [GUARDED]");
    }
    Some(text)
}
