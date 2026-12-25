//! Who builds an aircraft's systems, and what is handed over when a flight begins.

use std::collections::BTreeSet;
use std::sync::Arc;

use sim_avionics_bay::{Signal, SignalKind, Tail};
use sim_core::{EngineStartMode, TickSpan};

use crate::{
    Checklist, Cockpit, CockpitError, Condition, IndicatorKind, InstalledSystems, Item,
    ModelWiring, Positions, Travel,
};

#[cfg(test)]
mod tests;

/// Builds the systems of the aircraft it knows.
pub trait SystemsMaker {
    /// Whether it builds the systems of the aircraft whose package has the id
    /// `aircraft`.
    fn builds(&self, aircraft: &str) -> bool;

    /// The aircraft `aircraft`, which it [`builds`](Self::builds), as a flight that
    /// begins as `start` says finds it. A maker that cannot build it, because its own
    /// data does not hold together, says why ([`InstallationError::Maker`]), and the
    /// flight is refused with that reason.
    fn install(
        &self,
        aircraft: &str,
        start: &FlightStart,
    ) -> Result<Installation, InstallationError>;

    /// Install once at flight start with the same package, livery and registration as
    /// avionics. Later paint changes do not rebuild running systems. Makers that
    /// configure by package alone retain their existing behaviour.
    fn install_for_tail(
        &self,
        tail: &Tail<'_>,
        start: &FlightStart,
    ) -> Result<Installation, InstallationError> {
        self.install(tail.aircraft, start)
    }
}

/// How a flight begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlightStart {
    /// The engines stand still and nothing has power, or the aircraft is running.
    pub engines: EngineStartMode,
    /// The flight begins in the air.
    pub airborne: bool,
    /// What chance in the systems is drawn from. It is part of their state from here on.
    pub seed: u64,
}

/// An aircraft's systems with the cockpit they are worked from.
pub struct Installation {
    /// Every control and indicator of the cockpit. It does not change in a flight.
    pub cockpit: Arc<Cockpit>,
    /// Where each control stands as the flight begins.
    pub positions: Positions,
    /// The checklists of the aircraft.
    pub checklists: Arc<[Checklist]>,
    /// The properties of the flight model the systems read and set.
    pub wiring: ModelWiring,
    /// What the systems tell by name, in the order of [`InstalledSystems::signals`].
    pub signals: Arc<[Signal]>,
    /// What the systems take by name from installed avionics, in the order of
    /// [`Asked::values`](crate::Asked::values). A thing taken may have the name of a
    /// signal that is told: a lamp that is asked to be lit, and whether it is.
    pub takes: Arc<[Signal]>,
    /// The systems.
    pub systems: Box<dyn InstalledSystems>,
}

/// Why an installation cannot be flown.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InstallationError {
    /// The maker could not build the aircraft.
    #[error("the maker cannot build the aircraft: {0}")]
    Maker(String),
    /// The inventory is no cockpit.
    #[error("the cockpit: {0}")]
    Cockpit(#[from] CockpitError),
    /// The positions handed over are not positions of the cockpit handed over.
    #[error("the positions are not those of the cockpit")]
    Positions,
    /// The systems would step in no time at all.
    #[error("the period of the systems is no time")]
    NoPeriod,
    /// A name stands twice in a list, or is empty.
    #[error("the name `{name}` stands twice among the {list}, or is no name")]
    Twice {
        /// The list.
        list: &'static str,
        /// The name.
        name: String,
    },
    /// A signal that is a state names no states, or one of them twice.
    #[error("the signal {name} is a state and names none, or one twice")]
    NoStates {
        /// The signal.
        name: String,
    },
    /// The systems tell another number of values than the installation lists signals.
    #[error("the systems tell {told} values and the installation lists {listed} signals")]
    SignalCount {
        /// How many values the systems tell.
        told: usize,
        /// How many signals are listed.
        listed: usize,
    },
    /// A gauge or a row of digits shows a signal that is a state and has no number.
    #[error("{owner} shows the signal `{name}` as a number, and it is a state")]
    NotANumber {
        /// The indicator.
        owner: String,
        /// The signal.
        name: String,
    },
    /// An item of a checklist is done by what is no condition.
    #[error("{owner} is done by a condition that is none: {fault}")]
    Condition {
        /// The item.
        owner: String,
        /// What is wrong with the condition.
        fault: &'static str,
    },
    /// The systems tell a value that is not finite.
    #[error("the systems tell the signal `{name}` as a value that is not finite")]
    NotFinite {
        /// The signal.
        name: String,
    },
    /// Something names what the installation does not have.
    #[error("{owner} names the {what} `{name}`, which the installation does not have")]
    Unknown {
        /// What names it: an indicator, a control, an item of a checklist.
        owner: String,
        /// What kind of thing is named.
        what: &'static str,
        /// The name.
        name: String,
    },
}

