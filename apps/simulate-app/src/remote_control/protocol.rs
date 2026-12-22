//! Wire protocol messages for the X500 remote-control TCP/UDP bridge.
//!
//! Uses newline-delimited JSON so external GCS tools, Python scripts, and
//! Pilotage adapters can speak it without extra framing dependencies.

use serde_json::{Value, json};

/// A typed command sent by an external GCS or Pilotage client.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RemoteCommand {
    /// Request remote motion/gimbal authority.
    Engage,
    /// Voluntarily release remote authority back to the local operator.
    Release,
    /// Keepalive refreshing the link-loss watchdog without changing setpoints.
    Heartbeat,
    /// Command body/NED velocity (`m/s`) and yaw rate (`rad/s`) through the Aviate FC.
    VelocityNed {
        /// North velocity (`m/s`).
        vn: f32,
        /// East velocity (`m/s`).
        ve: f32,
        /// Down velocity (`m/s`, positive down).
        vd: f32,
        /// Yaw angular rate (`rad/s`, positive clockwise viewed from above).
        yaw_rate: f32,
    },
    /// Command safe position hold at the current location.
    PositionHold,
    /// Command yaw angular rate (`rad/s`) while holding horizontal/vertical position.
    Yaw {
        /// Yaw angular rate (`rad/s`).
        yaw_rate: f32,
    },
    /// Arm the Aviate X500 flight controller.
    Arm,
    /// Disarm the Aviate X500 flight controller.
    Disarm,
    /// Command automated takeoff to `alt_agl_m` metres AGL.
    Takeoff {
        /// Target climb altitude above ground level (`m`).
        alt_agl_m: f32,
    },
    /// Command controlled landing descent.
    Land,
    /// Command stabilized gimbal angular rates (`rad/s`).
    GimbalRate {
        /// Pitch rate (`rad/s`, positive up).
        pitch_rate_rps: f64,
        /// Yaw rate (`rad/s`, positive right).
        yaw_rate_rps: f64,
    },
    /// Command absolute stabilized gimbal pointing angles (`rad`).
    GimbalPoint {
        /// Pan angle (`rad`, positive right relative to nose).
        pan_rad: f64,
        /// Tilt angle (`rad`, positive up).
        tilt_rad: f64,
    },
    /// Recenter gimbal pan/tilt to `(0, 0)` while preserving zoom detent.
    GimbalRecenter,
    /// Step optical zoom one detent narrower.
    CameraZoomIn,
    /// Step optical zoom one detent wider.
    CameraZoomOut,
    /// Select a specific optical zoom detent (`0..4`).
    CameraZoomSet {
        /// Zoom detent index (`0` widest, `3` narrowest).
        detent: usize,
    },
    /// Select active camera mode (`"fpv"`, `"gimbal"`, `"chase"`).
    CameraMode {
        /// Canonical camera mode identifier.
        mode: CameraModeWire,
    },
}

/// Wire encoding of the X500 camera mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraModeWire {
    /// Forward body-fixed camera (`CAMERA_ID_FPV = 0`).
    Fpv,
    /// Stabilized optical payload gimbal (`CAMERA_ID_GIMBAL = 2`).
    Gimbal,
    /// External chase camera (`CAMERA_ID_CHASE = 1`).
    Chase,
}

impl CameraModeWire {
    /// Parses a wire mode string case-insensitively.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "fpv" => Some(Self::Fpv),
            "gimbal" | "payload" => Some(Self::Gimbal),
            "chase" | "free" => Some(Self::Chase),
            _ => None,
        }
    }

    /// Lowercase wire string.
    #[cfg(test)]
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fpv => "fpv",
            Self::Gimbal => "gimbal",
            Self::Chase => "chase",
        }
    }

    /// Converts to [`crate::controls::X500CameraMode`].
    #[must_use]
    pub const fn into_camera_mode(self) -> crate::controls::X500CameraMode {
        match self {
            Self::Fpv => crate::controls::X500CameraMode::Fpv,
            Self::Gimbal => crate::controls::X500CameraMode::Gimbal,
            Self::Chase => crate::controls::X500CameraMode::Chase,
        }
    }
}

/// Telemetry snapshot broadcast from the simulator to connected remote clients.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteTelemetry {
    /// Simulation time in seconds.
    pub sim_time_s: f64,
    /// Whether the Aviate X500 flight controller is armed.
    pub armed: bool,
    /// Authority state label (`"local"`, `"remote"`, `"handover_neutral"`, `"link_loss"`).
    pub authority: String,
    /// Vehicle latitude in degrees.
    pub lat_deg: f64,
    /// Vehicle longitude in degrees.
    pub lon_deg: f64,
    /// Vehicle altitude above the WGS84 ellipsoid in metres.
    pub alt_m: f64,
    /// Velocity in local NED (`m/s`).
    pub vel_ned_m_s: [f64; 3],
    /// Vehicle true heading in radians (`[-π, π]`).
    pub heading_rad: f64,
    /// Gimbal pan angle relative to nose in radians (`+` right).
    pub gimbal_pan_rad: f64,
    /// Gimbal tilt angle in radians (`+` up).
    pub gimbal_tilt_rad: f64,
    /// Active zoom detent index (`0..4`).
    pub gimbal_zoom_detent: usize,
    /// Active zoom magnification factor (`1.0`, `2.0`, `4.0`, `8.0`).
    pub gimbal_zoom_factor: f64,
    /// Active camera mode label (`"fpv"`, `"gimbal"`, `"chase"`).
    pub camera_mode: String,
}

