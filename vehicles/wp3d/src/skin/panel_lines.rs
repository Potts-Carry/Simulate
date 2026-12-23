//! Lockheed Model 185/285 (P-3 / WP-3D Orion) structural panel breaks in
//! factory drawing units:
//! - Fuselage circumferential frame joints (`FS 162..1365`), longitudinal skin
//!   lap seams, inspection hatches, overwing exits, and port plug cabin door
//! - Wing spar lines (`0.11c`, `0.15c`, `0.42c`, `0.68c`, `0.78c`), spanwise
//!   rib/plank breaks, and integral fuel-tank access doors
//! - Horizontal & vertical tail spars, thermal anti-ice seams, and rib joints
//! - Allison `T56-A-14` overwing QEC nacelle cowling breaks & Dzus latch seams.

use crate::cabin_contract::PORT_ENTRY_DOOR_FS_IN;

/// Fuselage side panel lines: `[fs_in, wl_in]` (inches).
pub(crate) const FUSELAGE_SIDE: &[&[[f32; 2]]] = &[
    // Major circumferential structural ring / frame seams.
    &[[162.0, 92.0], [162.0, 170.0]],
    &[[195.0, 86.0], [195.0, 194.0]],
    &[[245.0, 82.0], [245.0, 215.0]],
    &[[295.0, 82.0], [295.0, 218.0]],
    &[[355.0, 82.0], [355.0, 218.0]],
    &[[415.0, 82.0], [415.0, 218.0]],
    &[[475.0, 82.0], [475.0, 218.0]],
    &[[535.0, 82.0], [535.0, 218.0]],
    &[[571.2, 82.0], [571.2, 218.0]], // Forward main wing ring
    &[[635.0, 82.0], [635.0, 218.0]],
    &[[695.1, 82.0], [695.1, 218.0]], // Aft main wing ring
    &[[755.0, 82.0], [755.0, 218.0]],
    &[[815.0, 82.0], [815.0, 218.0]],
    &[[880.0, 82.0], [880.0, 218.0]],
    &[[950.0, 88.0], [950.0, 218.0]], // Aft pressure bulkhead
    &[[1020.0, 98.0], [1020.0, 217.5]],
    &[[1090.0, 110.0], [1090.0, 216.0]],
    &[[1165.0, 124.0], [1165.0, 213.0]],
    &[[1240.0, 143.0], [1240.0, 208.0]], // TDR tail cone mounting collar
    &[[1365.0, 150.0], [1365.0, 204.5]], // TDR ogive cap seam
    // Longitudinal skin lap joints along fuselage stringer waterlines.
    &[
        [162.0, 96.0],
        [880.0, 96.0],
        [1030.0, 109.0],
        [1240.0, 150.0],
    ],
    &[
        [162.0, 118.0],
        [880.0, 118.0],
        [1030.0, 127.0],
        [1240.0, 160.0],
    ],
    &[
        [195.0, 170.0],
        [880.0, 170.0],
        [1030.0, 173.0],
        [1240.0, 184.0],
    ],
    &[
        [215.0, 201.0],
        [880.0, 201.0],
        [1030.0, 201.0],
        [1240.0, 199.0],
    ],
    // Forward avionics & electrical service bay inspection panels.
    &[
        [210.0, 100.0],
        [240.0, 100.0],
        [240.0, 124.0],
        [210.0, 124.0],
        [210.0, 100.0],
    ],
    &[
        [255.0, 98.0],
        [285.0, 98.0],
        [285.0, 122.0],
        [255.0, 122.0],
        [255.0, 98.0],
    ],
    // Aft dropsonde / AXBT service inspection hatch.
    &[
        [812.0, 88.0],
        [848.0, 88.0],
        [848.0, 106.0],
        [812.0, 106.0],
        [812.0, 88.0],
    ],
];

/// A door or hatch in the fuselage side, with a gap around it wide enough to read at a distance.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DoorGap {
    /// `-1` for port, `1` for starboard.
    pub(crate) side: i32,
    /// Fore and aft edges, inches.
    pub(crate) fs_in: [f32; 2],
    /// Lower and upper edges, inches.
    pub(crate) wl_in: [f32; 2],
}

/// Doors and emergency exits: the port entry door, both overwing exits, and the port cockpit
/// escape hatch around the small round window (`ext_09` close-up).
pub(crate) const DOOR_GAPS: [DoorGap; 4] = [
    DoorGap {
        side: -1,
        fs_in: [PORT_ENTRY_DOOR_FS_IN.0, PORT_ENTRY_DOOR_FS_IN.1],
        wl_in: [126.0, 198.0],
    },
    DoorGap {
        side: -1,
        fs_in: [708.0, 728.0],
        wl_in: [142.0, 178.0],
    },
    DoorGap {
        side: 1,
        fs_in: [613.0, 633.0],
        wl_in: [142.0, 178.0],
    },
    DoorGap {
        side: -1,
        fs_in: [243.8, 261.0],
        wl_in: [169.4, 188.8],
    },
];

