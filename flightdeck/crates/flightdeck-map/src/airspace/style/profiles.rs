//! Compile-time selectable underside and side-wall shading profiles for FlightDeck airspace shells.

/// Compile-time selectable shading profile for exposed Class B and Class C undersides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AirspaceUndersideProfile {
    /// Distance-adaptive LOD fine hexagonal hairline mesh with center micro-dots.
    SoftHex,
    /// Fixed-scale world-anchored hexagonal honeycomb mesh.
    HexMesh,
    /// Sparse hex-lattice micro-dots with minimal occlusion.
    StippleDots,
    /// Avionics `+` crosshair micro-ticks with distance fade.
    CrosshairTicks,
    /// Legacy world-anchored orthogonal square grid.
    SquareGrid,
    /// Uniform translucent floor without surface patterning.
    Plain,
}

impl AirspaceUndersideProfile {
    /// Compile-time default underside profile used by FlightDeck charts and synthetic vision.
    pub const DEFAULT: Self = Self::SoftHex;

    /// Returns the MapLibre `fill-extrusion-translucent-profile` value, or `None` for plain fill.
    #[must_use]
    pub const fn as_maplibre_profile(self) -> Option<&'static str> {
        match self {
            Self::SoftHex => Some("underside-soft-hex"),
            Self::HexMesh => Some("underside-hex"),
            Self::StippleDots => Some("underside-dots"),
            Self::CrosshairTicks => Some("underside-cross"),
            Self::SquareGrid => Some("underside-grid"),
            Self::Plain => None,
        }
    }
}

/// Compile-time selectable shading profile for closed-top translucent airspace side walls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AirspaceWallProfile {
    /// Distance-adaptive LOD fine hexagonal hairline mesh with center micro-dots.
    SoftHex,
    /// Evenly spaced vertical glass-like ribs along wall segments.
    VerticalRibs,
    /// Horizontal `500 ft` / `1,000 ft` MSL altitude contour lines across walls.
    AltitudeTicks,
    /// Highlighted top/bottom edge collar bands with hollowed-out centers.
    EdgeBand,
    /// Uniform translucent fill on vertical side walls.
    Flat,
}

impl AirspaceWallProfile {
    /// Compile-time default side-wall profile used by closed-top airspace volumes.
    pub const DEFAULT: Self = Self::SoftHex;

    /// Returns the MapLibre `fill-extrusion-wall-profile` value, or `None` for flat walls.
    #[must_use]
    pub const fn as_maplibre_profile(self) -> Option<&'static str> {
        match self {
            Self::SoftHex => Some("soft-hex"),
            Self::VerticalRibs => Some("vertical-ribs"),
            Self::AltitudeTicks => Some("altitude-ticks"),
            Self::EdgeBand => Some("edge-band"),
            Self::Flat => None,
        }
    }
}
