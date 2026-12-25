//! The panel of a maker's avionics: their displays and controls, on the screen of the app
//! and on the screens in the drawn flight deck.
//!
//! A maker implements [`AvionicsPanel`] for avionics that are a
//! [`sim_avionics_bay::InstalledAvionics`]. `simulate-app` calls the panel in every frame,
//! and has the same types under its own name.
//!
//! The feature `maps` gives a panel the map engine of the app, for maps of its own. Without
//! it this crate does not depend on the map engine. The app always has it switched on.

mod cockpit_screen;
mod finger;
mod frame;
mod panel;
mod safe_area;

pub use cockpit_screen::{CockpitScreen, ScreenPicture, ScreenPlace};
pub use finger::{Finger, FingerPhase, ScreenTouch};
pub use frame::PanelFrame;
#[cfg(feature = "maps")]
pub use frame::PanelMaps;
pub use panel::{AvionicsPanel, Unit};
pub use safe_area::SafeAreaInsets;
