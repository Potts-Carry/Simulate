//! What a panel is drawn with.

#[cfg(feature = "maps")]
use sim_maplibre::SharedMapRuntime;

use crate::{SafeAreaInsets, ScreenPlace};

/// What a panel is drawn with.
pub struct PanelFrame<'a> {
    /// The device the app draws on.
    pub device: &'a wgpu::Device,
    /// Its queue.
    pub queue: &'a wgpu::Queue,
    /// The window's width and height, physical pixels.
    pub window_px: [u32; 2],
    insets: SafeAreaInsets,
    screens: Vec<ScreenPlace>,
    #[cfg(feature = "maps")]
    maps: Option<PanelMaps>,
}

impl<'a> PanelFrame<'a> {
    /// A frame for a window of `window_px`, all of it free, in an aircraft without screens
    /// and an app without maps.
    #[must_use]
    pub const fn new(
        device: &'a wgpu::Device,
        queue: &'a wgpu::Queue,
        window_px: [u32; 2],
    ) -> Self {
        Self {
            device,
            queue,
            window_px,
            insets: SafeAreaInsets::NONE,
            screens: Vec::new(),
            #[cfg(feature = "maps")]
            maps: None,
        }
    }

    /// The same in a window the system covers the `insets` of.
    #[must_use]
    pub const fn with_insets(mut self, insets: SafeAreaInsets) -> Self {
        self.insets = insets;
        self
    }

    /// The same in an aircraft whose flight deck has `screens`.
    #[must_use]
    pub fn with_cockpit_screens(mut self, screens: Vec<ScreenPlace>) -> Self {
        self.screens = screens;
        self
    }

    /// The same in an app whose maps `runtime` draws. The panel gets that engine for open
    /// tiles alone. `offline_dem_zoom` is what [`PanelMaps::offline_dem_zoom`] says.
    #[cfg(feature = "maps")]
    #[must_use]
    pub fn with_maps(mut self, runtime: &SharedMapRuntime, offline_dem_zoom: Option<u8>) -> Self {
        self.maps = Some(PanelMaps {
            runtime: runtime.for_open_tiles(),
            offline_dem_zoom,
        });
        self
    }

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
        self.screens.clone()
    }

    /// What maps of the panel's own are made with; `None` where the app has no maps.
    #[cfg(feature = "maps")]
    #[must_use]
    pub fn maps(&self) -> Option<PanelMaps> {
        self.maps.clone()
    }
}

/// What a panel makes its own maps with. The engine takes open tiles alone and refuses
/// imagery that may only be looked at. Nothing else a panel or its avionics are given has
/// that imagery either, nor the key or the session it is fetched with: the outside view is
/// the app's alone.
#[cfg(feature = "maps")]
#[derive(Clone)]
pub struct PanelMaps {
    /// The map engine of the app, with its tile workers.
    pub runtime: SharedMapRuntime,
    /// The deepest zoom of the terrain tiles on this disk; `None` where the tiles come over
    /// the network.
    pub offline_dem_zoom: Option<u8>,
}
