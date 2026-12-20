//! Pure-Rust ENU scene frame builder for the Floating 3D `SSI` and `VR Planning` world.

use super::state::{
    SSI_PHYSICAL_RADIUS_M, SSI_WHOLE_EARTH_ZOOM_M_PER_M, SsiClipVolume, SsiMode,
    SsiOrientationMode, SsiState,
};
use crate::hwd_config::HwdCockpitConfig;
use flightdeck_link::planet::PlanetaryReference;
use flightdeck_link::telemetry::{OwnshipState, RouteWaypoint};
use flightdeck_link::traffic::{SOURCE_MASK_PANEL, TrafficDisplayTarget};
use flightdeck_map::airspace::AirspaceRenderVolume;
use serde::{Deserialize, Serialize};
use world_core::{GeodeticPosition, LocalTangentPlane};

/// Projected route waypoint marker inside [`SsiRenderFrame`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SsiWaypointMarker {
    /// Zero-based waypoint index in the active route.
    pub index: usize,
    /// Display waypoint identifier (`"KEWR"`, `"SBJ"`, `"N51"`).
    pub ident: String,
    /// Position in SSI-centered ENU metres (`[east, north, up]`).
    pub enu_m: [f32; 3],
    /// Whether this waypoint is currently selected.
    pub selected: bool,
}

/// Projected ownship marker inside [`SsiRenderFrame`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SsiOwnshipMarker {
    /// Position in SSI-centered ENU metres (`[east, north, up]`).
    pub enu_m: [f32; 3],
    /// True heading or ground track in degrees `[0, 360)`.
    pub heading_true_deg: f32,
    /// Pitch angle in degrees.
    pub pitch_deg: f32,
    /// Roll angle in degrees.
    pub roll_deg: f32,
}

/// Projected traffic target marker inside [`SsiRenderFrame`] (Panel ADS-B prioritized).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SsiTrafficMarker {
    /// Stable track ID from `SurveillanceEngine`.
    pub track_id: u64,
    /// 6-char uppercase ICAO24 hex address.
    pub address_hex: String,
    /// Display callsign or ICAO hex fallback.
    pub callsign: String,
    /// Compact altitude tag (`"+12↑"`, `"FL340"`, `"GND"`).
    pub altitude_tag: String,
    /// Position in SSI-centered ENU metres (`[east, north, up]`).
    pub enu_m: [f32; 3],
    /// Velocity in ENU m/s (`[ve, vn, vu]`).
    pub velocity_enu_mps: [f32; 3],
    /// Optional true track or heading in degrees.
    pub heading_true_deg: Option<f32>,
    /// Numeric threat code (`0 = Other`, `1 = Proximate`, `2 = TA`, `3 = RA`).
    pub threat: u8,
    /// Whether corroborated by installed Garmin panel ADS-B (`SOURCE_MASK_PANEL`).
    pub panel_sourced: bool,
    /// Whether currently selected in the SSI.
    pub selected: bool,
    /// Whether target is on the airport surface.
    pub on_ground: bool,
}

/// Compact projected airspace ring inside [`SsiRenderFrame`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SsiAirspaceRing {
    /// Stable airspace identifier.
    pub airspace_key: String,
    /// Chart display label.
    pub label: String,
    /// RGB tint (`0.0..=1.0`).
    pub rgb: [f32; 3],
    /// Whether the volume is currently active.
    pub active: bool,
    /// Whether ownship is currently inside this volume.
    pub ownship_inside: bool,
    /// Minimum ENU up coordinate (metres relative to SSI center).
    pub floor_m: f32,
    /// Maximum ENU up coordinate (metres relative to SSI center).
    pub ceil_m: f32,
    /// Perimeter rim line segments in SSI-centered ENU metres.
    pub ring_segments_enu_m: Vec<[[f32; 3]; 2]>,
}

