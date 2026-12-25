//! A crew that runs a checklist by itself, through the controls of the cockpit alone.
//!
//! It sees what a person sees, a [`CockpitView`], and does what a hand does, one
//! [`CrewAction`] after the other. It has no other way into the aircraft: it can neither
//! write a signal nor change the state of a system, so what it brings about a person could
//! have brought about as well.

mod plan;

use std::collections::BTreeSet;

use sim_aircraft_systems::{
    Checklist, Cockpit, Control, ControlId, Item, Refused, Standing, Travel,
};
use sim_core::{ControlWork, CrewAction, SimInstant, TickSpan};

use crate::view::CockpitView;
use plan::{Goal, Plan};

/// What the crew does after an item it could not do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AfterFailure {
    /// It stops, as a crew does that finds a checklist does not go on.
    #[default]
    Stop,
    /// It goes on with the next item.
    GoOn,
}

/// Why an item was not done.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotDone {
    /// The crew has to say something, and was not told that it may.
    #[error("the crew was not told that it may say `{name}`")]
    NotSaid {
        /// What it would have had to say.
        name: String,
    },
    /// A control refused the hand.
    #[error("the control {control} was not moved: {refused}")]
    Refused {
        /// The control.
        control: String,
        /// Why.
        refused: Refused,
    },
    /// The hand moved a control and the cockpit never showed that it had moved.
    #[error("the control {control} did not move in the time there was")]
    DidNotMove {
        /// The control.
        control: String,
    },
    /// A control the crew had put where it belongs went back by itself, as a breaker does
    /// that trips again. The crew does not put it there twice.
    #[error("the control {control} did not stay where it was put")]
    WentBack {
        /// The control.
        control: String,
    },
    /// Everything the crew could do was done, and what the item asks did not come about.
    #[error("not so in the time there was: {asks}")]
    TimeUp {
        /// What was still asked.
        asks: String,
    },
    /// The crew cannot tell what to do for the item, and what it asks did not come about
    /// by itself.
    #[error("no control is known that brings it about, and it did not come by itself: {asks}")]
    NoWay {
        /// What was still asked.
        asks: String,
    },
}

/// What became of an item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// It was so already when its turn came, and the crew did nothing.
    AlreadySo {
        /// When its turn came.
        at: SimInstant,
    },
    /// It was done.
    Done {
        /// When its condition held.
        at: SimInstant,
    },
    /// It was not done.
    NotDone {
        /// When the crew gave up.
        at: SimInstant,
        /// Why.
        why: NotDone,
    },
    /// The crew had stopped before.
    NotReached,
}

/// What became of one item of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemReport {
    /// The number of the item, counted from zero.
    pub item: usize,
    /// What is called out for it.
    pub call: String,
    /// What became of it.
    pub outcome: Outcome,
}

/// The item the crew is at.
#[derive(Debug, Clone)]
struct Turn {
    began: SimInstant,
    /// The controls the crew has worked for it.
    worked: BTreeSet<ControlId>,
    /// The controls that have been where the item wants them.
    reached: BTreeSet<ControlId>,
    /// What the hand did last, with how the control stood before. It is not done again
    /// until the control stands otherwise.
    asked: Option<(ControlId, ControlWork, Standing)>,
}

impl Turn {
    fn new(began: SimInstant) -> Self {
        Self {
            began,
            worked: BTreeSet::new(),
            reached: BTreeSet::new(),
            asked: None,
        }
    }
}

/// What a step for the present item comes to.
enum Next {
    /// The hand does this.
    Work(ControlId, ControlWork),
    /// There is nothing to do but to look again.
    Wait,
    /// The item cannot be done.
    Fail(NotDone),
}

/// A crew at one checklist.
///
/// Its owner calls [`step`](Self::step) once in every step of the flight, or in every frame,
/// submits what it returns to the aircraft, and asks [`report`](Self::report) when it
/// [`is_finished`](Self::is_finished).
///
/// For each item in turn the crew works out where controls have to stand for the item's
/// condition to hold: the detent or the mark the condition names, a value between the bounds
/// it gives. Where the condition is about a signal, it takes the control the item points at,
/// and puts it at the place the item's answer names or, if it is one that is only held, holds
/// it. It opens a guard that is in the way, goes from detent to detent, holds what springs
/// back until the condition holds, and then lets go. A cover it opened stays open, because
/// some put their switch back when they shut.
#[derive(Debug, Clone)]
pub struct AutomaticCrew {
    list: Checklist,
    /// What it may say, by name.
    says: BTreeSet<String>,
    patience: TickSpan,
    after_failure: AfterFailure,
    reports: Vec<ItemReport>,
    turn: Option<Turn>,
    /// Controls just let go, until they are seen to have sprung back, and since when.
    letting_go: Option<(SimInstant, BTreeSet<ControlId>)>,
    stopped: bool,
}

