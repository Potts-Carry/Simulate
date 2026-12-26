//! Station-calibrated WP-3D fuselage sections, dorsal fin profile, Allison `T56-A-14`
//! nacelle specifications.

use crate::drawing::{
    INBOARD_NACELLE_BL_IN, INBOARD_PROP_FS_IN, INBOARD_THRUST_WL_IN, OUTBOARD_NACELLE_BL_IN,
    OUTBOARD_PROP_FS_IN, OUTBOARD_THRUST_WL_IN,
};

/// Fuselage cross-section station in factory inches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FuselageStation {
    /// Fuselage station aft of datum, inches.
    pub fs_in: f32,
    /// Maximum lateral half-width (`BL`), inches.
    pub half_width_in: f32,
    /// Upper crown waterline, inches.
    pub upper_wl_in: f32,
    /// Lower keel waterline, inches.
    pub lower_wl_in: f32,
    /// Section vertical centre waterline, inches.
    pub center_wl_in: f32,
}

/// Station-calibrated WP-3D fuselage mould line from nose radome (`FS 105`) to TDR tip (`FS 1441`).
///
/// The nose (`FS 105..310`) is one fit to the outlines, radome seam, and windshield corners in
/// `ext_02`, `ext_03`, `ext_04`, and `ext_06`, with the apex held at the sourced `FS 105`.
/// The aft belly and tail cone (`FS 880..1441`) follow the two beam-on photographs
/// `ext_14` (port) and `ext_01` (starboard), which agree within 3 in.
pub const FUSELAGE_STATIONS: &[FuselageStation] = &[
    FuselageStation {
        fs_in: 105.0,
        half_width_in: 0.0,
        upper_wl_in: 130.5,
        lower_wl_in: 130.5,
        center_wl_in: 130.5,
    },
    FuselageStation {
        fs_in: 106.0,
        half_width_in: 4.6,
        upper_wl_in: 134.0,
        lower_wl_in: 126.3,
        center_wl_in: 130.4,
    },
    FuselageStation {
        fs_in: 108.5,
        half_width_in: 9.0,
        upper_wl_in: 137.3,
        lower_wl_in: 121.8,
        center_wl_in: 130.4,
    },
    FuselageStation {
        fs_in: 112.0,
        half_width_in: 13.0,
        upper_wl_in: 141.5,
        lower_wl_in: 118.2,
        center_wl_in: 130.5,
    },
    FuselageStation {
        fs_in: 118.0,
        half_width_in: 19.3,
        upper_wl_in: 147.8,
        lower_wl_in: 114.5,
        center_wl_in: 130.7,
    },
    FuselageStation {
        fs_in: 125.0,
        half_width_in: 24.6,
        upper_wl_in: 153.7,
        lower_wl_in: 110.7,
        center_wl_in: 131.0,
    },
    FuselageStation {
        fs_in: 135.0,
        half_width_in: 29.3,
        upper_wl_in: 159.8,
        lower_wl_in: 106.3,
        center_wl_in: 131.4,
    },
    FuselageStation {
        fs_in: 145.0,
        half_width_in: 34.2,
        upper_wl_in: 164.4,
        lower_wl_in: 102.4,
        center_wl_in: 132.0,
    },
    FuselageStation {
        fs_in: 158.0,
        half_width_in: 38.0,
        upper_wl_in: 169.6,
        lower_wl_in: 98.2,
        center_wl_in: 132.8,
    },
    FuselageStation {
        fs_in: 172.0,
        half_width_in: 40.0,
        upper_wl_in: 174.8,
        lower_wl_in: 94.6,
        center_wl_in: 133.6,
    },
    FuselageStation {
        fs_in: 181.0,
        half_width_in: 41.7,
        upper_wl_in: 177.8,
        lower_wl_in: 92.6,
        center_wl_in: 135.2,
    },
    FuselageStation {
        fs_in: 195.0,
        half_width_in: 46.4,
        upper_wl_in: 195.3,
        lower_wl_in: 89.8,
        center_wl_in: 138.8,
    },
    FuselageStation {
        fs_in: 215.0,
        half_width_in: 53.0,
        upper_wl_in: 209.5,
        lower_wl_in: 86.2,
        center_wl_in: 143.0,
    },
    FuselageStation {
        fs_in: 245.0,
        half_width_in: 59.2,
        upper_wl_in: 214.9,
        lower_wl_in: 83.4,
        center_wl_in: 148.6,
    },
    FuselageStation {
        fs_in: 265.0,
        half_width_in: 63.0,
        upper_wl_in: 216.7,
        lower_wl_in: 82.8,
        center_wl_in: 149.6,
    },
    FuselageStation {
        fs_in: 310.0,
        half_width_in: 67.2,
        upper_wl_in: 217.8,
        lower_wl_in: 82.2,
        center_wl_in: 150.0,
    },
    FuselageStation {
        fs_in: 340.0,
        half_width_in: 68.0,
        upper_wl_in: 218.0,
        lower_wl_in: 82.0,
        center_wl_in: 150.0,
    },
    FuselageStation {
        fs_in: 571.2,
        half_width_in: 68.0,
        upper_wl_in: 218.0,
        lower_wl_in: 82.0,
        center_wl_in: 150.0,
    },
    FuselageStation {
        fs_in: 695.1,
        half_width_in: 68.0,
        upper_wl_in: 218.0,
        lower_wl_in: 82.0,
        center_wl_in: 150.0,
    },
    FuselageStation {
        fs_in: 880.0,
        half_width_in: 68.0,
        upper_wl_in: 218.0,
        lower_wl_in: 82.4,
        center_wl_in: 150.0,
    },
    FuselageStation {
        fs_in: 930.0,
        half_width_in: 67.0,
        upper_wl_in: 218.0,
        lower_wl_in: 86.6,
        center_wl_in: 152.0,
    },
    FuselageStation {
        fs_in: 980.0,
        half_width_in: 63.8,
        upper_wl_in: 217.8,
        lower_wl_in: 91.6,
        center_wl_in: 154.7,
    },
    FuselageStation {
        fs_in: 1030.0,
        half_width_in: 58.6,
        upper_wl_in: 217.3,
        lower_wl_in: 99.6,
        center_wl_in: 158.4,
    },
    FuselageStation {
        fs_in: 1075.0,
        half_width_in: 52.6,
        upper_wl_in: 216.5,
        lower_wl_in: 107.2,
        center_wl_in: 161.8,
    },
    FuselageStation {
        fs_in: 1117.0,
        half_width_in: 46.8,
        upper_wl_in: 215.3,
        lower_wl_in: 114.8,
        center_wl_in: 165.0,
    },
    FuselageStation {
        fs_in: 1160.0,
        half_width_in: 40.6,
        upper_wl_in: 213.2,
        lower_wl_in: 123.4,
        center_wl_in: 168.3,
    },
    FuselageStation {
        fs_in: 1185.8,
        half_width_in: 36.6,
        upper_wl_in: 211.4,
        lower_wl_in: 129.4,
        center_wl_in: 170.4,
    },
    FuselageStation {
        fs_in: 1216.0,
        half_width_in: 31.8,
        upper_wl_in: 209.4,
        lower_wl_in: 136.6,
        center_wl_in: 173.0,
    },
    FuselageStation {
        fs_in: 1240.0,
        half_width_in: 28.6,
        upper_wl_in: 207.8,
        lower_wl_in: 143.4,
        center_wl_in: 175.6,
    },
    FuselageStation {
        fs_in: 1271.0,
        half_width_in: 27.4,
        upper_wl_in: 206.6,
        lower_wl_in: 147.2,
        center_wl_in: 176.9,
    },
    FuselageStation {
        fs_in: 1310.0,
        half_width_in: 26.9,
        upper_wl_in: 205.4,
        lower_wl_in: 148.6,
        center_wl_in: 177.0,
    },
    FuselageStation {
        fs_in: 1365.0,
        half_width_in: 26.2,
        upper_wl_in: 203.2,
        lower_wl_in: 150.8,
        center_wl_in: 177.0,
    },
    FuselageStation {
        fs_in: 1388.0,
        half_width_in: 22.9,
        upper_wl_in: 199.0,
        lower_wl_in: 153.4,
        center_wl_in: 176.2,
    },
    FuselageStation {
        fs_in: 1403.0,
        half_width_in: 17.2,
        upper_wl_in: 192.2,
        lower_wl_in: 159.2,
        center_wl_in: 175.7,
    },
    FuselageStation {
        fs_in: 1417.0,
        half_width_in: 11.0,
        upper_wl_in: 186.0,
        lower_wl_in: 164.6,
        center_wl_in: 175.3,
    },
    FuselageStation {
        fs_in: 1432.0,
        half_width_in: 4.2,
        upper_wl_in: 179.0,
        lower_wl_in: 171.0,
        center_wl_in: 175.0,
    },
    FuselageStation {
        fs_in: 1441.0,
        half_width_in: 0.0,
        upper_wl_in: 175.0,
        lower_wl_in: 175.0,
        center_wl_in: 175.0,
    },
];

