//! Asymmetric port and starboard WP-3D cabin window apertures.

/// Fuselage window aperture definition in factory inches (port and starboard are asymmetric).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowAperture {
    /// Stable aperture identifier.
    pub id: &'static str,
    /// Centre fuselage station, inches.
    pub fs_in: f32,
    /// Centre waterline, inches.
    pub wl_in: f32,
    /// Aperture width along `FS`, inches.
    pub width_in: f32,
    /// Aperture height along `WL`, inches.
    pub height_in: f32,
    /// Outward bubble dome protrusion (0 for flat panes/portholes), inches.
    pub bubble_protrusion_in: f32,
    /// Whether the aperture is circular/oval (`true`) or rounded-rectangular (`false`).
    pub oval: bool,
}

/// Port-side (left) WP-3D cabin windows: stations solved jointly from `user_01` and `ext_14`
/// (agreement within 6 in), layout cross-checked against the hangar view `ext_12`.
pub const PORT_CABIN_WINDOWS: &[WindowAperture] = &[
    WindowAperture {
        id: "PortEscapeOval",
        fs_in: 252.4,
        wl_in: 180.3,
        width_in: 10.8,
        height_in: 9.2,
        bubble_protrusion_in: 0.0,
        oval: true,
    },
    WindowAperture {
        id: "PortFwdBubble",
        fs_in: 343.5,
        wl_in: 165.5,
        width_in: 20.5,
        height_in: 23.5,
        bubble_protrusion_in: 4.5,
        oval: true,
    },
    WindowAperture {
        id: "PortMidBubble",
        fs_in: 503.0,
        wl_in: 165.5,
        width_in: 20.5,
        height_in: 23.5,
        bubble_protrusion_in: 4.5,
        oval: true,
    },
    WindowAperture {
        id: "PortCabin1",
        fs_in: 559.5,
        wl_in: 165.0,
        width_in: 14.5,
        height_in: 18.0,
        bubble_protrusion_in: 0.0,
        oval: false,
    },
    WindowAperture {
        id: "PortCabin2",
        fs_in: 644.5,
        wl_in: 165.5,
        width_in: 14.5,
        height_in: 18.0,
        bubble_protrusion_in: 0.0,
        oval: false,
    },
    WindowAperture {
        id: "PortExitLow",
        fs_in: 718.0,
        wl_in: 152.5,
        width_in: 14.5,
        height_in: 18.0,
        bubble_protrusion_in: 0.0,
        oval: false,
    },
    WindowAperture {
        id: "PortCabin3",
        fs_in: 757.0,
        wl_in: 162.5,
        width_in: 14.5,
        height_in: 18.0,
        bubble_protrusion_in: 0.0,
        oval: false,
    },
    WindowAperture {
        id: "PortAftBubble",
        fs_in: 887.0,
        wl_in: 165.5,
        width_in: 20.5,
        height_in: 23.5,
        bubble_protrusion_in: 4.5,
        oval: true,
    },
    WindowAperture {
        id: "PortAftPort",
        fs_in: 1018.0,
        wl_in: 177.5,
        width_in: 9.5,
        height_in: 9.5,
        bubble_protrusion_in: 0.0,
        oval: true,
    },
];

/// Starboard-side (right) WP-3D cabin windows: stations solved from `ext_01` and `ext_08`.
pub const STARBOARD_CABIN_WINDOWS: &[WindowAperture] = &[
    WindowAperture {
        id: "StbdFwdBubble",
        fs_in: 343.5,
        wl_in: 165.5,
        width_in: 20.5,
        height_in: 23.5,
        bubble_protrusion_in: 4.5,
        oval: true,
    },
    WindowAperture {
        id: "StbdCabin1",
        fs_in: 485.5,
        wl_in: 165.5,
        width_in: 14.5,
        height_in: 18.0,
        bubble_protrusion_in: 0.0,
        oval: false,
    },
    WindowAperture {
        id: "StbdCabin2Exit",
        fs_in: 623.0,
        wl_in: 163.0,
        width_in: 14.5,
        height_in: 18.0,
        bubble_protrusion_in: 0.0,
        oval: false,
    },
    WindowAperture {
        id: "StbdCabin3",
        fs_in: 753.0,
        wl_in: 165.5,
        width_in: 14.5,
        height_in: 18.0,
        bubble_protrusion_in: 0.0,
        oval: false,
    },
    WindowAperture {
        id: "StbdAftBubble",
        fs_in: 884.0,
        wl_in: 165.5,
        width_in: 20.5,
        height_in: 23.5,
        bubble_protrusion_in: 4.5,
        oval: true,
    },
    WindowAperture {
        id: "StbdAftPort1",
        fs_in: 965.0,
        wl_in: 167.5,
        width_in: 9.5,
        height_in: 9.5,
        bubble_protrusion_in: 0.0,
        oval: true,
    },
    WindowAperture {
        id: "StbdAftPort2",
        fs_in: 1003.0,
        wl_in: 167.5,
        width_in: 9.5,
        height_in: 9.5,
        bubble_protrusion_in: 0.0,
        oval: true,
    },
];
