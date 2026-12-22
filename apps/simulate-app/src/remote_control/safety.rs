//! Pilotage-style authority handover, operator takeover, and link-loss failsafe.
//!
//! Enforces `INPUT-AGENT-007` and `pointing.rs` safety properties:
//! - Local operator stick deflection or safety/discrete press immediately revokes
//!   remote authority and holds neutral until operator controls return neutral.
//! - Link silence beyond the timeout neutralizes remote velocity to safe hover
//!   and freezes gimbal angular rates at zero without slewing the camera.
//! - Non-finite remote numbers always sanitize to zero (safe neutral).

use std::time::Duration;

use web_time::Instant;

use super::protocol::RemoteCommand;
use crate::controls::{
    GIMBAL_MAX_PITCH_RATE_RPS, GIMBAL_MAX_YAW_RATE_RPS, GIMBAL_PAN_LIMIT_RAD, GIMBAL_TILT_MAX_RAD,
    GIMBAL_TILT_MIN_RAD, X500CameraMode,
};

/// Default link-loss watchdog timeout (`500 ms`).
pub const DEFAULT_LINK_LOSS_TIMEOUT: Duration = Duration::from_millis(500);
/// Maximum horizontal speed accepted from a remote client (`m/s`).
pub const MAX_REMOTE_HORIZ_SPEED_M_S: f32 = 12.0;
/// Maximum vertical climb/descent speed accepted from a remote client (`m/s`).
pub const MAX_REMOTE_CLIMB_SPEED_M_S: f32 = 5.0;
/// Maximum yaw angular rate accepted from a remote client (`rad/s`).
pub const MAX_REMOTE_YAW_RATE_RAD_S: f32 = 1.2;

/// Current motion-authority state of the X500 remote-control bridge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AuthorityState {
    /// Local operator (Xbox pad / keyboard) holds authority.
    #[default]
    Local,
    /// Remote GCS / Pilotage client holds authority.
    Remote,
    /// Operator took over; holding neutral until local controls return neutral.
    HandoverWaitNeutral,
    /// Remote link timed out; velocity neutralized to hover and gimbal rates frozen.
    LinkLoss,
}

impl AuthorityState {
    /// Lowercase wire/telemetry identifier.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Remote => "remote",
            Self::HandoverWaitNeutral => "handover_neutral",
            Self::LinkLoss => "link_loss",
        }
    }

    /// Uppercase compact status label for the Hub UI.
    #[must_use]
    pub const fn hub_label(self) -> &'static str {
        match self {
            Self::Local => "LOCAL",
            Self::Remote => "REMOTE",
            Self::HandoverWaitNeutral => "HANDOVER",
            Self::LinkLoss => "LINK LOSS",
        }
    }
}

/// Sanitized action produced by the safety gate for the app loop to enact.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RemoteActionOutput {
    /// Neutralize flight velocity (safe hover / position hold) and freeze gimbal rates.
    NeutralHover,
    /// Command sanitized NED velocity (`m/s`) and yaw rate (`rad/s`).
    VelocityNed {
        /// Bounded NED velocity `[vn, ve, vd]` (`m/s`).
        vel_ned_m_s: [f32; 3],
        /// Bounded yaw rate (`rad/s`).
        yaw_rate_rad_s: f32,
    },
    /// Command position hold at the current position.
    PositionHold,
    /// Command arm/disarm on the Aviate FC.
    SetArmed(bool),
    /// Command automated takeoff to `alt_agl_m` metres AGL.
    Takeoff {
        /// Clamped target altitude (`m AGL`).
        alt_agl_m: f32,
    },
    /// Command controlled landing.
    Land,
    /// Command sanitized gimbal angular rates (`rad/s`).
    GimbalRate {
        /// Pitch rate (`rad/s`).
        pitch_rate_rps: f64,
        /// Yaw rate (`rad/s`).
        yaw_rate_rps: f64,
    },
    /// Command absolute clamped gimbal angles (`rad`).
    GimbalPoint {
        /// Pan angle (`rad`).
        pan_rad: f64,
        /// Tilt angle (`rad`).
        tilt_rad: f64,
    },
    /// Recenter gimbal pan/tilt to `(0, 0)` while preserving zoom detent.
    GimbalRecenter,
    /// Step zoom detent narrower.
    CameraZoomIn,
    /// Step zoom detent wider.
    CameraZoomOut,
    /// Select zoom detent index (`0..4`).
    CameraZoomSet(usize),
    /// Select active X500 camera mode.
    CameraMode(X500CameraMode),
}

/// State machine gating remote commands behind explicit engagement, operator
/// takeover, and link-loss neutralization.
#[derive(Debug, Clone)]
pub struct RemoteSafety {
    state: AuthorityState,
    last_rx: Option<Instant>,
    timeout: Duration,
    last_gimbal_rate: (f64, f64),
    last_velocity_ned: Option<[f32; 3]>,
    last_yaw_rate: f32,
}

impl Default for RemoteSafety {
    fn default() -> Self {
        Self::new(DEFAULT_LINK_LOSS_TIMEOUT)
    }
}