/// Complete serializable frame driving Pass 2 floating SSI and Pass 1/3 VR Planning.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SsiRenderFrame {
    /// Effective display mode.
    pub mode: SsiMode,
    /// Target mode during transitions.
    pub target_mode: SsiMode,
    /// Normalized transition progress (`0.0 = FloatingGlobe` .. `1.0 = VrPlanning`).
    pub transition_t: f32,
    /// Whether Pass 1 should render an opaque world environment.
    pub opaque_environment: bool,
    /// Active cabin-space clip volume.
    pub clip_volume: SsiClipVolume,
    /// Cabin-relative anchor offset `[right, up, -forward]` in metres.
    pub anchor_offset_cabin_m: [f32; 3],
    /// Locked physical bubble radius in cabin metres (`0.175 m` -> `35 cm` diameter).
    pub physical_radius_m: f32,
    /// Real-world metres per SSI physical metre.
    pub zoom_scale_m_per_m: f64,
    /// SSI physical metres per real-world metre (`1.0 / zoom_scale_m_per_m`).
    pub meters_per_world_meter: f64,
    /// SSI focus latitude in WGS-84 degrees.
    pub center_lat_deg: f64,
    /// SSI focus longitude in WGS-84 degrees.
    pub center_lon_deg: f64,
    /// SSI focus altitude in metres above datum.
    pub center_alt_m: f64,
    /// Whether focus follows ownship automatically.
    pub follow_ownship: bool,
    /// Independent `NorthUp` / `HeadingUp` base orientation mode.
    pub orientation_mode: SsiOrientationMode,
    /// Combined map bearing in degrees `[0, 360)`.
    pub effective_map_bearing_deg: f32,
    /// True when temporary manual rotation offset is non-zero (`|manual_yaw_offset_deg| > 0.1`).
    pub is_manually_rotated: bool,
    /// True when zoomed inside whole-Earth fit (`zoom_scale_m_per_m < 36_405_764.6`) for soft radial feather.
    pub edge_fade_active: bool,
    /// User orbit/manual yaw offset in degrees.
    pub yaw_offset_deg: f32,
    /// Temporary manual tilt offset in degrees (`[SSI_MIN_TILT_DEG, SSI_MAX_TILT_DEG]`).
    pub manual_tilt_offset_deg: f32,
    /// User orbit tilt in degrees.
    pub tilt_deg: f32,
    /// Highlighted traffic track identifier.
    pub selected_track_id: Option<u64>,
    /// Highlighted route waypoint index.
    pub selected_waypoint_index: Option<usize>,
    /// Route leg line segments in SSI-centered ENU metres.
    pub route_segments_enu_m: Vec<[[f32; 3]; 2]>,
    /// Route waypoint markers in SSI-centered ENU metres.
    pub waypoint_markers: Vec<SsiWaypointMarker>,
    /// Ownship chevron marker when GNSS fix is valid.
    pub ownship_marker: Option<SsiOwnshipMarker>,
    /// Traffic markers prioritized by threat, Panel ADS-B, and range.
    pub traffic_markers: Vec<SsiTrafficMarker>,
    /// Nearby active Class B/C/D/TFR airspace rings.
    pub airspace_rings: Vec<SsiAirspaceRing>,
    /// Geo-referenced d-TPP chart quad corners in SSI-centered ENU metres.
    pub plate_quad_enu_m: Option<[[f32; 3]; 4]>,
}

/// Inputs used to assemble a pure-Rust [`SsiRenderFrame`].
pub struct SsiFrameInput<'a> {
    /// Current SSI state.
    pub state: &'a SsiState,
    /// Declared planetary reference.
    pub planet: &'a PlanetaryReference,
    /// Latest fused ownship state.
    pub ownship: &'a OwnshipState,
    /// Active flight-plan waypoints.
    pub route_waypoints: &'a [RouteWaypoint],
    /// Pre-filtered traffic targets (already XR-suppressed if enabled).
    pub traffic: &'a [TrafficDisplayTarget],
    /// Extruded airspace volumes in ownship-centered ENU metres.
    pub airspaces: &'a [AirspaceRenderVolume],
}

