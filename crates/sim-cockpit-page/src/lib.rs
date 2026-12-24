//! The checklists of an aircraft as a person runs them, and an automatic crew that runs one
//! with the same hands: through the controls of the cockpit alone.
//!
//! - [`CockpitView`] is the cockpit as it is at one instant.
//! - [`ChecklistRunner`] knows which list is open, which item is next and which are done.
//! - [`AutomaticCrew`] works out, for each item of a list, what a hand has to do, asks for
//!   it, waits for the condition and reports.
//!
//! Nobody here writes a signal or a state of a system. Whatever comes out is a
//! `CrewAction` that the cockpit's own rules allow or refuse.

mod crew;
#[cfg(test)]
mod made_up;
mod runner;
mod view;

pub use crew::{AfterFailure, AutomaticCrew, ItemReport, NotDone, Outcome};
pub use runner::{ChecklistRunner, ItemState, is_said};
pub use view::{CockpitView, Thing};