impl RemoteSafety {
    /// Creates a new safety gate starting in [`AuthorityState::Local`].
    #[must_use]
    pub const fn new(timeout: Duration) -> Self {
        Self {
            state: AuthorityState::Local,
            last_rx: None,
            timeout,
            last_gimbal_rate: (0.0, 0.0),
            last_velocity_ned: None,
            last_yaw_rate: 0.0,
        }
    }

    /// Current authority state.
    #[must_use]
    pub const fn state(&self) -> AuthorityState {
        self.state
    }

    /// Active remote gimbal rate `(pitch_rate_rps, yaw_rate_rps)` when in `Remote` state.
    #[must_use]
    pub const fn active_gimbal_rate(&self) -> (f64, f64) {
        if matches!(self.state, AuthorityState::Remote) {
            self.last_gimbal_rate
        } else {
            (0.0, 0.0)
        }
    }

    /// Active remote velocity command when in `Remote` state.
    #[cfg(test)]
    #[must_use]
    pub const fn active_velocity_ned(&self) -> Option<([f32; 3], f32)> {
        if matches!(self.state, AuthorityState::Remote) {
            if let Some(vel) = self.last_velocity_ned {
                Some((vel, self.last_yaw_rate))
            } else {
                None
            }
        } else {
            None
        }
    }

    /// Called whenever local operator controls show active input or a safety press.
    ///
    /// Immediately revokes remote authority and emits [`RemoteActionOutput::NeutralHover`]
    /// if remote was engaged (or link-loss was latched). Holds neutral in
    /// [`AuthorityState::HandoverWaitNeutral`] until `sticks_neutral` becomes `true`.
    pub fn on_operator_input(&mut self, sticks_neutral: bool) -> Option<RemoteActionOutput> {
        let revoking = matches!(
            self.state,
            AuthorityState::Remote | AuthorityState::LinkLoss
        );
        if revoking {
            self.clear_setpoints();
            self.last_rx = None;
            self.state = if sticks_neutral {
                AuthorityState::Local
            } else {
                AuthorityState::HandoverWaitNeutral
            };
            return Some(RemoteActionOutput::NeutralHover);
        }
        if matches!(self.state, AuthorityState::HandoverWaitNeutral) && sticks_neutral {
            self.state = AuthorityState::Local;
        }
        None
    }

    /// Updates handover neutral-wait tracking each frame when no fresh operator press occurred.
    pub fn tick_operator_neutral(&mut self, sticks_neutral: bool) {
        if matches!(self.state, AuthorityState::HandoverWaitNeutral) && sticks_neutral {
            self.state = AuthorityState::Local;
        }
    }

    /// Checks the link-loss watchdog. When silence reaches `timeout` during `Remote`,
    /// transitions to [`AuthorityState::LinkLoss`] and returns [`RemoteActionOutput::NeutralHover`].
    pub fn poll_link_loss(&mut self, now: Instant) -> Option<RemoteActionOutput> {
        if !matches!(self.state, AuthorityState::Remote) {
            return None;
        }
        let timed_out = self
            .last_rx
            .is_none_or(|rx| now.saturating_duration_since(rx) >= self.timeout);
        if timed_out {
            self.clear_setpoints();
            self.state = AuthorityState::LinkLoss;
            return Some(RemoteActionOutput::NeutralHover);
        }
        None
    }

    /// Explicitly releases remote authority back to [`AuthorityState::Local`].
    pub fn release(&mut self) -> RemoteActionOutput {
        self.clear_setpoints();
        self.last_rx = None;
        self.state = AuthorityState::Local;
        RemoteActionOutput::NeutralHover
    }

    /// Validates and admits one inbound [`RemoteCommand`] at `now`.
    pub fn ingest(&mut self, command: RemoteCommand, now: Instant) -> Option<RemoteActionOutput> {
        match command {
            RemoteCommand::Release => return Some(self.release()),
            RemoteCommand::Engage => {
                if matches!(self.state, AuthorityState::HandoverWaitNeutral) {
                    return None;
                }
                self.clear_setpoints();
                self.last_rx = Some(now);
                self.state = AuthorityState::Remote;
                return Some(RemoteActionOutput::NeutralHover);
            }
            RemoteCommand::Heartbeat => {
                if matches!(self.state, AuthorityState::Remote) {
                    self.last_rx = Some(now);
                }
                return None;
            }
            _ => {}
        }
        if !matches!(self.state, AuthorityState::Remote) {
            return None;
        }
        self.last_rx = Some(now);
        Some(self.sanitize_command(command))
    }

    fn sanitize_command(&mut self, command: RemoteCommand) -> RemoteActionOutput {
        if let Some(flight) = self.sanitize_flight_command(command) {
            return flight;
        }
        self.sanitize_camera_command(command)
    }