/// Builds a pure-Rust [`SsiRenderFrame`] anchored at `input.state`'s focus point.
#[must_use]
pub fn build_ssi_frame(input: &SsiFrameInput<'_>) -> SsiRenderFrame {
    let st = input.state;
    let origin = GeodeticPosition::wgs84(st.center_lat_deg, st.center_lon_deg, st.center_alt_m);
    let plane = LocalTangentPlane::new(origin).ok();
    let own_enu = ownship_enu_offset(input.ownship, plane.as_ref());
    let ownship_marker = build_ownship_marker(input.ownship, own_enu);
    let (route_segments_enu_m, waypoint_markers) =
        build_route_geometry(input.route_waypoints, st, plane.as_ref());
    let traffic_markers = build_traffic_markers(input.traffic, st, plane.as_ref());
    let airspace_rings = build_airspace_rings(input.airspaces, own_enu.unwrap_or([0.0; 3]));
    let plate_quad_enu_m = st
        .pinned_plate_corners_wgs84
        .and_then(|corners| project_plate_quad(corners, st.center_alt_m, plane.as_ref()));

    let ownship_hdg_deg = ownship_marker.as_ref().map_or(0.0, |m| m.heading_true_deg);
    let base_bearing = match st.orientation_mode {
        SsiOrientationMode::HeadingUp => ownship_hdg_deg,
        SsiOrientationMode::NorthUp => 0.0,
    };
    let effective_map_bearing_deg = (base_bearing + st.manual_yaw_offset_deg).rem_euclid(360.0);

    SsiRenderFrame {
        mode: st.mode,
        target_mode: st.target_mode,
        transition_t: st.transition_t,
        opaque_environment: st.opaque_environment(),
        clip_volume: st.effective_clip_volume(),
        anchor_offset_cabin_m: st.anchor_offset_cabin_m,
        physical_radius_m: SSI_PHYSICAL_RADIUS_M,
        zoom_scale_m_per_m: st.zoom_scale_m_per_m,
        meters_per_world_meter: 1.0 / st.zoom_scale_m_per_m.max(1.0),
        center_lat_deg: st.center_lat_deg,
        center_lon_deg: st.center_lon_deg,
        center_alt_m: st.center_alt_m,
        follow_ownship: st.follow_ownship,
        orientation_mode: st.orientation_mode,
        effective_map_bearing_deg,
        is_manually_rotated: st.manual_yaw_offset_deg.abs() > 0.1,
        edge_fade_active: st.zoom_scale_m_per_m < SSI_WHOLE_EARTH_ZOOM_M_PER_M,
        yaw_offset_deg: st.yaw_offset_deg,
        manual_tilt_offset_deg: st.manual_tilt_offset_deg,
        tilt_deg: st.tilt_deg,
        selected_track_id: st.selected_track_id,
        selected_waypoint_index: st.selected_waypoint_index,
        route_segments_enu_m,
        waypoint_markers,
        ownship_marker,
        traffic_markers,
        airspace_rings,
        plate_quad_enu_m,
    }
}

fn to_enu(plane: Option<&LocalTangentPlane>, lat: f64, lon: f64, alt_m: f64) -> Option<[f32; 3]> {
    let ned = plane?
        .to_ned(GeodeticPosition::wgs84(lat, lon, alt_m))
        .ok()?;
    Some([ned.east_m as f32, ned.north_m as f32, (-ned.down_m) as f32])
}

fn ownship_enu_offset(own: &OwnshipState, plane: Option<&LocalTangentPlane>) -> Option<[f32; 3]> {
    if !own.gnss_valid {
        return None;
    }
    let (lat, lon) = (own.latitude_deg?, own.longitude_deg?);
    let alt = own.camera_height_m().unwrap_or(0.0);
    to_enu(plane, lat, lon, alt)
}

fn build_ownship_marker(own: &OwnshipState, enu_opt: Option<[f32; 3]>) -> Option<SsiOwnshipMarker> {
    let enu_m = enu_opt?;
    let hdg = own
        .true_heading_deg
        .or(own.ground_track_true_deg)
        .or(own.magnetic_heading_deg)
        .unwrap_or(0.0);
    Some(SsiOwnshipMarker {
        enu_m,
        heading_true_deg: hdg.rem_euclid(360.0) as f32,
        pitch_deg: own.pitch_deg.unwrap_or(0.0) as f32,
        roll_deg: own.roll_deg.unwrap_or(0.0) as f32,
    })
}

fn build_route_geometry(
    wps: &[RouteWaypoint],
    st: &SsiState,
    plane: Option<&LocalTangentPlane>,
) -> (Vec<[[f32; 3]; 2]>, Vec<SsiWaypointMarker>) {
    let mut markers = Vec::with_capacity(wps.len());
    let mut segments = Vec::new();
    let mut prev: Option<[f32; 3]> = None;
    for (index, wp) in wps.iter().enumerate() {
        if !wp.has_coords {
            continue;
        }
        let Some(enu_m) = to_enu(plane, wp.latitude_deg, wp.longitude_deg, st.center_alt_m) else {
            continue;
        };
        if let Some(p) = prev {
            segments.push([p, enu_m]);
        }
        prev = Some(enu_m);
        markers.push(SsiWaypointMarker {
            index,
            ident: wp.ident.clone(),
            enu_m,
            selected: st.selected_waypoint_index == Some(index),
        });
    }
    (segments, markers)
}