/// Dorsal fin fairing leading edge `[fs_in, wl_in]`: one concave curve from the cabin roof
/// to a tangent with the straight fin leading edge near `WL 360` (`user_01`, `ext_14`).
pub const DORSAL_FIN_PROFILE: &[[f32; 2]] = &[
    [896.0, 217.8],
    [933.0, 224.0],
    [973.0, 233.0],
    [1003.0, 239.0],
    [1032.0, 246.0],
    [1052.0, 251.4],
    [1070.0, 257.8],
    [1086.0, 266.2],
    [1100.0, 276.0],
    [1111.0, 285.0],
    [1120.5, 295.0],
    [1129.0, 306.5],
    [1136.7, 318.5],
    [1143.9, 331.0],
    [1151.6, 345.0],
    [1158.9, 360.0],
];

/// Station definition of one Allison `T56-A-14` overwing turboprop nacelle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NacelleSpec {
    /// Engine index `0..=3` corresponding to P-3 Engines #1..#4 (port-to-starboard).
    pub engine_index: usize,
    /// USD path suffix (`Prop1`..`Prop4`).
    pub prop_name: &'static str,
    /// Spanwise buttline, inches (`-` port, `+` starboard).
    pub bl_in: f32,
    /// Station of the blunt spinner nose, inches.
    pub spinner_tip_fs_in: f32,
    /// Propeller blade plane station, inches.
    pub prop_disk_fs_in: f32,
    /// Thrust line waterline, inches.
    pub thrust_wl_in: f32,
    /// Maximum cowling width, inches.
    pub max_width_in: f32,
    /// Maximum cowling height including chin oil cooler, inches.
    pub max_height_in: f32,
    /// Overwing jet exhaust tailpipe exit station, inches.
    pub exhaust_exit_fs_in: f32,
    /// Overwing jet exhaust exit waterline, inches.
    pub exhaust_wl_in: f32,
    /// Whether this nacelle houses a main landing-gear bay (#2 and #3).
    pub houses_main_gear: bool,
}