    fn sanitize_flight_command(&mut self, command: RemoteCommand) -> Option<RemoteActionOutput> {
        Some(match command {
            RemoteCommand::VelocityNed {
                vn,
                ve,
                vd,
                yaw_rate,
            } => {
                let vel = clamp_velocity_ned(vn, ve, vd);
                let yr = sanitize_f32(yaw_rate, MAX_REMOTE_YAW_RATE_RAD_S);
                self.last_velocity_ned = Some(vel);
                self.last_yaw_rate = yr;
                RemoteActionOutput::VelocityNed {
                    vel_ned_m_s: vel,
                    yaw_rate_rad_s: yr,
                }
            }
            RemoteCommand::PositionHold => {
                self.last_velocity_ned = None;
                self.last_yaw_rate = 0.0;
                RemoteActionOutput::PositionHold
            }
            RemoteCommand::Yaw { yaw_rate } => {
                let yr = sanitize_f32(yaw_rate, MAX_REMOTE_YAW_RATE_RAD_S);
                self.last_velocity_ned = Some([0.0, 0.0, 0.0]);
                self.last_yaw_rate = yr;
                RemoteActionOutput::VelocityNed {
                    vel_ned_m_s: [0.0, 0.0, 0.0],
                    yaw_rate_rad_s: yr,
                }
            }
            RemoteCommand::Arm => RemoteActionOutput::SetArmed(true),
            RemoteCommand::Disarm => {
                self.last_velocity_ned = None;
                self.last_yaw_rate = 0.0;
                RemoteActionOutput::SetArmed(false)
            }
            RemoteCommand::Takeoff { alt_agl_m } => {
                let alt = if alt_agl_m.is_finite() {
                    alt_agl_m.clamp(0.5, 120.0)
                } else {
                    2.5
                };
                self.last_velocity_ned = None;
                self.last_yaw_rate = 0.0;
                RemoteActionOutput::Takeoff { alt_agl_m: alt }
            }
            RemoteCommand::Land => {
                self.last_velocity_ned = None;
                self.last_yaw_rate = 0.0;
                RemoteActionOutput::Land
            }
            _ => return None,
        })
    }

    fn sanitize_camera_command(&mut self, command: RemoteCommand) -> RemoteActionOutput {
        match command {
            RemoteCommand::GimbalRate {
                pitch_rate_rps,
                yaw_rate_rps,
            } => {
                let pr = sanitize_f64(pitch_rate_rps, GIMBAL_MAX_PITCH_RATE_RPS);
                let yr = sanitize_f64(yaw_rate_rps, GIMBAL_MAX_YAW_RATE_RPS);
                self.last_gimbal_rate = (pr, yr);
                RemoteActionOutput::GimbalRate {
                    pitch_rate_rps: pr,
                    yaw_rate_rps: yr,
                }
            }
            RemoteCommand::GimbalPoint { pan_rad, tilt_rad } => {
                self.last_gimbal_rate = (0.0, 0.0);
                let pan = sanitize_f64(pan_rad, GIMBAL_PAN_LIMIT_RAD);
                let tilt = if tilt_rad.is_finite() {
                    tilt_rad.clamp(GIMBAL_TILT_MIN_RAD, GIMBAL_TILT_MAX_RAD)
                } else {
                    0.0
                };
                RemoteActionOutput::GimbalPoint {
                    pan_rad: pan,
                    tilt_rad: tilt,
                }
            }
            RemoteCommand::GimbalRecenter => {
                self.last_gimbal_rate = (0.0, 0.0);
                RemoteActionOutput::GimbalRecenter
            }
            RemoteCommand::CameraZoomIn => RemoteActionOutput::CameraZoomIn,
            RemoteCommand::CameraZoomOut => RemoteActionOutput::CameraZoomOut,
            RemoteCommand::CameraZoomSet { detent } => {
                RemoteActionOutput::CameraZoomSet(detent.min(3))
            }
            RemoteCommand::CameraMode { mode } => {
                RemoteActionOutput::CameraMode(mode.into_camera_mode())
            }
            _ => RemoteActionOutput::NeutralHover,
        }
    }

    const fn clear_setpoints(&mut self) {
        self.last_gimbal_rate = (0.0, 0.0);
        self.last_velocity_ned = None;
        self.last_yaw_rate = 0.0;
    }
}

fn clamp_velocity_ned(vn: f32, ve: f32, vd: f32) -> [f32; 3] {
    let vn = if vn.is_finite() { vn } else { 0.0 };
    let ve = if ve.is_finite() { ve } else { 0.0 };
    let vd = sanitize_f32(vd, MAX_REMOTE_CLIMB_SPEED_M_S);
    let horiz = vn.hypot(ve);
    let scale = if horiz > MAX_REMOTE_HORIZ_SPEED_M_S {
        MAX_REMOTE_HORIZ_SPEED_M_S / horiz
    } else {
        1.0
    };
    [vn * scale, ve * scale, vd]
}

fn sanitize_f32(value: f32, limit: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-limit, limit)
    } else {
        0.0
    }
}

fn sanitize_f64(value: f64, limit: f64) -> f64 {
    if value.is_finite() {
        value.clamp(-limit, limit)
    } else {
        0.0
    }
}
