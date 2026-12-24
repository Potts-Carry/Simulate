//! What the crew does with the controls of the open sheet by the fingers on them.

use sim_aircraft_systems::{Control, ControlId, Place, Positions, Refused, Standing};
use sim_core::{ControlWork, CrewAction, SimInstant};

use super::fingers::Grip;
use super::{CockpitPage, PageAnswer};
use crate::hands::{Asked, Hold, against_the_guard, has_a_spring, put_down, refusal, report};
use crate::layout::Act;
use crate::lettering::engraved;
use crate::view::{CockpitView, Thing};

/// What the crew does with the control at `id`.
fn action(id: ControlId, work: ControlWork) -> CrewAction {
    CrewAction::WorkControl {
        panel_id: id.panel,
        control_id: id.control,
        work,
    }
}

impl CockpitPage {
    /// Takes the hands off every control, and leaves the fingers where they are: they do
    /// nothing more until they are lifted.
    pub(super) fn lift_from_sheet(&mut self, view: &CockpitView<'_>) -> Vec<CrewAction> {
        let mut loose = std::mem::take(&mut self.held_open);
        for grip in self.fingers.values_mut() {
            if let Grip::Control(hold) = grip {
                loose.insert(hold.control);
                *grip = Grip::Spent;
            }
        }
        loose.retain(|id| view.cockpit.control(*id).is_some_and(has_a_spring));
        let foreseen = self.ahead.take().and_then(|(asked, mut ahead)| {
            let mut releases = loose.iter().map(|id| {
                let let_go = view.cockpit.work(&mut ahead, *id, ControlWork::Release);
                let_go.is_ok()
            });
            releases.all(|let_go| let_go).then_some((asked, ahead))
        });
        self.ahead = foreseen;
        loose
            .into_iter()
            .map(|id| action(id, ControlWork::Release))
            .collect()
    }

    /// Where the controls stand once everything that was asked at `now` is carried out.
    pub(super) fn ahead(&self, view: &CockpitView<'_>, now: SimInstant) -> Positions {
        match &self.ahead {
            Some((at, positions)) if *at == now => positions.clone(),
            _ => view.positions.clone(),
        }
    }

    fn standing(&self, view: &CockpitView<'_>, now: SimInstant, id: ControlId) -> Option<Standing> {
        match &self.ahead {
            Some((at, positions)) if *at == now => positions.standing(id),
            _ => view.positions.standing(id),
        }
    }

    /// Does `work` with the control at `id`, if the cockpit's rules allow it. Refused, it is
    /// not submitted, and the page says why.
    fn work(
        &mut self,
        view: &CockpitView<'_>,
        now: SimInstant,
        (id, control): (ControlId, &Control),
        work: ControlWork,
        answer: &mut PageAnswer,
    ) -> Result<(), Refused> {
        let mut ahead = self.ahead(view, now);
        match view.cockpit.work(&mut ahead, id, work) {
            Ok(()) => {
                // A checklist sees what a hand does at once: a button may be let go again
                // before the next frame.
                let seen = CockpitView {
                    positions: &ahead,
                    ..*view
                };
                let done = self.runner.update(&seen, now);
                answer.actions.push(action(id, work));
                if let Some(standing) = ahead.standing(id) {
                    self.answer = Some((report(control, standing), false));
                }
                self.ahead = Some((now, ahead));
                if done > 0 {
                    self.see_present(view);
                }
                Ok(())
            }
            Err(refused) => {
                self.answer = Some((refusal(control, refused), true));
                Err(refused)
            }
        }
    }

    /// Does `works` one after the other until one is refused. A lever that a shut guard
    /// stops goes as far as the guard.
    fn work_all(
        &mut self,
        view: &CockpitView<'_>,
        now: SimInstant,
        (id, control): (ControlId, &Control),
        works: Vec<ControlWork>,
        answer: &mut PageAnswer,
    ) {
        for work in works {
            let done = self.work(view, now, (id, control), work, answer);
            if done.is_ok() {
                continue;
            }
            let stop = match (done, work, self.standing(view, now, id)) {
                (Err(Refused::GuardShut), ControlWork::To(_), Some(standing)) => {
                    against_the_guard(control, standing)
                        .filter(|stop| standing.at != Place::At(*stop))
                }
                _ => None,
            };
            if let Some(stop) = stop {
                let said = self.answer.take();
                let stopped = self.work(view, now, (id, control), ControlWork::To(stop), answer);
                // The page goes on saying why the lever did not go all the way.
                if stopped.is_ok() {
                    self.answer = said;
                }
            }
            break;
        }
    }

