//! Compile-time selectable underside and side-wall patterns for FlightDeck airspace shells.

/// Generic MapLibre per-face pattern parameters paired with a `flightdeck-map` pattern image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FacePatternSpec {
    /// Registered MapLibre style image name (`"airspace-pattern:..."`).
    pub image: &'static str,
    /// Coordinate scale (`[cells_x, cells_y]` on floors; `[cells_u, period_v_m]` on walls).
    pub cells: [f32; 2],
    /// Adaptive multi-octave LOD parameters (`[target_px, max_octaves]`).
    pub lod: [f32; 2],
    /// Shading response (`[base_gain, pattern_gain, highlight_tint, max_alpha]`).
    pub style: [f32; 4],
}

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

    /// Returns generic MapLibre floor-pattern parameters, or `None` for plain translucent fill.
    #[must_use]
    pub const fn pattern_spec(self) -> Option<FacePatternSpec> {
        match self {
            Self::SoftHex => Some(FacePatternSpec {
                image: "airspace-pattern:soft-hex",
                cells: [53_248.0, 30_720.0],
                lod: [95.0, 3.0],
                style: [0.78, 1.45, 0.52, 0.55],
            }),
            Self::HexMesh => Some(FacePatternSpec {
                image: "airspace-pattern:hex-mesh",
                cells: [106_496.0, 61_440.0],
                lod: [0.0, 0.0],
                style: [0.95, 1.55, 0.42, 0.58],
            }),
            Self::StippleDots => Some(FacePatternSpec {
                image: "airspace-pattern:stipple-dots",
                cells: [212_992.0, 122_880.0],
                lod: [0.0, 0.0],
                style: [0.62, 2.60, 0.58, 0.58],
            }),
            Self::CrosshairTicks => Some(FacePatternSpec {
                image: "airspace-pattern:crosshair-ticks",
                cells: [262_144.0, 262_144.0],
                lod: [0.0, 0.0],
                style: [0.66, 2.35, 0.54, 0.58],
            }),
            Self::SquareGrid => Some(FacePatternSpec {
                image: "airspace-pattern:square-grid",
                cells: [262_144.0, 262_144.0],
                lod: [0.0, 0.0],
                style: [1.55, 1.30, 0.48, 0.75],
            }),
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

    /// Returns generic MapLibre wall-pattern parameters, or `None` for flat translucent walls.
    #[must_use]
    pub const fn pattern_spec(self) -> Option<FacePatternSpec> {
        match self {
            Self::SoftHex => Some(FacePatternSpec {
                image: "airspace-pattern:soft-hex",
                cells: [53_248.0, 988.0],
                lod: [95.0, 3.0],
                style: [0.30, 1.05, 0.44, 0.48],
            }),
            Self::VerticalRibs => Some(FacePatternSpec {
                image: "airspace-pattern:vertical-ribs",
                cells: [131_072.0, 0.0],
                lod: [0.0, 0.0],
                style: [0.24, 1.05, 0.38, 0.55],
            }),
            Self::AltitudeTicks => Some(FacePatternSpec {
                image: "airspace-pattern:altitude-ticks",
                cells: [0.0, 304.8],
                lod: [0.0, 0.0],
                style: [0.18, 1.25, 0.45, 0.58],
            }),
            Self::EdgeBand => Some(FacePatternSpec {
                image: "airspace-pattern:edge-band",
                cells: [0.0, 0.0],
                lod: [0.0, 0.0],
                style: [0.12, 1.35, 0.34, 0.60],
            }),
            Self::Flat => None,
        }
    }
}
