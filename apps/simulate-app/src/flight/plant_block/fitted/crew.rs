//! What the crew does with the controls, so that nobody misses a short press.
//!
//! The systems look at the controls once in each of their steps, and installed avionics
//! read what the systems tell once in each of theirs. A control put at another detent
//! therefore stays there until a step of the systems has found it and, where there are
//! avionics, until they have read what that step told.

use sim_aircraft_systems::ControlId;
use sim_core::CrewAction;
use tracing::debug;

use super::Fitted;

/// The controls a hand has put at another detent that not everybody has seen there.
#[derive(Debug, Clone, Default)]
pub(super) struct Unseen {
    /// Those the systems have not stepped with.
    by_systems: Vec<ControlId>,
    /// Those the systems have stepped with, and the avionics have not read of.
    by_avionics: Vec<ControlId>,
}

impl Unseen {
    /// Whether `control` has to stay where it is.
    fn holds(&self, control: ControlId) -> bool {
        self.by_systems.contains(&control) || self.by_avionics.contains(&control)
    }

    fn put(&mut self, control: ControlId) {
        self.by_systems.push(control);
    }

    /// The systems have stepped. What they tell now is still to be read if there are
    /// `avionics`.
    pub(super) fn systems_stepped(&mut self, avionics: bool) {
        let seen = std::mem::take(&mut self.by_systems);
        if avionics {
            self.by_avionics.extend(seen);
        }
    }

    /// The avionics have read what the systems tell, or there are none any more.
    pub(super) fn avionics_read(&mut self) {
        self.by_avionics.clear();
    }
}

/// The control a hand works by `action`.
fn worked(action: &CrewAction) -> Option<ControlId> {
    match *action {
        CrewAction::WorkControl {
            panel_id,
            control_id,
            ..
        } => Some(ControlId {
            panel: panel_id,
            control: control_id,
        }),
        _ => None,
    }
}

impl Fitted {
    /// Carries out what the crew did up to this tick. What is done with a control that
    /// stands at a detent not everybody has seen yet waits until they have.
    pub(super) fn carry_out_due(&mut self) {
        let due = self.live.port.take_due(self.live.at);
        self.live
            .queued_preview
            .retain(|(at, _)| *at > self.live.at);
        if due.is_empty() && self.live.waiting.is_empty() {
            return;
        }
        let mut actions = std::mem::take(&mut self.live.waiting);
        actions.extend(due.into_iter().map(|stamped| stamped.action));
        for action in actions {
            let control = worked(&action);
            if control.is_some_and(|id| self.live.unseen.holds(id)) {
                self.live.waiting.push(action);
                continue;
            }
            let before = control.and_then(|id| self.live.positions.detent(id));
            match self.cockpit.carry_out(&mut self.live.positions, &action) {
                Ok(()) => {
                    let after = control.and_then(|id| self.live.positions.detent(id));
                    if let Some(id) = control
                        && before != after
                    {
                        self.live.unseen.put(id);
                    }
                }
                Err(refused) => debug!(
                    aircraft = %self.aircraft,
                    ?action,
                    %refused,
                    "the cockpit refused what the crew did"
                ),
            }
        }
    }
}