/// All four Allison `T56-A-14` nacelle definitions ordered left-to-right (Engines #1..#4).
pub const NACELLE_SPECS: [NacelleSpec; 4] = [
    NacelleSpec {
        engine_index: 0,
        prop_name: "Prop1",
        bl_in: -OUTBOARD_NACELLE_BL_IN,
        spinner_tip_fs_in: 407.0,
        prop_disk_fs_in: OUTBOARD_PROP_FS_IN,
        thrust_wl_in: OUTBOARD_THRUST_WL_IN,
        max_width_in: 44.0,
        max_height_in: 54.0,
        exhaust_exit_fs_in: 707.0,
        exhaust_wl_in: 142.8,
        houses_main_gear: false,
    },
    NacelleSpec {
        engine_index: 1,
        prop_name: "Prop2",
        bl_in: -INBOARD_NACELLE_BL_IN,
        spinner_tip_fs_in: 401.0,
        prop_disk_fs_in: INBOARD_PROP_FS_IN,
        thrust_wl_in: INBOARD_THRUST_WL_IN,
        max_width_in: 47.0,
        max_height_in: 58.0,
        exhaust_exit_fs_in: 757.0,
        exhaust_wl_in: 128.6,
        houses_main_gear: true,
    },
    NacelleSpec {
        engine_index: 2,
        prop_name: "Prop3",
        bl_in: INBOARD_NACELLE_BL_IN,
        spinner_tip_fs_in: 401.0,
        prop_disk_fs_in: INBOARD_PROP_FS_IN,
        thrust_wl_in: INBOARD_THRUST_WL_IN,
        max_width_in: 47.0,
        max_height_in: 58.0,
        exhaust_exit_fs_in: 757.0,
        exhaust_wl_in: 128.6,
        houses_main_gear: true,
    },
    NacelleSpec {
        engine_index: 3,
        prop_name: "Prop4",
        bl_in: OUTBOARD_NACELLE_BL_IN,
        spinner_tip_fs_in: 407.0,
        prop_disk_fs_in: OUTBOARD_PROP_FS_IN,
        thrust_wl_in: OUTBOARD_THRUST_WL_IN,
        max_width_in: 44.0,
        max_height_in: 54.0,
        exhaust_exit_fs_in: 707.0,
        exhaust_wl_in: 142.8,
        houses_main_gear: false,
    },
];
