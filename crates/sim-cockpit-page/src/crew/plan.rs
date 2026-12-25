//! Where controls have to stand for an item to be done.

use std::collections::BTreeSet;

use sim_aircraft_systems::{Condition, ControlId, Item, Mark, Place, Travel};
use sim_core::ControlWork;

use super::NotDone;
use crate::view::CockpitView;

/// Where on its travel a control is to stand.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Aim {
    /// At the detent, or the mark of a range, of this number.
    Numbered(u8),
    /// At this value of its range.
    Value(f64),
}

/// One control and where it is to stand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Goal {
    pub(super) control: ControlId,
    aim: Aim,
}

/// What the crew has to do for a condition.
#[derive(Debug, Clone, Default)]
pub(super) struct Plan {
    /// The controls to work, in order.
    pub(super) goals: Vec<Goal>,
    /// Something of the condition is not the crew's to bring about: it has to come.
    waits: bool,
}

impl Plan {
    fn waiting() -> Self {
        Self {
            goals: Vec::new(),
            waits: true,
        }
    }

    fn to(control: ControlId, aim: Aim) -> Self {
        Self {
            goals: vec![Goal { control, aim }],
            waits: false,
        }
    }
}

impl Goal {
    /// Whether the control stands there.
    pub(super) fn is_reached(&self, view: &CockpitView<'_>) -> bool {
        let Some((control, standing)) = view.control(self.control) else {
            return false;
        };
        match (self.aim, standing.at) {
            (Aim::Numbered(place), Place::Detent(now)) => now == place,
            (Aim::Numbered(place), Place::At(value)) => match &control.travel {
                Travel::Range { marks, .. } => marks
                    .get(usize::from(place))
                    .is_some_and(|mark| (value - mark.at).abs() <= mark.catch),
                Travel::Detents { .. } | Travel::Endless | Travel::Fixed => false,
            },
            (Aim::Value(aim), Place::At(value)) => aim == value,
            _ => false,
        }
    }

    /// The next move toward it: a control with detents goes from one to the next, one with
    /// a range goes there at once.
    pub(super) fn next_work(&self, view: &CockpitView<'_>) -> Option<ControlWork> {
        let (_, standing) = view.control(self.control)?;
        Some(match (self.aim, standing.at) {
            (Aim::Numbered(place), Place::Detent(now)) if now < place => {
                ControlWork::ToDetent(now.saturating_add(1))
            }
            (Aim::Numbered(place), Place::Detent(now)) if now > place => {
                ControlWork::ToDetent(now.saturating_sub(1))
            }
            (Aim::Numbered(place), _) => ControlWork::ToDetent(place),
            (Aim::Value(value), _) => ControlWork::To(value),
        })
    }
}

/// The value between `least` and `most`, bounds of a condition, that a control with a range
/// is put to: a mark if there is one between them, and else the middle of what the range has
/// of them. `None` when the range has nothing of them.
fn value_within(
    (from, to): (f64, f64),
    marks: &[Mark],
    (least, most): (Option<f64>, Option<f64>),
) -> Option<f64> {
    let least = least.map_or(from, |least| least.max(from));
    let most = most.map_or(to, |most| most.min(to));
    if least > most {
        return None;
    }
    let mark = marks
        .iter()
        .map(|mark| mark.at)
        .find(|at| least <= *at && *at <= most);
    Some(mark.unwrap_or(least + (most - least) / 2.0))
}

fn for_control(view: &CockpitView<'_>, name: &str, place: &str) -> Plan {
    let found = view.cockpit.find(name).and_then(|id| {
        let place = view.cockpit.control(id)?.place_called(place)?;
        Some(Plan::to(id, Aim::Numbered(place)))
    });
    found.unwrap_or_else(Plan::waiting)
}

fn for_value(view: &CockpitView<'_>, name: &str, bounds: (Option<f64>, Option<f64>)) -> Plan {
    let found = view.cockpit.find(name).and_then(|id| {
        let Travel::Range {
            least, most, marks, ..
        } = &view.cockpit.control(id)?.travel
        else {
            return None;
        };
        let value = value_within((*least, *most), marks, bounds)?;
        Some(Plan::to(id, Aim::Value(value)))
    });
    found.unwrap_or_else(Plan::waiting)
}

