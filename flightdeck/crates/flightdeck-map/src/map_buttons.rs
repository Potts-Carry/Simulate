//! Which buttons the map shows below the ones that are always there, and what a tap on them does.
//!
//! A flat map with north at the top shows none of them. A button comes when there is something to
//! undo and goes when it is undone, so that the buttons on the screen say how the map lies.

/// A map that leans less than this is laid flat when the fingers leave it, so it counts as flat.
pub const LEAST_LEAN_DEG: f64 = 6.0;
/// North within this of the top of the screen is at the top.
const NORTH_WITHIN_DEG: f64 = 0.5;
/// From this zoom on single buildings can be told apart, and a flat map offers to lean.
const BUILDINGS_ZOOM: f64 = 14.5;
/// The lean that a tap gives.
const LEAN_BY_TAP_DEG: f64 = 60.0;

/// How the map lies, as far as its buttons depend on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapAttitude {
    /// Lean from looking straight down, in degrees. For a map on its way to another lean, that one,
    /// so that a button answers a tap at once.
    pub pitch_deg: f64,
    /// True bearing that points up on the screen now, in degrees. The compass needle shows it, so
    /// the compass stays until the map has turned.
    pub bearing_deg: f64,
    /// Zoom with 512-point tiles.
    pub zoom: f64,
    /// Whether the map turns with the aircraft. North is then at the top only by chance.
    pub turns_with_aircraft: bool,
}

/// The button that changes the lean of the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeanButton {
    /// Lays the map flat.
    LayFlat,
    /// Leans the map over.
    Lean,
}

/// The buttons on the screen, from the top down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapButtons {
    /// The button that changes the lean, when there is one.
    pub lean: Option<LeanButton>,
    /// Whether there is a compass, which turns the map north up.
    pub compass: bool,
}

/// The buttons for a map that lies as `attitude` says.
#[must_use]
pub fn map_buttons(attitude: &MapAttitude) -> MapButtons {
    let lean = if attitude.pitch_deg >= LEAST_LEAN_DEG {
        Some(LeanButton::LayFlat)
    } else if attitude.zoom >= BUILDINGS_ZOOM {
        Some(LeanButton::Lean)
    } else {
        None
    };
    let from_north_deg = (attitude.bearing_deg + 180.0).rem_euclid(360.0) - 180.0;
    MapButtons {
        lean,
        compass: attitude.turns_with_aircraft || from_north_deg.abs() > NORTH_WITHIN_DEG,
    }
}

/// The lean that a tap on the button gives a map that leans by `pitch_deg`: a leaning map lies flat
/// afterwards, and a flat one leans.
#[must_use]
pub fn lean_after_tap_deg(pitch_deg: f64) -> f64 {
    if pitch_deg >= LEAST_LEAN_DEG {
        0.0
    } else {
        LEAN_BY_TAP_DEG
    }
}

/// How the map goes with the aircraft.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapFollow {
    /// It stays where it was put.
    Free,
    /// The aircraft stays in the middle, and north at the top.
    NorthUp,
    /// The aircraft stays in the middle, and its track points up.
    TrackUp,
}

impl MapFollow {
    /// After a tap on the button that finds the aircraft. The first goes to the aircraft with north
    /// up, the next turns the map with it, and one more turns it back. Only a finger that moves the
    /// map lets the aircraft go.
    #[must_use]
    pub const fn after_follow_tap(self) -> Self {
        match self {
            Self::NorthUp => Self::TrackUp,
            Self::Free | Self::TrackUp => Self::NorthUp,
        }
    }

    /// After a tap on the compass, which turns the map north up and keeps the aircraft.
    #[must_use]
    pub const fn after_compass_tap(self) -> Self {
        match self {
            Self::TrackUp => Self::NorthUp,
            Self::Free | Self::NorthUp => self,
        }
    }
}

#[cfg(test)]
mod tests;
