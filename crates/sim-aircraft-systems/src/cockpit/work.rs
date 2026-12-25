//! How a control answers a hand: the rules of guards, ends and spring-back, written once
//! for every aircraft. What a position does is the systems' matter, not this file's.

use sim_core::{ControlWork, CrewAction};

use super::{
    Cockpit, CockpitEffect, Control, ControlId, GuardKind, Keeps, Place, Positions, Refused,
    Standing, Travel,
};

/// `value`, kept between `least` and `most`.
fn within(value: f64, least: f64, most: f64) -> f64 {
    if value < least {
        least
    } else if value > most {
        most
    } else {
        value
    }
}

impl Keeps {
    /// Whether a shut guard keeps a control from the move from `from` to `to`.
    fn keeps_from(self, from: Place, to: Place) -> bool {
        match self {
            Self::Every => true,
            Self::Crossing(line) => match (from.along(), to.along()) {
                (Some(from), Some(to)) => (from < line) != (to < line),
                _ => true,
            },
        }
    }
}

impl Control {
    /// How the control stands before anybody has touched it: at its rest, at the value
    /// of its range nearest to zero, with its guard shut.
    #[must_use]
    pub fn at_rest(&self) -> Standing {
        let at = match &self.travel {
            Travel::Fixed => Place::Fixed,
            Travel::Detents { rest, .. } => Place::Detent(*rest),
            Travel::Range { least, most, .. } => Place::At(within(0.0, *least, *most)),
            Travel::Endless => Place::Turned(0),
        };
        Standing {
            at,
            guard_open: false,
        }
    }

    /// Whether the control can stand at `place`.
    #[must_use]
    pub fn has_place(&self, place: Place) -> bool {
        match (&self.travel, place) {
            (Travel::Fixed, Place::Fixed) | (Travel::Endless, Place::Turned(_)) => true,
            (Travel::Detents { places, .. }, Place::Detent(at)) => usize::from(at) < places.len(),
            (Travel::Range { least, most, .. }, Place::At(value)) => {
                value.is_finite() && *least <= value && value <= *most
            }
            _ => false,
        }
    }

    /// Whether a control that stands at `at` is held there by a hand: at a place that
    /// springs back.
    #[must_use]
    pub fn is_held(&self, at: Place) -> bool {
        match (&self.travel, at) {
            (Travel::Detents { places, .. }, Place::Detent(at)) => places
                .get(usize::from(at))
                .is_some_and(|place| place.springs_back),
            _ => false,
        }
    }

    /// The place of the number `place`: that detent, or the value of that mark.
    fn numbered_place(&self, place: u8) -> Result<Place, Refused> {
        match &self.travel {
            Travel::Fixed => Err(Refused::NothingMoves),
            Travel::Detents { places, .. } => places
                .get(usize::from(place))
                .map(|_| Place::Detent(place))
                .ok_or(Refused::NoSuchPlace),
            Travel::Range { marks, .. } => marks
                .get(usize::from(place))
                .map(|mark| Place::At(mark.at))
                .ok_or(Refused::NoSuchPlace),
            Travel::Endless => Err(Refused::NoSuchPlace),
        }
    }

    /// The place at `value`, which a range stops at its ends.
    fn valued_place(&self, value: f64) -> Result<Place, Refused> {
        if !value.is_finite() {
            return Err(Refused::NotFinite);
        }
        match &self.travel {
            Travel::Fixed => Err(Refused::NothingMoves),
            Travel::Detents { .. } | Travel::Endless => Err(Refused::NotARange),
            Travel::Range { least, most, .. } => Ok(Place::At(within(value, *least, *most))),
        }
    }

    /// The place `steps` further round from `from`.
    fn turned_place(&self, from: Place, steps: i32) -> Result<Place, Refused> {
        match (&self.travel, from) {
            (Travel::Fixed, _) => Err(Refused::NothingMoves),
            (Travel::Endless, Place::Turned(turned)) => {
                Ok(Place::Turned(turned.saturating_add(steps)))
            }
            _ => Err(Refused::NotEndless),
        }
    }

    fn move_to(&self, standing: &mut Standing, to: Place) -> Result<(), Refused> {
        if standing.at == to {
            return Ok(());
        }
        if let Some(guard) = &self.guard
            && !standing.guard_open
            && guard.keeps.keeps_from(standing.at, to)
        {
            return Err(Refused::GuardShut);
        }
        standing.at = to;
        Ok(())
    }

