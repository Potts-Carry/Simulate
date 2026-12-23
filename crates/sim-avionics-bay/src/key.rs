//! Keys of the keyboard that stand for knobs and buttons of a panel.

/// What a key does on a set of avionics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelKey {
    /// Engages the autopilot, or disengages it.
    Autopilot,
    /// Turns the selected heading one step to the left.
    HeadingLeft,
    /// Turns the selected heading one step to the right.
    HeadingRight,
    /// Selects the present heading.
    HeadingSync,
    /// Turns the altimeter setting one click down.
    BaroDown,
    /// Turns the altimeter setting one click up.
    BaroUp,
    /// Sets the altimeter to the pressure of the field below.
    BaroLocal,
}
