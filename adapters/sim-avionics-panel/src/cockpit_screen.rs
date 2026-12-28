//! Pictures a panel hands over for the screens in the drawn flight deck.

/// A screen of the flight deck that the aircraft's model has room for a picture on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenPlace {
    /// What the model calls it: `pfd_left` for a quad `.../pfd_left/print`, and
    /// `main_display` for the lit area `.../MainDisplay/Screen` of a modelled unit.
    pub name: String,
    /// The width and height a picture for it has to have, pixels.
    pub size_px: [u32; 2],
    /// Whether the crew had it in view in the frame before: from their seat, with the whole
    /// of it within the window, whatever it showed, and dark too. It is `false` for a view
    /// from outside, and before anything was drawn.
    ///
    /// A panel over the window that is the same instrument as this screen leaves its
    /// [`quads`](crate::AvionicsPanel::quads) out as long as this or
    /// [`in_view_ahead`](Self::in_view_ahead) holds. A finger that is down on them then is not
    /// followed any further.
    pub in_view: bool,
    /// Whether the crew would have had it in view in that frame with the head straight ahead,
    /// whichever way it was turned.
    ///
    /// It tells a glance aside, after which the screen is there again, from a view that never
    /// has it: one from outside, or from a seat in a window too narrow for it. What the pilot
    /// glances at is not to be covered with an instrument that is before them already.
    pub in_view_ahead: bool,
}

/// What a panel has for one screen of the flight deck.
#[derive(Debug, Clone, Copy)]
pub struct CockpitScreen<'a> {
    /// The [`ScreenPlace::name`] of the screen. One the aircraft does not have is passed
    /// over.
    pub name: &'a str,
    /// Whether it shows the attitude, the speed and the height to fly by.
    pub primary: bool,
    /// How many steps the avionics behind the screen have taken. When it stands still for
    /// more than a second of the flight, they have stopped, and the screen goes dark: a
    /// picture that is left standing would pass for a live one. While the flight is paused
    /// no time goes by.
    pub steps: u64,
    /// What it shows.
    pub picture: ScreenPicture<'a>,
}

/// What a screen shows.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub enum ScreenPicture<'a> {
    /// Nothing: it has no power, or its avionics know that they have failed.
    Dark,
    /// A picture in memory.
    ///
    /// It must not hold imagery that may only be looked at: cameras aboard see the flight
    /// deck, and what they see is recorded.
    Srgb {
        /// Its width and height, pixels. A picture of another size than the
        /// [`ScreenPlace::size_px`] of its screen is not shown, and the screen is dark.
        size_px: [u32; 2],
        /// Its sRGB pixels, four bytes each, in rows from the top left. The fourth byte
        /// goes unused.
        rgba: &'a [u8],
        /// Another number for every other picture on this screen. While it stays the same
        /// the pixels are not looked at. When several screens change at once, one is drawn
        /// in each frame and the others follow in turn.
        drawing: u64,
    },
    /// A picture on the graphics card. Nothing of it is copied to memory or uploaded, so any
    /// number of screens may change in one frame.
    ///
    /// It must not hold imagery that may only be looked at either.
    ///
    /// The texture is made on [`PanelFrame::device`](crate::PanelFrame::device), with
    /// `TEXTURE_BINDING` among its usages, and has the
    /// [`size_px`](ScreenPlace::size_px) of its screen, one layer and one sample a pixel. Of
    /// its levels the finest is drawn. Its row 0 is the top one. Its bytes are sRGB, the
    /// fourth one unused, in one of the formats `Rgba8UnormSrgb`, `Bgra8UnormSrgb`,
    /// `Rgba8Unorm` and `Bgra8Unorm`. The last two hold the same bytes, as a target that is
    /// drawn on in sRGB without conversion does. A picture whose shader writes linear light
    /// belongs into one of the first two.
    ///
    /// A texture that is not like this, one of another device too, is told in the log and
    /// its screen is dark. A browser learns only later that a texture is of another device,
    /// and leaves the screen as it was. One made with another `wgpu::Instance` cannot be
    /// recognised and must not be handed over.
    Texture {
        /// The picture. What is drawn on it has to be submitted to
        /// [`PanelFrame::queue`](crate::PanelFrame::queue) when it is handed over, and to
        /// stay until the screen has another picture: the app draws from it later in the
        /// frame, and again when the flight deck comes back into sight.
        texture: &'a wgpu::Texture,
        /// Another number for every other picture on this screen, on the same texture or on
        /// another one. While it stays the same the screen is not drawn again.
        drawing: u64,
    },
}
