//! Pure-metadata replay manifest for virtual/mock cameras (`replay-as-data`).
//!
//! Captures strictly camera pose, pinhole intrinsics, integer master-clock timestamp
//! ([`SimInstant`]), solar/lighting hint, capture event metadata, and semantic observations
//! of independently simulated objects. Pixels, meshes, depth buffers, and provider tile URLs
//! (including Google 3D Tiles URLs) are intentionally excluded so replays stay small, deterministic,
//! and licensable: a viewer re-renders frames locally using its own scenery/API key.

use glam::DVec3;
use serde::{Deserialize, Serialize};
use sim_geo::{Geodetic, SensorIntrinsics};

use crate::{CameraFrameCapture, SimInstant, TICKS_PER_SECOND};

/// Current schema version for [`MockCameraReplayManifest`].
pub const MOCK_CAMERA_REPLAY_SCHEMA_VERSION: u32 = 1;

/// Canonical replay mode label signifying metadata-only re-rendering.
pub const REPLAY_MODE_METADATA_ONLY: &str = "metadata_only_rerender";

/// Pure camera pose metadata stored in a replay record (ECEF + local ENU camera convention).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MockCameraPoseMeta {
    /// Camera eye position in ECEF metres (`[x, y, z]`).
    pub position_ecef_m: [f64; 3],
    /// Camera orientation quaternion in ECEF (`[x, y, z, w]`, `+X` right, `+Y` up, `-Z` forward).
    pub orientation_xyzw: [f64; 4],
    /// Camera eye position in the manifest's local ENU anchor frame (`m`).
    pub eye_enu_m: [f64; 3],
    /// Row-major `3×3` world-to-camera rotation (`+X` right, `+Y` down, `+Z` forward).
    pub world_to_cam_row_major: [f64; 9],
}

/// Pure pinhole intrinsics metadata stored in a replay record.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MockCameraIntrinsicsMeta {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Horizontal focal length (`px`).
    pub fx: f64,
    /// Vertical focal length (`px`).
    pub fy: f64,
    /// Principal point X (`px`).
    pub cx: f64,
    /// Principal point Y (`px`).
    pub cy: f64,
}

impl From<SensorIntrinsics> for MockCameraIntrinsicsMeta {
    fn from(value: SensorIntrinsics) -> Self {
        Self {
            width: value.width,
            height: value.height,
            fx: value.fx,
            fy: value.fy,
            cx: value.cx,
            cy: value.cy,
        }
    }
}

/// Solar/lighting hint recorded alongside a camera exposure for faithful local re-rendering.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SolarLightingHint {
    /// Unit solar direction vector in ECEF.
    pub sun_dir_ecef: [f64; 3],
    /// Normalized daylight factor (`0.0..=1.0`).
    pub daylight_factor: f32,
    /// Local solar elevation angle above horizon (`deg`).
    pub solar_elevation_deg: f32,
}

/// Discrete camera exposure / trigger metadata (zero pixel payloads).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraCaptureEvent {
    /// Monotonic exposure counter for this camera channel.
    pub exposure_index: u64,
    /// Trigger descriptor (e.g. `"scheduled_30hz"`, `"manual_shutter"`, `"event_driven"`).
    pub trigger_reason: String,
    /// Whether the simulated sensor asked for an analytical depth pass on open terrain.
    pub depth_readout_requested: bool,
}

/// Semantic observation of an independently simulated object (no imagery or provider meshes).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SemanticObjectObservation {
    /// Stable simulation entity identifier.
    pub object_id: String,
    /// Semantic class label (e.g. `"aircraft"`, `"vehicle"`, `"vessel"`, `"beacon"`).
    pub semantic_class: String,
    /// Ground-truth object position in ECEF (`m`).
    pub position_ecef_m: [f64; 3],
    /// Slant range from camera eye to object (`m`).
    pub range_m: f64,
    /// Relative bearing angle in camera frame (`rad`, `0` = optical axis, `+` right).
    pub bearing_rad: f64,
    /// Relative elevation angle in camera frame (`rad`, `+` up).
    pub elevation_rad: f64,
    /// Whether the object projects inside the camera pinhole frustum.
    pub in_frustum: bool,
}

/// Single pure-metadata replay record for one virtual/mock camera exposure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MockCameraReplayRecord {
    /// Logical camera identifier (e.g. `"nose_nav"`, `"tower_ptz"`).
    pub camera_id: String,
    /// Exact integer master-clock timestamp (`SimInstant::ticks_u128`).
    pub timestamp_ticks: u128,
    /// Derived simulation seconds since [`SimInstant::START`].
    pub timestamp_s: f64,
    /// Camera pose metadata.
    pub pose: MockCameraPoseMeta,
    /// Camera pinhole intrinsics metadata.
    pub intrinsics: MockCameraIntrinsicsMeta,
    /// Solar and lighting hint for deterministic re-rendering.
    pub lighting: SolarLightingHint,
    /// Capture event descriptor.
    pub capture_event: CameraCaptureEvent,
    /// Semantic observations of independently simulated objects.
    pub observations: Vec<SemanticObjectObservation>,
}

