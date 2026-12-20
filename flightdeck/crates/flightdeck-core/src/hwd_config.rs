//! Centralized HWD/SSI placement, declutter limits, off-axis traffic cue specs, and shared
//! normalized ownship silhouette polygon serialized to Swift via `flightdeck-ffi`.

use serde::{Deserialize, Serialize};

/// Exact cabin-space anchor `[right, up, -forward]` (m) for `pitch = -25°`, `yaw = +30°`, `d = 0.78 m`.
pub const DEFAULT_SSI_ANCHOR_CABIN_M: [f32; 3] = [0.353_460_04, -0.329_642_24, -0.612_210_75];

const OWNSHIP_BITMAP_HALF_EXTENT: f32 = 15.5;
const OWNSHIP_SILHOUETTE_RAW: [[f32; 2]; 18] = [
    [0.0, -15.5],
    [2.2, -10.5],
    [2.5, -3.5],
    [14.5, 2.5],
    [14.5, 5.2],
    [2.4, 2.2],
    [2.0, 9.8],
    [6.8, 13.0],
    [6.8, 15.0],
    [0.0, 13.2],
    [-6.8, 15.0],
    [-6.8, 13.0],
    [-2.0, 9.8],
    [-2.4, 2.2],
    [-14.5, 5.2],
    [-14.5, 2.5],
    [-2.5, -3.5],
    [-2.2, -10.5],
];

/// Returns the 18-vertex swept ownship silhouette normalized to `[-1, 1]` with nose at `(0, -1)`.
#[must_use]
pub fn default_ownship_silhouette_norm() -> Vec<[f32; 2]> {
    OWNSHIP_SILHOUETTE_RAW
        .iter()
        .map(|&[x, y]| {
            [
                x / OWNSHIP_BITMAP_HALF_EXTENT,
                y / OWNSHIP_BITMAP_HALF_EXTENT,
            ]
        })
        .collect()
}

/// Shared configuration governing cabin-fixed SSI placement, declutter limits, off-axis traffic
/// cues, and ownship silhouette geometry across Rust and Vision Pro / iPad clients.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HwdCockpitConfig {
    /// Cabin-relative elevation angle of the SSI center (`deg`, negative = below eye line).
    pub ssi_pitch_deg: f32,
    /// Cabin-relative azimuth angle of the SSI center (`deg`, positive = right of nose).
    pub ssi_yaw_deg: f32,
    /// Distance from cabin eye reference origin to SSI center (`m`).
    pub ssi_distance_m: f32,
    /// Physical radius of the floating SSI bubble (`m`).
    pub ssi_radius_m: f32,
    /// Horizontal range limit for airspace volumes in the main conformal XR window (`NM`).
    pub airspace_main_max_range_nm: f32,
    /// Vertical separation limit for airspace volumes in the main conformal XR window (`ft`).
    pub airspace_main_max_vertical_ft: f32,
    /// Horizontal range limit for airspace rings rendered inside the floating SSI (`NM`).
    pub airspace_ssi_max_range_nm: f32,
    /// Horizontal range limit for traffic targets in the main conformal XR window (`NM`).
    pub traffic_main_max_range_nm: f32,
    /// Vertical separation limit for traffic targets in the main conformal XR window (`ft`).
    pub traffic_main_max_vertical_ft: f32,
    /// Maximum number of traffic targets displayed in the main conformal XR window.
    pub traffic_main_max_count: usize,
    /// Horizontal range limit for traffic markers inside the floating SSI (`NM`).
    pub traffic_ssi_max_range_nm: f32,
    /// Maximum number of traffic markers displayed inside the floating SSI.
    pub traffic_ssi_max_count: usize,
    /// Horizontal distance limit for deduplicated 3D runway overlays (`m`).
    pub runway_max_range_m: f32,
    /// Maximum number of deduplicated 3D runway overlays emitted per frame.
    pub runway_max_count: usize,
    /// Minimum numeric threat tier (`0=Other, 1=Proximate, 2=TA, 3=RA`) for off-axis chevrons.
    pub off_axis_cue_min_threat: u8,
    /// Normalized screen-space ring radius (`NDC`) for peripheral off-axis traffic chevrons.
    pub off_axis_cue_ring_ndc_radius: f32,
    /// Peripheral off-axis chevron glyph size (`px`).
    pub off_axis_cue_size_px: f32,
    /// Maximum number of simultaneous peripheral off-axis traffic chevrons.
    pub off_axis_cue_max_count: usize,
    /// 18-vertex swept aircraft silhouette normalized to `[-1, 1]`, nose at `(0, -1)`.
    pub ownship_silhouette_norm: Vec<[f32; 2]>,
}

impl Default for HwdCockpitConfig {
    fn default() -> Self {
        Self {
            ssi_pitch_deg: -25.0,
            ssi_yaw_deg: 30.0,
            ssi_distance_m: 0.78,
            ssi_radius_m: 0.175,
            airspace_main_max_range_nm: 15.0,
            airspace_main_max_vertical_ft: 5_000.0,
            airspace_ssi_max_range_nm: 35.0,
            traffic_main_max_range_nm: 10.0,
            traffic_main_max_vertical_ft: 3_000.0,
            traffic_main_max_count: 12,
            traffic_ssi_max_range_nm: 25.0,
            traffic_ssi_max_count: 16,
            runway_max_range_m: 24_000.0,
            runway_max_count: 8,
            off_axis_cue_min_threat: 1,
            off_axis_cue_ring_ndc_radius: 0.78,
            off_axis_cue_size_px: 14.0,
            off_axis_cue_max_count: 3,
            ownship_silhouette_norm: default_ownship_silhouette_norm(),
        }
    }
}

impl HwdCockpitConfig {
    /// Computes the cabin-relative SSI anchor offset `[right, up, -forward]` in metres.
    #[must_use]
    pub fn ssi_anchor_offset_cabin_m(&self) -> [f32; 3] {
        let p = self.ssi_pitch_deg.to_radians();
        let y = self.ssi_yaw_deg.to_radians();
        let d = self.ssi_distance_m;
        let cos_p = libm::cosf(p);
        [
            d * cos_p * libm::sinf(y),
            d * libm::sinf(p),
            -d * cos_p * libm::cosf(y),
        ]
    }
}