impl AutomaticCrew {
    /// A crew that will run `list`, waits for each item `patience` long, and says of itself
    /// nothing.
    #[must_use]
    pub fn new(list: Checklist, patience: TickSpan) -> Self {
        Self {
            list,
            says: BTreeSet::new(),
            patience,
            after_failure: AfterFailure::default(),
            reports: Vec::new(),
            turn: None,
            letting_go: None,
            stopped: false,
        }
    }

    /// The same crew, which may say each of `names` when an item asks for it.
    #[must_use]
    pub fn saying<'n>(mut self, names: impl IntoIterator<Item = &'n str>) -> Self {
        self.says.extend(names.into_iter().map(str::to_owned));
        self
    }

    /// The same crew, which does `after` an item it could not do.
    #[must_use]
    pub fn after_failure(mut self, after: AfterFailure) -> Self {
        self.after_failure = after;
        self
    }

    /// The list it runs.
    #[must_use]
    pub fn list(&self) -> &Checklist {
        &self.list
    }

    /// The number of the item it is at; none when it is finished.
    #[must_use]
    pub fn present(&self) -> Option<usize> {
        let next = self.reports.len();
        (!self.stopped && next < self.list.items.len()).then_some(next)
    }

    /// There is nothing left to do: every item has a report, and no control is held.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.present().is_none() && self.letting_go.is_none()
    }

    /// What became of the items: one report for each the crew is through with and, once it
    /// has stopped, one for each it did not come to.
    #[must_use]
    pub fn report(&self) -> &[ItemReport] {
        &self.reports
    }

    /// Whether every item is done.
    #[must_use]
    pub fn did_all(&self) -> bool {
        self.reports.len() == self.list.items.len()
            && self.reports.iter().all(|report| {
                matches!(
                    report.outcome,
                    Outcome::Done { .. } | Outcome::AlreadySo { .. }
                )
            })
    }

    /// Looks at the cockpit at `now` and returns what the hands do next, to be submitted in
    /// this order.
    pub fn step(&mut self, view: &CockpitView<'_>, now: SimInstant) -> Vec<CrewAction> {
        if self.still_letting_go(view, now) {
            return Vec::new();
        }
        while let Some(at) = self.present() {
            let Some(item) = self.list.items.get(at) else {
                break;
            };
            let turn = self.turn.get_or_insert_with(|| Turn::new(now));
            if view.holds(&item.done_when, &self.says) {
                let outcome = if turn.worked.is_empty() {
                    Outcome::AlreadySo { at: now }
                } else {
                    Outcome::Done { at: now }
                };
                let let_go = self.through_with(at, outcome, view.cockpit, now);
                if let_go.is_empty() {
                    continue;
                }
                return let_go;
            }
            match next(view, item, &self.says, turn, now, self.patience) {
                Next::Wait => return Vec::new(),
                Next::Work(id, work) => {
                    if let Some(standing) = view.positions.standing(id) {
                        turn.asked = Some((id, work, standing));
                    }
                    turn.worked.insert(id);
                    return vec![action(id, work)];
                }
                Next::Fail(why) => {
                    let let_go =
                        self.through_with(at, Outcome::NotDone { at: now, why }, view.cockpit, now);
                    if self.after_failure == AfterFailure::Stop {
                        self.stop();
                    }
                    if self.stopped || !let_go.is_empty() {
                        return let_go;
                    }
                }
            }
        }
        Vec::new()
    }

    /// Whether a control that was let go is still seen held. The crew waits for it, so that
    /// the next item does not take the old press for its own; but not without end.
    fn still_letting_go(&mut self, view: &CockpitView<'_>, now: SimInstant) -> bool {
        let Some((since, controls)) = &self.letting_go else {
            return false;
        };
        let held = controls.iter().any(|id| {
            view.control(*id).is_some_and(|(control, standing)| {
                control.is_held(standing.at) || (springs_shut(control) && standing.guard_open)
            })
        });
        let waits = held && now.duration_since(*since) < self.patience;
        if !waits {
            self.letting_go = None;
        }
        waits
    }

    /// Reports the present item, and takes the hands off what they worked for it.
    fn through_with(
        &mut self,
        item: usize,
        outcome: Outcome,
        cockpit: &Cockpit,
        now: SimInstant,
    ) -> Vec<CrewAction> {
        let call = self.list.items.get(item).map(|item| item.call.clone());
        self.reports.push(ItemReport {
            item,
            call: call.unwrap_or_default(),
            outcome,
        });
        let worked = self.turn.take().map(|turn| turn.worked).unwrap_or_default();
        let loose: BTreeSet<ControlId> = worked
            .into_iter()
            .filter(|id| cockpit.control(*id).is_some_and(has_a_spring))
            .collect();
        let actions = loose
            .iter()
            .map(|id| action(*id, ControlWork::Release))
            .collect();
        if !loose.is_empty() {
            self.letting_go = Some((now, loose));
        }
        actions
    }

    fn stop(&mut self) {
        self.stopped = true;
        let from = self.reports.len();
        for (item, left) in self.list.items.iter().enumerate().skip(from) {
            self.reports.push(ItemReport {
                item,
                call: left.call.clone(),
                outcome: Outcome::NotReached,
            });
        }
    }
}