impl MockCameraReplayRecord {
    /// Builds a pure-metadata replay record from a [`CameraFrameCapture`].
    #[must_use]
    pub fn from_capture(
        camera_id: impl Into<String>,
        capture: &CameraFrameCapture,
        lighting: SolarLightingHint,
        capture_event: CameraCaptureEvent,
        observations: Vec<SemanticObjectObservation>,
    ) -> Self {
        let ticks = capture.timestamp.ticks_u128();
        Self {
            camera_id: camera_id.into(),
            timestamp_ticks: ticks,
            timestamp_s: (ticks as f64) / (TICKS_PER_SECOND as f64),
            pose: MockCameraPoseMeta {
                position_ecef_m: capture.pose.position_ecef.to_array(),
                orientation_xyzw: capture.pose.orientation.to_array(),
                eye_enu_m: capture.eye_enu,
                world_to_cam_row_major: capture.world_to_cam,
            },
            intrinsics: MockCameraIntrinsicsMeta::from(capture.intrinsics),
            lighting,
            capture_event,
            observations,
        }
    }

    /// Reconstructs the exact integer master-clock [`SimInstant`].
    #[must_use]
    pub const fn timestamp(&self) -> SimInstant {
        SimInstant::from_ticks_u128(self.timestamp_ticks)
    }

    /// Returns `false` if any metadata string references forbidden tile URLs or inline data URIs.
    #[must_use]
    pub fn is_metadata_only(&self) -> bool {
        if contains_forbidden_ref(&self.camera_id)
            || contains_forbidden_ref(&self.capture_event.trigger_reason)
        {
            return false;
        }
        self.observations.iter().all(|o| {
            !contains_forbidden_ref(&o.object_id) && !contains_forbidden_ref(&o.semantic_class)
        })
    }
}

/// Complete pure-metadata replay manifest for virtual camera exposures (`replay-as-data`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MockCameraReplayManifest {
    /// Format version (`MOCK_CAMERA_REPLAY_SCHEMA_VERSION`).
    pub schema_version: u32,
    /// Stable replay session identifier.
    pub session_id: String,
    /// Replay mode marker (always [`REPLAY_MODE_METADATA_ONLY`]).
    pub replay_mode: String,
    /// Local ENU anchor latitude (`rad`).
    pub anchor_lat_rad: f64,
    /// Local ENU anchor longitude (`rad`).
    pub anchor_lon_rad: f64,
    /// Local ENU anchor ellipsoidal height (`m`).
    pub anchor_height_m: f64,
    /// Ordered pure-metadata camera exposure records.
    pub records: Vec<MockCameraReplayRecord>,
}

impl MockCameraReplayManifest {
    /// Creates an empty replay manifest anchored at geodetic `anchor`.
    #[must_use]
    pub fn new(session_id: impl Into<String>, anchor: &Geodetic) -> Self {
        Self {
            schema_version: MOCK_CAMERA_REPLAY_SCHEMA_VERSION,
            session_id: session_id.into(),
            replay_mode: REPLAY_MODE_METADATA_ONLY.to_owned(),
            anchor_lat_rad: anchor.lat_rad,
            anchor_lon_rad: anchor.lon_rad,
            anchor_height_m: anchor.height_m,
            records: Vec::new(),
        }
    }

    /// Appends one pure-metadata exposure record.
    pub fn push_record(&mut self, record: MockCameraReplayRecord) {
        self.records.push(record);
    }

    /// Validates that the manifest holds strictly metadata (no tile URLs or data URIs).
    #[must_use]
    pub fn validate_metadata_only(&self) -> bool {
        self.schema_version == MOCK_CAMERA_REPLAY_SCHEMA_VERSION
            && self.replay_mode == REPLAY_MODE_METADATA_ONLY
            && !contains_forbidden_ref(&self.session_id)
            && self
                .records
                .iter()
                .all(MockCameraReplayRecord::is_metadata_only)
    }

    /// Serializes the manifest to canonical JSON after verifying metadata-only compliance.
    ///
    /// # Errors
    ///
    /// Returns an error message when validation or JSON encoding fails.
    pub fn to_json(&self) -> Result<String, String> {
        if !self.validate_metadata_only() {
            return Err("replay manifest contains disallowed URL/pixel reference".to_owned());
        }
        serde_json::to_string(self).map_err(|err| format!("serialize replay manifest: {err}"))
    }

    /// Deserializes a JSON manifest and enforces metadata-only validation.
    ///
    /// # Errors
    ///
    /// Returns an error message when JSON decoding or metadata-only validation fails.
    pub fn from_json(raw: &str) -> Result<Self, String> {
        if contains_forbidden_ref(raw) {
            return Err("replay JSON contains disallowed URL/pixel reference".to_owned());
        }
        let manifest: Self =
            serde_json::from_str(raw).map_err(|err| format!("decode replay manifest: {err}"))?;
        if !manifest.validate_metadata_only() {
            return Err("replay manifest failed metadata-only validation".to_owned());
        }
        Ok(manifest)
    }

