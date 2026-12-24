//! A signal a set of avionics wants that its aircraft does not tell as wanted.

use std::fmt;

use crate::{Signal, SignalKind};

/// A signal a set of avionics wants and its aircraft does not tell as it is wanted. The
/// set reads nothing of it for the whole flight.
#[derive(Debug, Clone, PartialEq)]
pub struct Untold {
    /// The signal as the set wants it.
    pub wanted: Signal,
    /// The signal of that name as the aircraft tells it; `None` when it tells none.
    pub told: Option<Signal>,
}

/// Why an aircraft does not tell a signal as a set of avionics wants it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The aircraft tells no signal of that name: it has none, or the name is misspelt.
    NoSuchName,
    /// The aircraft tells the quantity in another unit.
    OtherUnit,
    /// The aircraft tells the state with other states, or the same in another order, so
    /// that a place in its list stands for something else than in the set's.
    OtherStates,
    /// The aircraft tells a state where the set wants a quantity, or a quantity where it
    /// wants a state.
    OtherKind,
}

impl Untold {
    /// Why the signal is not told as it is wanted.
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
            None => write!(f, "`{name}`: the aircraft tells no signal of that name"),
            Some(told) => write!(
                f,
                "`{name}`: wanted {}, told {}",
                InWords(&self.wanted.kind),
                InWords(&told.kind)
            ),
        }
    }
}
