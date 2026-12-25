//! The displays and controls of installed avionics, on the screen of the app.

mod installed;

pub(crate) use installed::InstalledPanels;
pub use sim_avionics_panel::{
    AvionicsPanel, CockpitScreen, Finger, FingerPhase, PanelFrame, PanelMaps, ScreenPicture,
    ScreenPlace, ScreenTouch, Unit,
};
