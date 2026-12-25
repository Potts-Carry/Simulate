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
