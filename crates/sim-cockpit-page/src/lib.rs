//! Every panel of an aircraft's cockpit as a flat page, worked by mouse and finger, with the
//! checklists of the aircraft beside it, and an automatic crew that runs a checklist with
//! the same hands.
//!
//! It works for any aircraft whose cockpit comes through `sim-aircraft-systems`, and has no
//! window, no graphics device and no clock of its own:
//!
//! - [`PanelLayout`] says where everything of one panel goes, in millimetres; [`Scale`] says
//!   how many pixels a millimetre has.
//! - [`CockpitPage`] is the page as a person has it before them. It takes a [`CockpitView`]
//!   of the cockpit as it is, gives a [`Drawing`] of plain shapes and texts, and turns a
//!   [`PageFinger`] into the actions of the crew.
//! - [`PageDesk`] is that page as a window has it: opened and closed, and begun anew with
//!   every flight.
//! - [`ChecklistRunner`] knows which list is open, which item is next and which are done.
//! - [`AutomaticCrew`] works out, for each item of a list, what a hand has to do, asks for
//!   it, waits for the condition and reports.
//!
//! Nobody here writes a signal or a state of a system. Whatever comes out is a
//! `CrewAction` that the cockpit's own rules allow or refuse. What the page shows is for
//! simulation only, and the page says so wherever it is open.

mod crew;
mod desk;
mod drawing;
mod frame;
mod hands;
mod layout;
mod lettering;
#[cfg(test)]
mod made_up;
mod page;
mod paint;
mod pane;
mod runner;
mod scale;
mod view;

pub use crew::{AfterFailure, AutomaticCrew, ItemReport, NotDone, Outcome};
pub use desk::{Flown, PageDesk};
pub use drawing::{Align, Drawing, Rect, Rgba8, Shape, Sheet, Stroke, Text};
pub use layout::PanelLayout;
pub use page::{CockpitPage, PageAnswer, PageFinger, Phase, Surface};
pub use runner::{ChecklistRunner, ItemState, is_said};
pub use scale::{FINGER_MM, Scale};
pub use view::{CockpitView, Thing};
