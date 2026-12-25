//! What a person, or an automatic crew, sees of a cockpit at one instant.

use std::collections::BTreeSet;

use sim_aircraft_systems::{
    Cockpit, Condition, Control, ControlId, Indicator, Item, Positions, Signal, SignalKind,
    Standing,
};

/// A cockpit as it is at one instant: where its controls stand and what its systems tell.
/// Everything here is read, and nothing can be changed through it.
#[derive(Debug, Clone, Copy)]
pub struct CockpitView<'a> {
    /// Every control and indicator.
    pub cockpit: &'a Cockpit,
    /// Where the controls stand.
    pub positions: &'a Positions,
    /// Every signal the systems tell.
    pub signals: &'a [Signal],
    /// The value of each of the `signals`, in their order; `None` where there is nothing to
    /// tell.
    pub told: &'a [Option<f64>],
}

/// One thing on a panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Thing {
    /// A control.
    Control(ControlId),
    /// An indicator, by its panel and its place among the panel's indicators.
    Indicator {
        /// The panel.
        panel: usize,
        /// The indicator on it.
        at: usize,
    },
}

impl Thing {
    /// The panel the thing is on.
    #[must_use]
    pub fn panel(self) -> usize {
        match self {
            Self::Control(id) => usize::from(id.panel),
            Self::Indicator { panel, .. } => panel,
        }
    }
}

impl<'a> CockpitView<'a> {
    /// How the signal called `name` is read, and its value; `None` when the systems tell no
    /// such signal.
    #[must_use]
    pub fn signal(&self, name: &str) -> Option<(&'a SignalKind, Option<f64>)> {
        let place = self.signals.iter().position(|signal| signal.name == name)?;
        let kind = &self.signals.get(place)?.kind;
        Some((kind, self.told.get(place).copied().flatten()))
    }

    /// The control at `id`, with how it stands.
    #[must_use]
    pub fn control(&self, id: ControlId) -> Option<(&'a Control, Standing)> {
        Some((self.cockpit.control(id)?, self.positions.standing(id)?))
    }

    /// The indicator `at` of the panel `panel`.
    #[must_use]
    pub fn indicator(&self, panel: usize, at: usize) -> Option<&'a Indicator> {
        self.cockpit.panels.get(panel)?.indicators.get(at)
    }

    /// The value of the control with a range that is called `name`, or else of the
    /// quantity of that name. An installation has only one of the two.
    fn quantity(&self, name: &str) -> Option<f64> {
        let control = self
            .cockpit
            .find(name)
            .and_then(|id| self.positions.value(id));
        control.or_else(|| match self.signal(name)? {
            (SignalKind::Quantity { .. }, value) => value,
            (SignalKind::State { .. }, _) => None,
        })
    }

    /// Whether `condition` holds now, for a crew that has said what is in `said`. What
    /// names nothing in the cockpit, and a signal without a value, does not hold.
    #[must_use]
    pub fn holds(&self, condition: &Condition, said: &BTreeSet<String>) -> bool {
        match condition {
            Condition::Stands { control, at } => self
                .cockpit
                .stands_at(self.positions, control, at)
                .unwrap_or(false),
            Condition::Within { name, least, most } => self.quantity(name).is_some_and(|value| {
                least.is_none_or(|least| least <= value) && most.is_none_or(|most| value <= most)
            }),
            Condition::Is { name, state } => self.signal(name).is_some_and(|(kind, value)| {
                value.and_then(|value| kind.state_of(value)) == Some(state)
            }),
            Condition::Said { name } => said.contains(name),
            Condition::All(parts) => parts.iter().all(|part| self.holds(part, said)),
            Condition::Any(parts) => parts.iter().any(|part| self.holds(part, said)),
        }
    }

    /// What to point at for `item`: the control it names; without one, the controls its
    /// condition names; without those, the indicators that show what the condition asks.
    #[must_use]
    pub fn pointed_at(&self, item: &Item) -> Vec<Thing> {
        let named = item.control.as_deref().and_then(|id| self.cockpit.find(id));
        if let Some(id) = named {
            return vec![Thing::Control(id)];
        }
        let leaves = item.done_when.leaves();
        let mut found: Vec<Thing> = leaves
            .iter()
            .filter_map(|leaf| match leaf {
                Condition::Stands { control: name, .. } | Condition::Within { name, .. } => {
                    self.cockpit.find(name).map(Thing::Control)
                }
                _ => None,
            })
            .collect();
        if found.is_empty() {
            for leaf in leaves {
                if let Condition::Is { name, .. } | Condition::Within { name, .. } = leaf {
                    found.extend(self.showing(name));
                }
            }
        }
        let mut seen = BTreeSet::new();
        found.retain(|thing| seen.insert(*thing));
        found
    }

    /// The indicators that show the signal called `name`.
    fn showing(&self, name: &str) -> impl Iterator<Item = Thing> {
        let panels = self.cockpit.panels.iter().enumerate();
        panels.flat_map(move |(panel, on)| {
            on.indicators
                .iter()
                .enumerate()
                .filter(move |(_, indicator)| indicator.shows == name)
                .map(move |(at, _)| Thing::Indicator { panel, at })
        })
    }
}

#[cfg(test)]
mod tests;
