//! The displays and controls of installed avionics, on the screen of the app.

mod cockpit_screen;
mod installed;

use std::any::Any;

use sim_avionics_bay::InstalledAvionics;
use sim_maplibre::SharedMapRuntime;
use sim_render::OverlayQuad;

use crate::cockpit_rig::SafeAreaInsets;
use crate::map_rig::MapLibreRig;

pub use cockpit_screen::{CockpitScreen, ScreenPicture, ScreenPlace};
pub(crate) use installed::InstalledPanels;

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

    /// Follows `finger`, and does what it asks of the `avionics`. Returns whether the finger
    /// is on the panel or was put down there.
    fn touch(&mut self, avionics: &mut dyn InstalledAvionics, finger: Finger) -> bool;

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
    /// [`PanelFrame::maps`] has others in the next frame.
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

/// A finger on the screen, or the mouse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finger {
    /// Which finger; [`Finger::MOUSE`] for the mouse.
    pub id: u64,
    /// What it does.
    pub phase: FingerPhase,
    /// The window's pixel it is at.
    pub at_px: [f64; 2],
}

impl Finger {
    /// The id of the mouse, which no finger has.
    pub const MOUSE: u64 = u64::MAX;
}

/// What a finger does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FingerPhase {
    /// It is put down.
    Down,
    /// It moves on the screen.
    Move,
    /// It is lifted.
    Up,
    /// The system took it away, and it asks for nothing.
    Cancel,
}

/// What a panel is drawn with.
pub struct PanelFrame<'a> {
    /// The device the app draws on.
    pub device: &'a wgpu::Device,
    /// Its queue.
    pub queue: &'a wgpu::Queue,
    /// The window's width and height, physical pixels.
    pub window_px: [u32; 2],
    pub(crate) insets: SafeAreaInsets,
    pub(crate) maps: Option<&'a MapLibreRig>,
    pub(crate) on_earth: bool,
}

impl PanelFrame<'_> {
    /// The margins to keep from the left, top, right and bottom edge, physical pixels, when
    /// `standard_px` would do in a window the system covers no part of: the larger of the
    /// two at each edge.
    #[must_use]
    pub fn margins_px(&self, standard_px: f32) -> [f32; 4] {
        self.insets
            .margins_px(self.window_px.map(|px| px as f32), [standard_px; 4])
    }

    /// The screens in the flight deck of the aircraft last drawn. There are none in one
    /// whose model has no such screens, nor away from the Earth.
    #[must_use]
    pub fn cockpit_screens(&self) -> Vec<ScreenPlace> {
        let maps = self.maps.filter(|_| self.on_earth);
        maps.map(MapLibreRig::screen_places).unwrap_or_default()
    }

    /// What maps of the panel's own are made with; `None` where the app has no maps.
    #[must_use]
    pub fn maps(&self) -> Option<PanelMaps> {
        let maps = self.maps?;
        Some(PanelMaps {
            runtime: maps.runtime().for_open_tiles(),
            offline_dem_zoom: maps.offline_dem_zoom(),
        })
    }
}

/// What a panel makes its own maps with. The engine takes open tiles alone and refuses
/// imagery that may only be looked at. Nothing else a panel or its avionics are given has
/// that imagery either, nor the key or the session it is fetched with: the outside view is
/// the app's alone.
#[derive(Clone)]
pub struct PanelMaps {
    /// The map engine of the app, with its tile workers.
    pub runtime: SharedMapRuntime,
    /// The deepest zoom of the terrain tiles on this disk; `None` where the tiles come over
    /// the network.
    pub offline_dem_zoom: Option<u8>,
}