    fn work_guard(&self, standing: &mut Standing, open: bool) -> Result<(), Refused> {
        let guard = self.guard.as_ref().ok_or(Refused::NoGuard)?;
        if standing.guard_open && !open && guard.kind == GuardKind::Wire {
            return Err(Refused::WireBroken);
        }
        standing.guard_open = open;
        if !open
            && guard.shuts_to_rest
            && let Travel::Detents { rest, .. } = &self.travel
        {
            standing.at = Place::Detent(*rest);
        }
        Ok(())
    }

    fn release(&self, standing: &mut Standing) {
        if self.is_held(standing.at)
            && let Travel::Detents { rest, .. } = &self.travel
        {
            standing.at = Place::Detent(*rest);
        }
        if self
            .guard
            .as_ref()
            .is_some_and(|guard| guard.kind.springs_shut())
        {
            standing.guard_open = false;
        }
    }
}

impl Cockpit {
    /// Where every control stands before anybody has touched it.
    #[must_use]
    pub fn at_rest(&self) -> Positions {
        Positions {
            panels: self
                .panels
                .iter()
                .map(|panel| panel.controls.iter().map(Control::at_rest).collect())
                .collect(),
        }
    }

    /// Whether `positions` are positions of this cockpit: one standing for each control,
    /// each at a place the control has, and no guard open where there is none.
    #[must_use]
    pub fn fits(&self, positions: &Positions) -> bool {
        self.panels.len() == positions.panels.len()
            && self
                .panels
                .iter()
                .zip(&positions.panels)
                .all(|(panel, stand)| {
                    panel.controls.len() == stand.len()
                        && panel.controls.iter().zip(stand).all(|(control, standing)| {
                            control.has_place(standing.at)
                                && (control.guard.is_some() || !standing.guard_open)
                        })
                })
    }

    /// What a hand does with the control at `id`, as the control allows it: a guard that
    /// is shut keeps it from the moves it guards, a range stops at its ends, a place
    /// that springs back is left when the hand goes, and a guard with a spring shuts
    /// then. What is refused changes nothing.
    pub fn work(
        &self,
        positions: &mut Positions,
        id: ControlId,
        work: ControlWork,
    ) -> Result<(), Refused> {
        let control = self.control(id).ok_or(Refused::NoSuchControl)?;
        let standing = positions.standing_mut(id).ok_or(Refused::NoSuchControl)?;
        match work {
            ControlWork::ToDetent(place) => {
                let to = control.numbered_place(place)?;
                control.move_to(standing, to)
            }
            ControlWork::To(value) => {
                let to = control.valued_place(value)?;
                control.move_to(standing, to)
            }
            ControlWork::Turn(steps) => {
                let to = control.turned_place(standing.at, steps)?;
                control.move_to(standing, to)
            }
            ControlWork::Guard { open } => control.work_guard(standing, open),
            ControlWork::Release => {
                control.release(standing);
                Ok(())
            }
        }
    }

    /// Carries out what the crew does, where it works a control of a cockpit
    /// ([`CrewAction::WorkControl`]); any other action is refused as not this
    /// cockpit's.
    pub fn carry_out(&self, positions: &mut Positions, action: &CrewAction) -> Result<(), Refused> {
        match *action {
            CrewAction::WorkControl {
                panel_id,
                control_id,
                work,
            } => {
                let id = ControlId {
                    panel: panel_id,
                    control: control_id,
                };
                self.work(positions, id, work)
            }
            _ => Err(Refused::OtherAction),
        }
    }

    /// What the systems do in the cockpit. No guard keeps a control from it, but a
    /// control is only ever put where it can stand.
    pub fn apply(&self, positions: &mut Positions, effect: &CockpitEffect) -> Result<(), Refused> {
        match *effect {
            CockpitEffect::Move { control: id, to } => {
                let control = self.control(id).ok_or(Refused::NoSuchControl)?;
                if !control.has_place(to) {
                    return Err(Refused::NoSuchPlace);
                }
                let standing = positions.standing_mut(id).ok_or(Refused::NoSuchControl)?;
                standing.at = to;
                Ok(())
            }
        }
    }

    /// The controls that stand at a place that springs back: those a hand holds, or
    /// held when the positions were saved.
    #[must_use]
    pub fn held(&self, positions: &Positions) -> Vec<ControlId> {
        self.controls()
            .filter(|(id, control)| {
                positions
                    .standing(*id)
                    .is_some_and(|standing| control.is_held(standing.at))
            })
            .map(|(id, _)| id)
            .collect()
    }

    /// Whether the control called `control` stands at its place called `place`. `None`
    /// when the cockpit has no such control or the control no such place.
    #[must_use]
    pub fn stands_at(&self, positions: &Positions, control: &str, place: &str) -> Option<bool> {
        let id = self.find(control)?;
        let standing = positions.standing(id)?;
        self.control(id)?.stands_at(standing.at, place)
    }
}