impl RemoteTelemetry {
    /// Encodes this telemetry frame as a compact JSON line (with trailing `\n`).
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let doc = json!({
            "type": "telemetry",
            "sim_time_s": self.sim_time_s,
            "armed": self.armed,
            "authority": self.authority,
            "lat_deg": self.lat_deg,
            "lon_deg": self.lon_deg,
            "alt_m": self.alt_m,
            "vel_ned_m_s": self.vel_ned_m_s,
            "heading_rad": self.heading_rad,
            "gimbal_pan_rad": self.gimbal_pan_rad,
            "gimbal_tilt_rad": self.gimbal_tilt_rad,
            "gimbal_zoom_detent": self.gimbal_zoom_detent,
            "gimbal_zoom_factor": self.gimbal_zoom_factor,
            "camera_mode": self.camera_mode,
        });
        let mut line = doc.to_string();
        line.push('\n');
        line
    }
}

impl RemoteCommand {
    /// Encodes this command as a compact JSON line (with trailing `\n`).
    #[cfg(test)]
    #[must_use]
    pub fn to_json_line(self) -> String {
        let doc = match self {
            Self::Engage => json!({"cmd": "engage"}),
            Self::Release => json!({"cmd": "release"}),
            Self::Heartbeat => json!({"cmd": "heartbeat"}),
            Self::VelocityNed {
                vn,
                ve,
                vd,
                yaw_rate,
            } => json!({
                "cmd": "velocity_ned",
                "vn": vn,
                "ve": ve,
                "vd": vd,
                "yaw_rate": yaw_rate,
            }),
            Self::PositionHold => json!({"cmd": "position_hold"}),
            Self::Yaw { yaw_rate } => json!({"cmd": "yaw", "yaw_rate": yaw_rate}),
            Self::Arm => json!({"cmd": "arm"}),
            Self::Disarm => json!({"cmd": "disarm"}),
            Self::Takeoff { alt_agl_m } => json!({"cmd": "takeoff", "alt_agl_m": alt_agl_m}),
            Self::Land => json!({"cmd": "land"}),
            Self::GimbalRate {
                pitch_rate_rps,
                yaw_rate_rps,
            } => json!({
                "cmd": "gimbal_rate",
                "pitch_rate_rps": pitch_rate_rps,
                "yaw_rate_rps": yaw_rate_rps,
            }),
            Self::GimbalPoint { pan_rad, tilt_rad } => json!({
                "cmd": "gimbal_point",
                "pan_rad": pan_rad,
                "tilt_rad": tilt_rad,
            }),
            Self::GimbalRecenter => json!({"cmd": "gimbal_recenter"}),
            Self::CameraZoomIn => json!({"cmd": "camera_zoom_in"}),
            Self::CameraZoomOut => json!({"cmd": "camera_zoom_out"}),
            Self::CameraZoomSet { detent } => json!({"cmd": "camera_zoom_set", "detent": detent}),
            Self::CameraMode { mode } => json!({"cmd": "camera_mode", "mode": mode.as_str()}),
        };
        let mut line = doc.to_string();
        line.push('\n');
        line
    }

    /// Parses one JSON command line. Returns `None` on malformed or unknown commands.
    #[must_use]
    pub fn from_json_line(line: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(line.trim()).ok()?;
        let cmd = value.get("cmd")?.as_str()?;
        match cmd {
            "engage" => Some(Self::Engage),
            "release" => Some(Self::Release),
            "heartbeat" => Some(Self::Heartbeat),
            "velocity_ned" => Some(Self::VelocityNed {
                vn: json_f32(&value, "vn").unwrap_or(0.0),
                ve: json_f32(&value, "ve").unwrap_or(0.0),
                vd: json_f32(&value, "vd").unwrap_or(0.0),
                yaw_rate: json_f32(&value, "yaw_rate").unwrap_or(0.0),
            }),
            "position_hold" => Some(Self::PositionHold),
            "yaw" => Some(Self::Yaw {
                yaw_rate: json_f32(&value, "yaw_rate").unwrap_or(0.0),
            }),
            "arm" => Some(Self::Arm),
            "disarm" => Some(Self::Disarm),
            "takeoff" => Some(Self::Takeoff {
                alt_agl_m: json_f32(&value, "alt_agl_m").unwrap_or(5.0),
            }),
            "land" => Some(Self::Land),
            "gimbal_rate" => Some(Self::GimbalRate {
                pitch_rate_rps: json_f64(&value, "pitch_rate_rps").unwrap_or(0.0),
                yaw_rate_rps: json_f64(&value, "yaw_rate_rps").unwrap_or(0.0),
            }),
            "gimbal_point" => Some(Self::GimbalPoint {
                pan_rad: json_f64(&value, "pan_rad")?,
                tilt_rad: json_f64(&value, "tilt_rad")?,
            }),
            "gimbal_recenter" => Some(Self::GimbalRecenter),
            "camera_zoom_in" => Some(Self::CameraZoomIn),
            "camera_zoom_out" => Some(Self::CameraZoomOut),
            "camera_zoom_set" => {
                let raw = value.get("detent")?.as_u64()?;
                let detent = usize::try_from(raw).ok()?;
                Some(Self::CameraZoomSet { detent })
            }
            "camera_mode" => {
                let mode = CameraModeWire::parse(value.get("mode")?.as_str()?)?;
                Some(Self::CameraMode { mode })
            }
            _ => None,
        }
    }
}

fn json_f64(value: &Value, key: &str) -> Option<f64> {
    value.get(key)?.as_f64()
}

fn json_f32(value: &Value, key: &str) -> Option<f32> {
    value.get(key)?.as_f64().map(|v| v as f32)
}
