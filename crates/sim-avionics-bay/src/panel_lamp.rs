//! The lamps on the faces of the units that a set of avionics brings into the cockpit.

use std::collections::BTreeSet;

/// A lamp on the face of one of the units of a set, such as the light above a key or the lens
/// of a marker beacon.
///
/// The set names it and says how it is lit
/// ([`InstalledAvionics::lamps`](crate::InstalledAvionics::lamps)), the model of the aircraft
/// says where it is, and the simulator draws it there. It belongs to no control: a key may
/// have two lamps, a lamp may stand on no key at all, and one beside a key may be called as
/// the key is.
///
/// This is for lamps and no more. Lettering that is lit from behind is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelLamp {
    /// The unit it is on, called as in [`PanelControl::unit`](crate::PanelControl::unit).
    pub unit: String,
    /// Its name on the unit, lower case, such as `marker_outer`.
    pub name: String,
    /// What a person calls it.
    pub label: String,
}

impl PanelLamp {
    /// A lamp called `name` on `unit`, with `label` for a person.
    #[must_use]
    pub fn new(unit: &str, name: &str, label: &str) -> Self {
        Self {
            unit: unit.to_owned(),
            name: name.to_owned(),
            label: label.to_owned(),
        }
    }

    /// The name of the lamp among all lamps of the cockpit, by which the model of the aircraft
    /// calls it: its unit and its name on it with a dot between.
    #[must_use]
    pub fn id(&self) -> String {
        format!("{}.{}", self.unit, self.name)
    }

    /// The first of `lamps` that has the [`id`](Self::id) of one before it. With such a one a
    /// set is left without any lamps, so a maker's own test should find none.
    #[must_use]
    pub fn first_repeated(lamps: &[Self]) -> Option<&Self> {
        let mut seen = BTreeSet::new();
        lamps.iter().find(|lamp| !seen.insert(lamp.id()))
    }
}

/// How a lamp is lit. It is dark by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LampLight {
    /// The share of its full brightness, from 0 to 1.
    pub brightness: f64,
    /// The colour of its light, as linear red, green and blue from 0 to 1. What is seen is
    /// this through the lens, whose own colour the model of the aircraft has: a lamp behind a
    /// coloured lens is lit in white.
    pub colour: [f32; 3],
}

impl Default for LampLight {
    fn default() -> Self {
        Self::white(0.0)
    }
}

impl LampLight {
    /// White light of `brightness`.
    #[must_use]
    pub const fn white(brightness: f64) -> Self {
        Self {
            brightness,
            colour: [1.0; 3],
        }
    }

    /// The light the lamp gives off, as a share of its lens at full brightness, in linear red,
    /// green and blue. A part that is no number gives none, and one outside of 0 to 1 counts as
    /// the nearer end.
    #[must_use]
    pub fn emission(&self) -> [f32; 3] {
        let share = |part: f64| {
            if part.is_finite() {
                part.clamp(0.0, 1.0) as f32
            } else {
                0.0
            }
        };
        let brightness = share(self.brightness);
        self.colour.map(|part| brightness * share(f64::from(part)))
    }
}

#[cfg(test)]
mod tests;