/// Fuselage upper crown & ventral keel panel breaks: `[fs_in, bl_in]` (inches).
pub(crate) const FUSELAGE_TOP: &[&[[f32; 2]]] = &[
    &[[195.0, -40.0], [195.0, 40.0]],
    &[[245.0, -56.0], [245.0, 56.0]],
    &[[295.0, -60.0], [295.0, 60.0]],
    &[[355.0, -62.0], [355.0, 62.0]],
    &[[415.0, -62.0], [415.0, 62.0]],
    &[[475.0, -62.0], [475.0, 62.0]],
    &[[535.0, -62.0], [535.0, 62.0]],
    &[[571.2, -62.0], [571.2, 62.0]],
    &[[635.0, -62.0], [635.0, 62.0]],
    &[[695.1, -62.0], [695.1, 62.0]],
    &[[755.0, -62.0], [755.0, 62.0]],
    &[[840.0, -62.0], [840.0, 62.0]],
    &[[950.0, -58.0], [950.0, 58.0]],
    &[[1090.0, -42.0], [1090.0, 42.0]],
    &[[1240.0, -24.0], [1240.0, 24.0]],
    // Longitudinal crown stringer seams.
    &[[215.0, -18.0], [1090.0, -18.0]],
    &[[215.0, 18.0], [1090.0, 18.0]],
    &[[245.0, -42.0], [960.0, -42.0]],
    &[[245.0, 42.0], [960.0, 42.0]],
    // Cockpit overhead ditching hatch (FS 216..242, BL ±14).
    &[
        [216.0, -14.0],
        [242.0, -14.0],
        [242.0, 14.0],
        [216.0, 14.0],
        [216.0, -14.0],
    ],
];

/// Wing panel lines: `[unsigned_bl_in, chord_fraction]` (mirrored port & starboard).
pub(crate) const WING_HALF: &[&[[f32; 2]]] = &[
    // Spanwise spars & thermal anti-ice leading-edge joint.
    &[[65.0, 0.11], [585.0, 0.11]], // Thermal anti-ice leading edge seam
    &[[65.0, 0.15], [585.0, 0.15]], // Front main spar (FS 571.2)
    &[[65.0, 0.42], [575.0, 0.42]], // Mid-box wing plank joint
    &[[65.0, 0.68], [575.0, 0.68]], // Rear main spar
    &[[65.0, 0.78], [575.0, 0.78]], // Flap / aileron cove line
    // Chordwise structural ribs & outer wing splice stations.
    &[[65.0, 0.0], [65.0, 1.0]], // Dihedral break / wing root splice
    &[[125.0, 0.0], [125.0, 1.0]],
    &[[187.0, 0.0], [187.0, 1.0]], // Inboard nacelle centerline
    &[[254.3, 0.0], [254.3, 1.0]], // Wing MAC rib
    &[[310.0, 0.0], [310.0, 1.0]],
    &[[357.2, 0.0], [357.2, 1.0]], // Outboard nacelle centerline
    &[[383.0, 0.0], [383.0, 1.0]], // Flap / aileron break rib
    &[[445.0, 0.0], [445.0, 1.0]],
    &[[515.0, 0.0], [515.0, 1.0]],
    &[[575.0, 0.0], [575.0, 1.0]], // Wingtip cap splice
    // Integral fuel-tank inspection hatches along center box.
    &[
        [92.0, 0.24],
        [110.0, 0.24],
        [110.0, 0.36],
        [92.0, 0.36],
        [92.0, 0.24],
    ],
    &[
        [220.0, 0.24],
        [240.0, 0.24],
        [240.0, 0.36],
        [220.0, 0.36],
        [220.0, 0.24],
    ],
    &[
        [276.0, 0.24],
        [296.0, 0.24],
        [296.0, 0.36],
        [276.0, 0.36],
        [276.0, 0.24],
    ],
    &[
        [405.0, 0.24],
        [425.0, 0.24],
        [425.0, 0.36],
        [405.0, 0.36],
        [405.0, 0.24],
    ],
    &[
        [470.0, 0.25],
        [490.0, 0.25],
        [490.0, 0.37],
        [470.0, 0.37],
        [470.0, 0.25],
    ],
];

/// Horizontal stabilizer panel breaks: `[unsigned_bl_in, chord_fraction]`.
pub(crate) const HTAIL_HALF: &[&[[f32; 2]]] = &[
    &[[32.0, 0.11], [250.0, 0.11]],
    &[[32.0, 0.30], [250.0, 0.30]],
    &[[32.0, 0.66], [250.0, 0.66]],
    &[[32.0, 0.0], [32.0, 1.0]],
    &[[85.0, 0.0], [85.0, 1.0]],
    &[[140.0, 0.0], [140.0, 1.0]],
    &[[195.0, 0.0], [195.0, 1.0]],
    &[[242.0, 0.0], [242.0, 1.0]],
];

/// Vertical fin panel breaks: `[wl_in, chord_fraction]`.
pub(crate) const VTAIL_SIDE: &[&[[f32; 2]]] = &[
    &[[215.0, 0.11], [408.0, 0.11]],
    &[[215.0, 0.28], [408.0, 0.28]],
    &[[215.0, 0.58], [408.0, 0.58]],
    &[[235.0, 0.0], [235.0, 1.0]],
    &[[275.0, 0.0], [275.0, 1.0]],
    &[[315.0, 0.0], [315.0, 1.0]],
    &[[355.0, 0.0], [355.0, 1.0]],
    &[[392.0, 0.0], [392.0, 1.0]],
    &[[409.0, 0.0], [409.0, 1.0]],
];

/// Allison `T56-A-14` nacelle QEC cowling breaks in local `(fs_in, wl_offset_from_thrust_in)`.
/// Every line in this table receives Dzus cowling fastener rows.
pub(crate) const NACELLE_LOCAL: &[&[[f32; 2]]] = &[
    // Curved split between the removable engine cowl and the fixed wing fairing (`ext_09`).
    &[
        [536.0, 34.0],
        [530.0, 20.0],
        [521.0, 2.0],
        [509.0, -14.0],
        [492.0, -28.0],
    ],
    &[[470.0, 11.0], [530.0, 14.0]],  // Upper cowl latch line
    &[[605.0, -30.0], [605.0, 30.0]], // Wing fairing break
];
