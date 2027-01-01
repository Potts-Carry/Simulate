//! What a panel does.

use std::any::Any;

use sim_avionics_bay::InstalledAvionics;
use sim_render::OverlayQuad;

use crate::{CockpitScreen, Finger, PanelFrame, ScreenTouch};

/// The panel of one maker's avionics. It draws into textures of its own, which the app lays
/// over the outside view in place of its docked instruments, and it works the avionics as
/// the crew's fingers ask.
///
/// The avionics it is given are always of its own maker. It takes their type back from
/// [`Any`], which every [`InstalledAvionics`] is, as whoever tries a panel on a bench takes
/// back the panel's.
pub trait AvionicsPanel: Any {
    /// Goes on by one frame of the app, whether or not anything is drawn in it.
    ///
    /// `unit` is `None` while the aircraft flown has nothing of this maker: the panel is
    /// then silent, and shows itself on no other device.
    fn attend(&mut self, unit: Option<Unit<'_>>);

    /// Draws the panel as `avionics` have it now, for a window as `frame` tells. This is
    /// called in the frames that show the instruments, and in every drawn frame of an
    /// aircraft with [`cockpit_screens`](PanelFrame::cockpit_screens).
    fn draw(&mut self, avionics: &dyn InstalledAvionics, frame: &PanelFrame<'_>);

    /// The panel as it was drawn, from the bottom up. There is none while it is not ready
    /// to be seen, and the docked instruments stay.
    fn quads(&self) -> Vec<OverlayQuad<'_>>;

    /// What it has for the screens in the drawn flight deck, asked after every
    /// [`draw`](Self::draw). A screen it leaves out is dark. While a
    /// [`primary`](CockpitScreen::primary) one shows a picture and lies whole within the
    /// crew's view, the simulator's own docked instruments are not shown.
    fn cockpit_screens(&self) -> Vec<CockpitScreen<'_>> {
        Vec::new()
    }

    /// What the pictures on the flight deck's screens have to credit, such as the source of a
    /// map in them, asked after every [`draw`](Self::draw). The app letters it over the
    /// outside view as long as it draws one of the pictures. What lies over the window has to
    /// carry its credits itself.
    fn credits(&self) -> Vec<&str> {
        Vec::new()
    }

    /// Follows `finger`, and does what it asks of the `avionics`. Returns whether the finger
    /// is on the panel or was put down there.
    fn touch(&mut self, avionics: &mut dyn InstalledAvionics, finger: Finger) -> bool;

    /// Follows a finger on a screen of the drawn flight deck, and does what it asks of the
    /// `avionics`. Returns whether the screen takes the finger as it is put down: only then is
    /// the panel told where it goes and that it is lifted. A finger no screen takes is left to
    /// the rest of the cockpit. What is returned for the other phases does not matter.
    ///
    /// Every finger that was taken ends with [`FingerPhase::Up`](crate::FingerPhase::Up) or
    /// [`FingerPhase::Cancel`](crate::FingerPhase::Cancel), unless the avionics are switched
    /// off or exchanged under it.
    fn touch_screen(
        &mut self,
        _avionics: &mut dyn InstalledAvionics,
        _touch: ScreenTouch<'_>,
    ) -> bool {
        false
    }

    /// Turns the knob at the window's pixel `at_px` by `notches`, clockwise positive.
    /// Returns whether the panel is there.
    fn turn(&mut self, avionics: &mut dyn InstalledAvionics, at_px: [f64; 2], notches: f64)
    -> bool;

    /// Takes the next of its sizes.
    fn next_size(&mut self) {}

    /// Whether nothing of the outside view is left beside it.
    fn fills_window(&self) -> bool {
        false
    }

    /// Lets go of the maps it was given: the app builds its own anew, and
    /// `PanelFrame::maps` has others in the next frame.
    fn drop_maps(&mut self) {}

    /// Whether another device shows the panel now, so that the app goes on while its window
    /// is out of sight.
    fn shown_elsewhere(&self) -> bool {
        false
    }
}

/// A set of avionics that has power, for its panel.
pub struct Unit<'a> {
    /// Which set it is of all that have been switched on: another number is another set, and
    /// no two sets have the same. A flight that is taken back or forth in its history can
    /// bring a set back that had lost its power. It has its old number then, and is that set
    /// as it was at the moment the flight returns to.
    pub number: u32,
    /// The avionics.
    pub avionics: &'a mut dyn InstalledAvionics,
}