fn build_traffic_markers(
    traffic: &[TrafficDisplayTarget],
    st: &SsiState,
    plane: Option<&LocalTangentPlane>,
) -> Vec<SsiTrafficMarker> {
    let cfg = HwdCockpitConfig::default();
    let max_range_nm = cfg.traffic_ssi_max_range_nm;
    let mut sorted: Vec<&TrafficDisplayTarget> = traffic
        .iter()
        .filter(|t| !t.ownship_shadow && t.slant_range_nm <= max_range_nm)
        .collect();
    sorted.sort_by(|a, b| {
        b.threat
            .cmp(&a.threat)
            .then_with(|| {
                ((b.source_mask & SOURCE_MASK_PANEL) != 0)
                    .cmp(&((a.source_mask & SOURCE_MASK_PANEL) != 0))
            })
            .then_with(|| a.slant_range_nm.total_cmp(&b.slant_range_nm))
            .then_with(|| a.track_id.cmp(&b.track_id))
    });
    sorted.truncate(cfg.traffic_ssi_max_count);
    let mut out = Vec::with_capacity(sorted.len());
    for t in sorted {
        let Some(enu_m) = to_enu(
            plane,
            t.latitude_deg,
            t.longitude_deg,
            f64::from(t.altitude_msl_m),
        ) else {
            continue;
        };
        out.push(SsiTrafficMarker {
            track_id: t.track_id,
            address_hex: t.address_hex.clone(),
            callsign: t.callsign.clone(),
            altitude_tag: t.altitude_tag.clone(),
            enu_m,
            velocity_enu_mps: t.velocity_enu_mps,
            heading_true_deg: t.track_true_deg,
            threat: t.threat as u8,
            panel_sourced: (t.source_mask & SOURCE_MASK_PANEL) != 0,
            selected: st.selected_track_id == Some(t.track_id),
            on_ground: t.on_ground,
        });
    }
    out
}

fn build_airspace_rings(
    airspaces: &[AirspaceRenderVolume],
    own_shift: [f32; 3],
) -> Vec<SsiAirspaceRing> {
    let max_range_m = HwdCockpitConfig::default().airspace_ssi_max_range_nm * 1_852.0;
    let max_range_sq = max_range_m * max_range_m;
    let [sx, sy, sz] = own_shift;
    let mut out = Vec::new();
    for vol in airspaces {
        if !vol.active {
            continue;
        }
        let mut floor_m = f32::INFINITY;
        let mut ceil_m = f32::NEG_INFINITY;
        let mut min_dist_sq = f32::INFINITY;
        let mut segs = Vec::with_capacity(vol.rim_segments_enu_m.len().min(96));
        for &[[ax, ay, az], [bx, by, bz]] in vol.rim_segments_enu_m.iter().take(96) {
            let pa = [ax + sx, ay + sy, az + sz];
            let pb = [bx + sx, by + sy, bz + sz];
            min_dist_sq = min_dist_sq
                .min(pa[0] * pa[0] + pa[1] * pa[1])
                .min(pb[0] * pb[0] + pb[1] * pb[1]);
            floor_m = floor_m.min(pa[2]).min(pb[2]);
            ceil_m = ceil_m.max(pa[2]).max(pb[2]);
            segs.push([pa, pb]);
        }
        if segs.is_empty() || min_dist_sq > max_range_sq {
            continue;
        }
        out.push(SsiAirspaceRing {
            airspace_key: vol.airspace_key.clone(),
            label: vol.label.clone(),
            rgb: vol.rgb,
            active: vol.active,
            ownship_inside: vol.ownship_inside,
            floor_m,
            ceil_m,
            ring_segments_enu_m: segs,
        });
    }
    out
}

fn project_plate_quad(
    corners: [(f64, f64); 4],
    alt_m: f64,
    plane: Option<&LocalTangentPlane>,
) -> Option<[[f32; 3]; 4]> {
    let [c0, c1, c2, c3] = corners;
    Some([
        to_enu(plane, c0.0, c0.1, alt_m)?,
        to_enu(plane, c1.0, c1.1, alt_m)?,
        to_enu(plane, c2.0, c2.1, alt_m)?,
        to_enu(plane, c3.0, c3.1, alt_m)?,
    ])
}
