//! What works a panel.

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

/// A finger on a screen of the drawn flight deck, or the mouse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenTouch<'a> {
    /// The [`ScreenPlace::name`](crate::ScreenPlace::name) of the screen it was put down on.
    /// It stays that one until the finger is lifted.
    pub screen: &'a str,
    /// Which finger; [`Finger::MOUSE`] for the mouse. Several can be on the screens at once.
    pub id: u64,
    /// What it does.
    pub phase: FingerPhase,
    /// The pixel of the screen's picture it is at, from the top left corner, whichever way the
    /// crew looks at the screen. It is on the picture when the finger is put down. One that
    /// slides off the edge goes on beside the picture: below zero, or from the width or height
    /// up.
    pub at_px: [f64; 2],
}