/// What a hand does with the control at `id`.
fn action(id: ControlId, work: ControlWork) -> CrewAction {
    CrewAction::WorkControl {
        panel_id: id.panel,
        control_id: id.control,
        work,
    }
}

fn springs_shut(control: &Control) -> bool {
    control.guard.is_some_and(|guard| guard.kind.springs_shut())
}

/// Whether the control does something when it is let go.
fn has_a_spring(control: &Control) -> bool {
    let springs_back = match &control.travel {
        Travel::Detents { places, .. } => places.iter().any(|place| place.springs_back),
        Travel::Range { .. } | Travel::Endless | Travel::Fixed => false,
    };
    springs_back || springs_shut(control)
}

fn name_of(cockpit: &Cockpit, id: ControlId) -> String {
    let control = cockpit.control(id);
    control
        .map(|control| control.id.clone())
        .unwrap_or_default()
}

/// What the crew does next for `item`, whose condition does not hold.
fn next(
    view: &CockpitView<'_>,
    item: &Item,
    says: &BTreeSet<String>,
    turn: &mut Turn,
    now: SimInstant,
    patience: TickSpan,
) -> Next {
    let plan = match plan::for_item(view, item, says) {
        Ok(plan) => plan,
        Err(why) => return Next::Fail(why),
    };
    // What the goals want is remembered before anything is judged, so that a control that
    // has been there and is not now is known to have gone back.
    for goal in &plan.goals {
        if goal.is_reached(view) {
            turn.reached.insert(goal.control);
        }
    }
    let open = plan.goals.iter().find(|goal| !goal.is_reached(view));
    if let Some(goal) = open
        && turn.reached.contains(&goal.control)
    {
        return Next::Fail(NotDone::WentBack {
            control: name_of(view.cockpit, goal.control),
        });
    }
    if now.duration_since(turn.began) >= patience {
        return Next::Fail(too_late(view, item, says, turn, &plan, open));
    }
    match open {
        Some(goal) => toward(view, goal, turn),
        None => Next::Wait,
    }
}

/// Why nothing came of the item in the time there was.
fn too_late(
    view: &CockpitView<'_>,
    item: &Item,
    says: &BTreeSet<String>,
    turn: &Turn,
    plan: &Plan,
    open: Option<&Goal>,
) -> NotDone {
    if let Some(goal) = open
        && turn.asked.is_some_and(|(id, ..)| id == goal.control)
    {
        return NotDone::DidNotMove {
            control: name_of(view.cockpit, goal.control),
        };
    }
    let asks = plan::still_asked(view, &item.done_when, says);
    if plan.goals.is_empty() {
        NotDone::NoWay { asks }
    } else {
        NotDone::TimeUp { asks }
    }
}

/// One thing the hand does to bring a control nearer to its goal: the next detent, or
/// first the guard that keeps it from there.
fn toward(view: &CockpitView<'_>, goal: &Goal, turn: &Turn) -> Next {
    let id = goal.control;
    let (Some(standing), Some(work)) = (view.positions.standing(id), goal.next_work(view)) else {
        return Next::Wait;
    };
    // The cockpit's own rules say what it will refuse, on a copy of the positions.
    let mut tried = view.positions.clone();
    let work = match view.cockpit.work(&mut tried, id, work) {
        Ok(()) => work,
        Err(Refused::GuardShut) => ControlWork::Guard { open: true },
        Err(refused) => {
            return Next::Fail(NotDone::Refused {
                control: name_of(view.cockpit, id),
                refused,
            });
        }
    };
    if turn.asked == Some((id, work, standing)) {
        Next::Wait
    } else {
        Next::Work(id, work)
    }
}

#[cfg(test)]
mod tests;