    /// Puts a finger down on the sheet at `at` of the page; `None` beside every control.
    pub(super) fn put_on_sheet(
        &mut self,
        view: &CockpitView<'_>,
        now: SimInstant,
        at: [f32; 2],
        answer: &mut PageAnswer,
    ) -> Option<Hold> {
        let frame = self.frame();
        let sheet = self.sheet(view, &frame);
        let [x, y] = sheet.origin;
        let at = [at[0] - x, at[1] - y];
        let (cell, zone) = sheet.layout.hit(at)?;
        let Thing::Control(id) = cell.thing else {
            return None;
        };
        let control = view.cockpit.control(id)?;
        let standing = self.standing(view, now, id)?;
        match put_down(control, standing, (zone.act, cell.face), at) {
            Asked::Works(works) => {
                if works.is_empty() {
                    self.answer = Some((report(control, standing), false));
                }
                self.work_all(view, now, (id, control), works, answer);
            }
            Asked::End => {
                let label = engraved(&control.label);
                self.answer = Some((format!("{label} - AT ITS END"), false));
            }
        }
        if zone.act == Act::Guard {
            self.note_guard(view, now, (id, control));
        } else {
            self.used_guard(id);
        }
        Some(Hold {
            control: id,
            act: zone.act,
            zone: zone.rect,
            face: cell.face,
            from: at,
            start: standing.at.along().unwrap_or(0.0),
            used: false,
        })
    }

    /// Keeps whether the guard of a control is held open against its spring.
    fn note_guard(
        &mut self,
        view: &CockpitView<'_>,
        now: SimInstant,
        (id, control): (ControlId, &Control),
    ) {
        let open = self
            .standing(view, now, id)
            .is_some_and(|standing| standing.guard_open);
        if open && control.guard.is_some_and(|guard| guard.kind.springs_shut()) {
            self.held_open.insert(id);
        } else {
            self.held_open.remove(&id);
        }
    }

    /// Tells the finger that holds the guard of `id` that the control behind it is worked.
    fn used_guard(&mut self, id: ControlId) {
        for grip in self.fingers.values_mut() {
            if let Grip::Control(hold) = grip
                && hold.control == id
                && hold.act == Act::Guard
            {
                hold.used = true;
            }
        }
    }

    /// Takes the control that `hold` holds along to the finger at `at` of the page. `false`
    /// when the finger has slid off it.
    pub(super) fn take_along(
        &mut self,
        view: &CockpitView<'_>,
        now: SimInstant,
        (hold, at): (&Hold, [f32; 2]),
        answer: &mut PageAnswer,
    ) -> bool {
        let [x, y] = self.sheet(view, &self.frame()).origin;
        let at = [at[0] - x, at[1] - y];
        if hold.has_slid_off(at) {
            return false;
        }
        let standing = self.standing(view, now, hold.control);
        let control = view.cockpit.control(hold.control);
        if let (Some(standing), Some(control)) = (standing, control) {
            let works = hold.moved(control, standing, at);
            self.work_all(view, now, (hold.control, control), works, answer);
        }
        true
    }

    /// The finger that held `hold` is off the control. What springs back goes back, unless
    /// another finger is still on it.
    pub(super) fn let_go_of(
        &mut self,
        view: &CockpitView<'_>,
        now: SimInstant,
        hold: &Hold,
        answer: &mut PageAnswer,
    ) {
        let id = hold.control;
        let (Some(control), Some(standing)) =
            (view.cockpit.control(id), self.standing(view, now, id))
        else {
            return;
        };
        // A guard stays open when the finger leaves it, so that one finger, or a mouse, can
        // open it and then work the control. It shuts once the control was worked.
        if hold.act == Act::Guard && !hold.used {
            return;
        }
        let others = |wanted: bool| {
            self.fingers.values().any(|grip| {
                matches!(grip, Grip::Control(other)
                    if other.control == id && (other.act == Act::Guard) == wanted)
            })
        };
        let (on_guard, on_control) = (others(true), others(false));
        if on_control || !has_a_spring(control) {
            return;
        }
        let said = self.answer.clone().filter(|(_, refused)| *refused);
        let worked = (id, control);
        let let_go = self.work(view, now, worked, ControlWork::Release, answer);
        let springs = control.guard.is_some_and(|guard| guard.kind.springs_shut());
        if let_go.is_ok() && on_guard && springs && standing.guard_open {
            let open = ControlWork::Guard { open: true };
            let opened = self.work(view, now, worked, open, answer);
            if opened.is_err() {
                self.held_open.remove(&id);
            }
        } else {
            self.held_open.remove(&id);
        }
        if said.is_some() {
            self.answer = said;
        }
    }
}