/// The first name in `names` that is empty or stands a second time.
fn first_twice<'a>(mut names: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let mut seen = BTreeSet::new();
    names.find(|name| name.is_empty() || !seen.insert(*name))
}

fn unknown(owner: &str, what: &'static str, name: &str) -> InstallationError {
    InstallationError::Unknown {
        owner: owner.to_owned(),
        what,
        name: name.to_owned(),
    }
}

impl Installation {
    /// The signal called `name`, with its place in [`InstalledSystems::signals`].
    #[must_use]
    pub fn signal(&self, name: &str) -> Option<(usize, &Signal)> {
        self.signals
            .iter()
            .enumerate()
            .find(|(_, signal)| signal.name == name)
    }

    /// Whether the installation can be flown: the cockpit is one, the positions are its
    /// own, every name stands once, and every lamp, indicator and checklist item names
    /// what is there. The simulator refuses an installation that fails it, and names
    /// what is wrong.
    pub fn check(&self) -> Result<(), InstallationError> {
        self.cockpit.check()?;
        if !self.cockpit.fits(&self.positions) {
            return Err(InstallationError::Positions);
        }
        if self.systems.period() == TickSpan::ZERO {
            return Err(InstallationError::NoPeriod);
        }
        self.check_lists()?;
        self.check_shown()?;
        for checklist in self.checklists.iter() {
            for item in &checklist.items {
                self.check_item(&checklist.id, item)?;
            }
        }
        Ok(())
    }

