//! Pictures a panel hands over for the screens in the drawn flight deck.

/// A screen of the flight deck that the aircraft's model has room for a picture on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenPlace {
    /// What the model calls it: `pfd_left` for a quad `.../pfd_left/print`, and
    /// `main_display` for the lit area `.../MainDisplay/Screen` of a modelled unit.
    pub name: String,
    /// The width and height a picture for it has to have, pixels.
    pub size_px: [u32; 2],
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
}
