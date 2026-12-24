//! What a set of avionics wants by name that its aircraft does not have as wanted.

use std::fmt;

use crate::{Signal, SignalKind};

/// A signal a set of avionics wants to read and its aircraft does not tell as it is wanted,
/// or one it wants to ask for and its aircraft does not take so. Nothing is read of the
/// one, and nothing asked by the other, for the whole flight.
#[derive(Debug, Clone, PartialEq)]
pub struct Untold {
    /// The signal as the set wants it.
    pub wanted: Signal,
    /// The signal of that name as the aircraft tells or takes it; `None` when there is none.
    pub told: Option<Signal>,
}

/// Why an aircraft does not tell or take a signal as a set of avionics wants it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The aircraft has no signal of that name, or the name is misspelt.
    NoSuchName,
    /// The aircraft has the quantity in another unit.
    OtherUnit,
    /// The aircraft has the state with other states, or the same in another order, so
    /// that a place in its list stands for something else than in the set's.
    OtherStates,
    /// The aircraft has a state where the set wants a quantity, or a quantity where it
    /// wants a state.
    OtherKind,
}

impl Untold {
    /// Why the aircraft does not have the signal as it is wanted.
    #[must_use]
    pub fn why(&self) -> Why {
        match (&self.wanted.kind, self.told.as_ref().map(|told| &told.kind)) {
            (_, None) => Why::NoSuchName,
            (SignalKind::Quantity { .. }, Some(SignalKind::Quantity { .. })) => Why::OtherUnit,
            (SignalKind::State { .. }, Some(SignalKind::State { .. })) => Why::OtherStates,
            (SignalKind::Quantity { .. }, Some(SignalKind::State { .. }))
            | (SignalKind::State { .. }, Some(SignalKind::Quantity { .. })) => Why::OtherKind,
        }
    }
}

/// A kind of signal in words: `in V`, or `with the states off, running`.
struct InWords<'a>(&'a SignalKind);

impl fmt::Display for InWords<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            SignalKind::Quantity { unit } => write!(f, "in `{unit}`"),
            SignalKind::State { names } => write!(f, "with the states {}", names.join(", ")),
        }
    }
}

impl fmt::Display for Untold {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = &self.wanted.name;
        match &self.told {
            None => write!(f, "`{name}`: the aircraft has no signal of that name"),
            Some(told) => write!(
                f,
                "`{name}`: wanted {}, and the aircraft has it {}",
                InWords(&self.wanted.kind),
                InWords(&told.kind)
            ),
        }
    }
}