    /// Every list of names holds each name once, and the signals are as many as told.
    fn check_lists(&self) -> Result<(), InstallationError> {
        let lists: [(&'static str, Option<&str>); 5] = [
            (
                "properties read",
                first_twice(self.wiring.read.iter().map(String::as_str)),
            ),
            (
                "properties set",
                first_twice(self.wiring.set.iter().map(String::as_str)),
            ),
            (
                "signals",
                first_twice(self.signals.iter().map(|signal| signal.name.as_str())),
            ),
            (
                "things taken",
                first_twice(self.takes.iter().map(|taken| taken.name.as_str())),
            ),
            (
                "checklists",
                first_twice(self.checklists.iter().map(|list| list.id.as_str())),
            ),
        ];
        for (list, twice) in lists {
            if let Some(name) = twice {
                return Err(InstallationError::Twice {
                    list,
                    name: name.to_owned(),
                });
            }
        }
        for signal in self.signals.iter().chain(self.takes.iter()) {
            if let SignalKind::State { names } = &signal.kind
                && (names.is_empty() || first_twice(names.iter().map(String::as_str)).is_some())
            {
                return Err(InstallationError::NoStates {
                    name: signal.name.clone(),
                });
            }
        }
        let told = self.systems.signals();
        if told.len() != self.signals.len() {
            return Err(InstallationError::SignalCount {
                told: told.len(),
                listed: self.signals.len(),
            });
        }
        if let Some(signal) = crate::systems::not_finite(told).and_then(|at| self.signals.get(at)) {
            return Err(InstallationError::NotFinite {
                name: signal.name.clone(),
            });
        }
        self.check_one_meaning()
    }

    /// No signal that is a quantity shares its name with a control that has a range:
    /// [`Condition::Within`] names either, and must mean one.
    fn check_one_meaning(&self) -> Result<(), InstallationError> {
        let both = self.signals.iter().find(|signal| {
            matches!(signal.kind, SignalKind::Quantity { .. }) && self.ranged(&signal.name)
        });
        match both {
            Some(signal) => Err(InstallationError::Twice {
                list: "quantities told and controls with a range",
                name: signal.name.clone(),
            }),
            None => Ok(()),
        }
    }

    /// Whether the cockpit has a control called `name` that has a range.
    fn ranged(&self, name: &str) -> bool {
        self.cockpit
            .find(name)
            .and_then(|id| self.cockpit.control(id))
            .is_some_and(|control| matches!(control.travel, Travel::Range { .. }))
    }

    /// Every lamp and every indicator shows a signal that is told: a lamp and a flag in
    /// states it has, a gauge and digits a quantity.
    fn check_shown(&self) -> Result<(), InstallationError> {
        for (_, control) in self.cockpit.controls() {
            for lamp in &control.lamps {
                self.check_states(&control.id, &lamp.shows, &lamp.lit_in)?;
            }
        }
        for indicator in self.cockpit.indicators() {
            let (id, shows) = (&indicator.id, &indicator.shows);
            match &indicator.kind {
                IndicatorKind::Lamp { .. } | IndicatorKind::Flag { .. } => {
                    self.check_states(id, shows, indicator.kind.states())?;
                }
                IndicatorKind::Gauge { .. } | IndicatorKind::Digits => {
                    let (_, told) = self
                        .signal(shows)
                        .ok_or_else(|| unknown(id, "signal", shows))?;
                    if !matches!(told.kind, SignalKind::Quantity { .. }) {
                        return Err(InstallationError::NotANumber {
                            owner: id.clone(),
                            name: shows.clone(),
                        });
                    }
                }
            }
        }
        Ok(())
    }

    /// `owner` shows the signal called `signal` in `states`: the signal is told, and has
    /// every one of the states.
    fn check_states(
        &self,
        owner: &str,
        signal: &str,
        states: &[String],
    ) -> Result<(), InstallationError> {
        let (_, told) = self
            .signal(signal)
            .ok_or_else(|| unknown(owner, "signal", signal))?;
        match states
            .iter()
            .find(|state| told.kind.value_of(state).is_none())
        {
            Some(state) => Err(unknown(owner, "state", state)),
            None => Ok(()),
        }
    }

    /// The item names a control, places and signals that are there.
    fn check_item(&self, checklist: &str, item: &Item) -> Result<(), InstallationError> {
        let owner = format!("the item `{}` of the checklist {checklist}", item.call);
        if let Some(control) = &item.control
            && self.cockpit.find(control).is_none()
        {
            return Err(unknown(&owner, "control", control));
        }
        if let Some(fault) = item.done_when.fault() {
            return Err(InstallationError::Condition { owner, fault });
        }
        for condition in item.done_when.leaves() {
            self.check_condition(&owner, condition)?;
        }
        Ok(())
    }

    fn check_condition(&self, owner: &str, condition: &Condition) -> Result<(), InstallationError> {
        match condition {
            Condition::Stands { control, at } => {
                let found = self
                    .cockpit
                    .find(control)
                    .and_then(|id| self.cockpit.control(id))
                    .ok_or_else(|| unknown(owner, "control", control))?;
                match found.place_called(at) {
                    Some(_) => Ok(()),
                    None => Err(unknown(owner, "place", at)),
                }
            }
            Condition::Within { name, .. } => {
                let quantity = self
                    .signal(name)
                    .is_some_and(|(_, signal)| matches!(signal.kind, SignalKind::Quantity { .. }));
                if quantity || self.ranged(name) {
                    Ok(())
                } else {
                    Err(unknown(owner, "quantity or control with a range", name))
                }
            }
            Condition::Is { name, state } => {
                self.check_states(owner, name, std::slice::from_ref(state))
            }
            Condition::Said { .. } | Condition::All(_) | Condition::Any(_) => Ok(()),
        }
    }
}
