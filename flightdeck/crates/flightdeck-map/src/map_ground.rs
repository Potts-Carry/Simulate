//! What the map is drawn on, and the tone of the controls over it.
//!
//! All controls that float over the map have one look at a time. It follows the kind of map and not
//! each bright or dark spot under a button, so that the controls do not change while the map moves.

/// What lies under everything else on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapGround {
    /// The plain dark map.
    Dark,
    /// Shaded relief.
    Relief,
    /// Pictures from above.
    Photo,
    /// A chart as it is printed.
    Chart,
    /// Another planet.
    Planet,
    /// The view from the aircraft.
    Outlook,
}

impl MapGround {
    /// What the map of the Earth shows with these choices of layers, by the names that the layers
    /// are saved with. A chart covers the surface below it.
    #[must_use]
    pub fn of_layers(base_surface: &str, chart_overlay: &str) -> Self {
        match (chart_overlay, base_surface) {
            ("vfr" | "ifrLow" | "ifrHigh", _) => Self::Chart,
            (_, "satellite") => Self::Photo,
            (_, "terrain") => Self::Relief,
            _ => Self::Dark,
        }
    }

    /// Whether it is light, where there is data for it. A chart ends in a dark sea.
    const fn is_paper(self) -> bool {
        matches!(self, Self::Chart | Self::Relief)
    }
}

/// How bright a map on paper has to be for light controls, from 0 to 1, and how bright it has to
/// stay. Between them nothing changes, so a map that is neither does not make the controls flicker.
const BECOMES_LIGHT: f64 = 0.58;
const STAYS_LIGHT: f64 = 0.42;

/// How the controls over the map look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlsTone {
    /// Clear, with white signs, over a map that is dark everywhere.
    Dark,
    /// Clear and shaded, with white signs, over a map that has bright places. Without the shade small
    /// white text cannot be read over sand, ice or paper.
    Shaded,
    /// Light, with dark signs, over bright paper.
    Light,
}

/// How the controls over the map look, which looked like `now` until here.
///
/// `brightness` is how bright the drawn map is where controls stand, from 0 to 1. It counts only for
/// a map on paper: a picture from above is bright in one place and dark in the next.
#[must_use]
pub fn controls_tone(ground: MapGround, brightness: f64, now: ControlsTone) -> ControlsTone {
    let least = if now == ControlsTone::Light {
        STAYS_LIGHT
    } else {
        BECOMES_LIGHT
    };
    if ground.is_paper() && brightness > least {
        ControlsTone::Light
    } else if ground == MapGround::Dark {
        ControlsTone::Dark
    } else {
        ControlsTone::Shaded
    }
}

#[cfg(test)]
mod tests;