fn for_condition(
    view: &CockpitView<'_>,
    condition: &Condition,
    says: &BTreeSet<String>,
) -> Result<Plan, NotDone> {
    match condition {
        // A control stays among the goals when it stands there already: it has to go on
        // standing there while the rest is done.
        Condition::Stands { control, at } => Ok(for_control(view, control, at)),
        met if view.holds(met, says) => Ok(Plan::default()),
        Condition::Within { name, least, most } => Ok(for_value(view, name, (*least, *most))),
        Condition::Is { .. } => Ok(Plan::waiting()),
        Condition::Said { name } => Err(NotDone::NotSaid { name: name.clone() }),
        Condition::All(parts) => {
            let mut whole = Plan::default();
            for part in parts {
                let part = for_condition(view, part, says)?;
                whole.goals.extend(part.goals);
                whole.waits |= part.waits;
            }
            Ok(whole)
        }
        Condition::Any(parts) => {
            // The first way the hands can go to its end; else the first they can go at
            // all; else the first there is, or why there is none.
            let mut ways = Vec::new();
            let mut none = None;
            for part in parts {
                match for_condition(view, part, says) {
                    Ok(way) => ways.push(way),
                    Err(why) => none = none.or(Some(why)),
                }
            }
            let best = ways
                .iter()
                .position(|way| !way.waits)
                .or_else(|| ways.iter().position(|way| !way.goals.is_empty()))
                .unwrap_or(0);
            match (ways.into_iter().nth(best), none) {
                (Some(way), _) => Ok(way),
                (None, Some(why)) => Err(why),
                (None, None) => Ok(Plan::waiting()),
            }
        }
    }
}

/// Where to put the control the item points at, when its condition is not about a control:
/// the place its answer names, or the one place that is only held.
fn by_the_answer(view: &CockpitView<'_>, item: &Item) -> Option<Goal> {
    let id = view.cockpit.find(item.control.as_deref()?)?;
    let names: Vec<(&str, bool)> = match &view.cockpit.control(id)?.travel {
        Travel::Fixed | Travel::Endless => return None,
        Travel::Detents { places, .. } => places
            .iter()
            .map(|place| (place.name.as_str(), place.springs_back))
            .collect(),
        Travel::Range { marks, .. } => marks
            .iter()
            .map(|mark| (mark.name.as_str(), false))
            .collect(),
    };
    let named = names
        .iter()
        .position(|(name, _)| name.eq_ignore_ascii_case(item.answer.trim()));
    let only_held = || {
        let mut held = names.iter().enumerate().filter(|(_, (_, held))| *held);
        match (held.next(), held.next()) {
            (Some((place, _)), None) => Some(place),
            _ => None,
        }
    };
    let place = u8::try_from(named.or_else(only_held)?).ok()?;
    Some(Goal {
        control: id,
        aim: Aim::Numbered(place),
    })
}

/// What the crew does for `item`.
pub(super) fn for_item(
    view: &CockpitView<'_>,
    item: &Item,
    says: &BTreeSet<String>,
) -> Result<Plan, NotDone> {
    let mut plan = for_condition(view, &item.done_when, says)?;
    if plan.waits
        && let Some(goal) = by_the_answer(view, item)
        && !plan.goals.iter().any(|known| known.control == goal.control)
    {
        plan.goals.push(goal);
    }
    Ok(plan)
}

/// What of `condition` does not hold, in words.
pub(super) fn still_asked(
    view: &CockpitView<'_>,
    condition: &Condition,
    says: &BTreeSet<String>,
) -> String {
    let leaves = condition.leaves().into_iter();
    let open: Vec<String> = leaves
        .filter(|leaf| !view.holds(leaf, says))
        .map(|leaf| match leaf {
            Condition::Stands { control, at } => format!("{control} at {at}"),
            Condition::Is { name, state } => format!("{name} {state}"),
            Condition::Said { name } => format!("`{name}` said"),
            Condition::Within { name, least, most } => match (least, most) {
                (Some(least), Some(most)) => format!("{name} from {least} to {most}"),
                (Some(least), None) => format!("{name} at least {least}"),
                (None, Some(most)) => format!("{name} at most {most}"),
                (None, None) => name.clone(),
            },
            Condition::All(_) | Condition::Any(_) => String::new(),
        })
        .collect();
    open.join(", ")
}