    /// Convenience helper building a [`SemanticObjectObservation`] relative to a camera capture.
    #[must_use]
    pub fn observe_object(
        object_id: impl Into<String>,
        semantic_class: impl Into<String>,
        object_ecef: DVec3,
        capture: &CameraFrameCapture,
    ) -> SemanticObjectObservation {
        let rel_ecef = object_ecef - capture.pose.position_ecef;
        let range_m = rel_ecef.length();
        let cam_vec = capture.pose.orientation.inverse() * rel_ecef;
        // Camera pose uses +X right, +Y up, -Z forward.
        let fwd = -cam_vec.z;
        let bearing_rad = cam_vec.x.atan2(fwd.max(1e-9));
        let horiz = cam_vec.x.hypot(fwd).max(1e-9);
        let elevation_rad = cam_vec.y.atan2(horiz);
        let in_frustum = fwd > 0.0
            && (capture.intrinsics.fx * cam_vec.x / fwd + capture.intrinsics.cx >= 0.0)
            && (capture.intrinsics.fx * cam_vec.x / fwd + capture.intrinsics.cx
                <= f64::from(capture.intrinsics.width))
            && (-capture.intrinsics.fy * cam_vec.y / fwd + capture.intrinsics.cy >= 0.0)
            && (-capture.intrinsics.fy * cam_vec.y / fwd + capture.intrinsics.cy
                <= f64::from(capture.intrinsics.height));
        SemanticObjectObservation {
            object_id: object_id.into(),
            semantic_class: semantic_class.into(),
            position_ecef_m: object_ecef.to_array(),
            range_m,
            bearing_rad,
            elevation_rad,
            in_frustum,
        }
    }
}

fn contains_forbidden_ref(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("tile.googleapis.com")
        || lower.contains("maps.googleapis.com")
        || lower.contains("3dtiles")
        || lower.contains("data:image/")
        || lower.contains("?key=")
        || lower.contains("&key=")
}

#[cfg(test)]
mod tests {
    use std::f64::consts::FRAC_PI_3;

    use glam::DVec3;
    use sim_geo::{BodyEllipsoid, Geodetic};

    use super::{
        CameraCaptureEvent, MockCameraReplayManifest, MockCameraReplayRecord,
        REPLAY_MODE_METADATA_ONLY, SolarLightingHint,
    };
    use crate::{
        AirframeVisibility, CAMERA_DEFAULT_PERIOD, EnuAnchor, SimInstant, VehicleState,
        VirtualCameraPlacement, VirtualCameraSpec,
    };

    #[test]
    fn mock_camera_replay_roundtrips_pure_metadata_and_rejects_tile_urls() {
        let origin = Geodetic::from_degrees(40.692_574, -74.182_761, 64.5);
        let target_geo = Geodetic::from_degrees(40.697_000, -74.182_761, 64.5);
        let anchor = EnuAnchor::new(&BodyEllipsoid::WGS84, &origin);
        let spec = VirtualCameraSpec {
            id: "tower_ptz".into(),
            title: "Tower PTZ".into(),
            placement: VirtualCameraPlacement::WorldAutoTrack {
                position: origin,
                lead_time_s: 0.0,
                auto_zoom_span_m: None,
                min_fov_y_rad: 0.1,
                max_fov_y_rad: 1.0,
            },
            airframe: AirframeVisibility::External,
            base_intrinsics: VirtualCameraSpec::pinhole_800x600(FRAC_PI_3),
            period: CAMERA_DEFAULT_PERIOD,
            depth_readout: false,
        };
        let state = VehicleState::level_flight(&target_geo, 0.0, 45.0);
        let capture = spec
            .capture(
                SimInstant::from_nanos(500_000_000),
                &state,
                DVec3::ZERO,
                &anchor,
            )
            .expect("capture");
        let obs = MockCameraReplayManifest::observe_object(
            "ownship-1",
            "aircraft",
            state.position_ecef,
            &capture,
        );
        assert!(obs.in_frustum);
        assert!(obs.range_m > 400.0);

        let mut manifest = MockCameraReplayManifest::new("replay-session-1", &origin);
        manifest.push_record(MockCameraReplayRecord::from_capture(
            "tower_ptz",
            &capture,
            SolarLightingHint {
                sun_dir_ecef: [0.0, 0.0, 1.0],
                daylight_factor: 1.0,
                solar_elevation_deg: 42.0,
            },
            CameraCaptureEvent {
                exposure_index: 7,
                trigger_reason: "scheduled_30hz".to_owned(),
                depth_readout_requested: false,
            },
            vec![obs],
        ));
        let json = manifest.to_json().expect("serialize");
        let decoded = MockCameraReplayManifest::from_json(&json).expect("deserialize");
        assert_eq!(decoded.replay_mode, REPLAY_MODE_METADATA_ONLY);
        assert_eq!(decoded.records.len(), 1);
        assert_eq!(decoded.records[0].timestamp(), capture.timestamp);

        let poisoned = json.replace(
            "tower_ptz",
            "https://tile.googleapis.com/v1/3dtiles/root.json",
        );
        assert!(MockCameraReplayManifest::from_json(&poisoned).is_err());
    }
}
