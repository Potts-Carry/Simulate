//! Pilotage-modeled Xbox gimbal quasimode, stabilized pointing integration,
//! `R3` rising-edge recenter, and optical zoom detent ladder.
//!
//! Matches `Pilotage/clients/web-control/src/quasimode.rs`,
//! `Pilotage/clients/web-control/src/profiles/default.json`, and
//! `Pilotage/adapters/aviate/src/adapter/pointing.rs`.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_6, PI};

use sim_input::{AxisShape, InputRange, OutputRange};

/// Gimbal stick deadzone fraction (matches Pilotage `default.json`).
pub const GIMBAL_DEADZONE: f64 = 0.1;
/// Gimbal stick cubic expo blend (matches Pilotage `default.json`).
pub const GIMBAL_EXPO: f64 = 0.35;
/// Analog trigger threshold past which the gimbal quasimode engages (`LT > 0.5`).
pub const GIMBAL_MODIFIER_THRESHOLD: f32 = 0.5;
/// Maximum pitch line-of-sight angular rate, radians per second (matches Pilotage `pointing.rs`).
pub const GIMBAL_MAX_PITCH_RATE_RPS: f64 = 0.8;
/// Maximum yaw line-of-sight angular rate, radians per second (matches Pilotage `pointing.rs`).
pub const GIMBAL_MAX_YAW_RATE_RPS: f64 = 0.8;
/// Maximum gimbal pan angle magnitude (`±180°`, matches Pilotage `PAN_LIMIT_RAD`).
pub const GIMBAL_PAN_LIMIT_RAD: f64 = PI;
/// Minimum gimbal tilt angle (`-90°` nadir, matches Pilotage `TILT_MIN_RAD`).
pub const GIMBAL_TILT_MIN_RAD: f64 = -FRAC_PI_2;
/// Maximum gimbal tilt angle (`+30°` up, matches Pilotage `TILT_MAX_RAD`).
pub const GIMBAL_TILT_MAX_RAD: f64 = FRAC_PI_6;
/// Fixed integration step when integrating a single 30 Hz rate frame (matches Pilotage `pointing.rs`).
#[cfg(test)]
pub const GIMBAL_INTEGRATION_STEP_S: f64 = 1.0 / 30.0;
/// Discrete optical zoom magnification detents (`1x / 2x / 4x / 8x`).
pub const GIMBAL_ZOOM_FACTORS: [f64; 4] = [1.0, 2.0, 4.0, 8.0];
/// Horizontal fields of view (degrees) for each detent (matches Pilotage `ZOOM_DETENTS`).
pub const GIMBAL_ZOOM_HFOV_DEG: [f64; 4] = [100.0, 60.0, 30.0, 12.0];

/// Axis curve matching Pilotage `default.json` gimbal pitch (`invert: true`, deadzone `0.1`, expo `0.35`).
///
/// Browser Gamepad API reports stick-up as `-1.0`, so `invert: true` makes stick-up positive
/// (camera-up). In `simulate-app`, `gilrs` standard layout reports stick-up as `+1.0`, so
/// [`GimbalState::update_right_stick`] passes `-raw` into this curve to keep physical
/// stick-up equal to camera-up.
pub const GIMBAL_PITCH_SHAPE: AxisShape = AxisShape {
    invert: true,
    deadzone: GIMBAL_DEADZONE,
    expo: GIMBAL_EXPO,
    input: InputRange::Bipolar,
    output: OutputRange::Centered,
};

/// Axis curve matching Pilotage `default.json` gimbal yaw (`invert: false`, deadzone `0.1`, expo `0.35`).
pub const GIMBAL_YAW_SHAPE: AxisShape = AxisShape {
    invert: false,
    deadzone: GIMBAL_DEADZONE,
    expo: GIMBAL_EXPO,
    input: InputRange::Bipolar,
    output: OutputRange::Centered,
};

/// Active camera view cycled by Xbox `Y` (`North`) and `C` on the X500.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum X500CameraMode {
    /// Body-fixed forward FPV camera (`CAMERA_ID_FPV = 0`).
    #[default]
    Fpv,
    /// Stabilized optical gimbal payload camera (`CAMERA_ID_GIMBAL = 2`).
    Gimbal,
    /// External chase camera behind the X500 (`CAMERA_ID_CHASE = 1`).
    Chase,
}

impl X500CameraMode {
    /// Cycles `Fpv -> Gimbal -> Chase -> Fpv`.
    #[must_use]
    pub const fn cycle_next(self) -> Self {
        match self {
            Self::Fpv => Self::Gimbal,
            Self::Gimbal => Self::Chase,
            Self::Chase => Self::Fpv,
        }
    }

    /// Short uppercase label suitable for HUD/Hub displays.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fpv => "FPV",
            Self::Gimbal => "GIMBAL",
            Self::Chase => "CHASE",
        }
    }
}

/// Normalized gimbal line-of-sight demand in `[-1, 1]`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GimbalDemand {
    /// Pitch demand (`+` = camera up).
    pub pitch: f64,
    /// Yaw demand (`+` = camera right).
    pub yaw: f64,
}

/// Outcome of one `R3` rising-edge tracking tick (matches Pilotage `quasimode::ResetEdge`).
///
/// The baseline always advances to `reset_held`, so holding `R3` across a mode switch,
/// lease grant, or reconnect never fires a spurious recenter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResetEdge {
    /// `true` only on a genuine rising edge while `active` is `true`.
    pub edge: bool,
    /// Updated previous-held baseline for the next tick.
    pub baseline: bool,
}

/// Advances the `R3` recenter baseline and reports whether a rising edge fired.
#[must_use]
pub const fn reset_edge(reset_held: bool, prev_held: bool, active: bool) -> ResetEdge {
    ResetEdge {
        edge: active && reset_held && !prev_held,
        baseline: reset_held,
    }
}

/// One tick's gimbal frame plan (matches Pilotage `quasimode::FramePlan`).
///
/// Exiting the quasimode emits exactly one trailing neutral frame (`streaming = false`,
/// zero rates) so downstream consumers stop slewing immediately.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GimbalFramePlan {
    /// Pitch angular rate demand in radians per second (`+` = up).
    pub pitch_rate_rps: f64,
    /// Yaw angular rate demand in radians per second (`+` = right).
    pub yaw_rate_rps: f64,
    /// One-shot recenter flag (preserves zoom detent).
    pub recenter: bool,
    /// Whether the quasimode remains held after this frame.
    pub streaming: bool,
}

/// Pure Pilotage-style frame planner over quasimode state.
#[must_use]
pub fn plan_gimbal_frame(
    held: bool,
    recenter_edge: bool,
    was_streaming: bool,
    demand: GimbalDemand,
) -> Option<GimbalFramePlan> {
    if !held && !recenter_edge && !was_streaming {
        return None;
    }
    let (pitch_rate_rps, yaw_rate_rps) = if held {
        (
            demand.pitch * GIMBAL_MAX_PITCH_RATE_RPS,
            demand.yaw * GIMBAL_MAX_YAW_RATE_RPS,
        )
    } else {
        (0.0, 0.0)
    };
    Some(GimbalFramePlan {
        pitch_rate_rps,
        yaw_rate_rps,
        recenter: recenter_edge,
        streaming: held,
    })
}

/// Stabilized 3-axis payload gimbal state, zoom detent ladder, and quasimode tracker.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GimbalState {
    pan_rad: f64,
    tilt_rad: f64,
    roll_rad: f64,
    zoom_detent: usize,
    camera_mode: X500CameraMode,
    modifier_held: bool,
    streaming: bool,
    reset_prev_held: bool,
    pending_recenter: bool,
    raw_rs_x: f32,
    raw_rs_y: f32,
    demand: GimbalDemand,
}

impl Default for GimbalState {
    fn default() -> Self {
        Self::new()
    }
}

impl GimbalState {
    /// Creates a stowed, level gimbal at `1x` zoom (`zoom_detent = 0`) in [`X500CameraMode::Fpv`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pan_rad: 0.0,
            tilt_rad: 0.0,
            roll_rad: 0.0,
            zoom_detent: 0,
            camera_mode: X500CameraMode::Fpv,
            modifier_held: false,
            streaming: false,
            reset_prev_held: false,
            pending_recenter: false,
            raw_rs_x: 0.0,
            raw_rs_y: 0.0,
            demand: GimbalDemand {
                pitch: 0.0,
                yaw: 0.0,
            },
        }
    }

    /// Updates the quasimode modifier (`LT`) from an analog trigger pull in `[0, 1]`.
    /// Returns `true` when the quasimode is held (`> 0.5`).
    pub fn set_modifier(&mut self, lt_analog: f32) -> bool {
        let pull = if lt_analog.is_finite() {
            lt_analog.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let held = pull > GIMBAL_MODIFIER_THRESHOLD;
        self.modifier_held = held;
        held
    }

    /// Whether the gimbal quasimode (`LT`) is currently held.
    #[must_use]
    pub const fn is_quasimode_held(&self) -> bool {
        self.modifier_held
    }

    /// Records the latest raw `gilrs` right-stick X axis (`+` = right).
    pub fn set_raw_rs_x(&mut self, raw: f32) {
        self.raw_rs_x = if raw.is_finite() { raw } else { 0.0 };
        self.recompute_demand();
    }

    /// Records the latest raw `gilrs` right-stick Y axis (`+` = stick up).
    pub fn set_raw_rs_y(&mut self, raw: f32) {
        self.raw_rs_y = if raw.is_finite() { raw } else { 0.0 };
        self.recompute_demand();
    }

    /// Updates right-stick gimbal demand using Pilotage's `deadzone = 0.1`, `expo = 0.35`,
    /// and pitch-inverted curve (physical stick-up = camera-up).
    pub fn update_right_stick(&mut self, rs_x: f32, rs_y: f32) {
        self.raw_rs_x = if rs_x.is_finite() { rs_x } else { 0.0 };
        self.raw_rs_y = if rs_y.is_finite() { rs_y } else { 0.0 };
        self.recompute_demand();
    }

    fn recompute_demand(&mut self) {
        // Convert gilrs stick-up (+1.0) into Web Gamepad stick-up (-1.0) so Pilotage's
        // GIMBAL_PITCH_SHAPE (invert: true) produces positive pitch (camera-up).
        self.demand = GimbalDemand {
            pitch: GIMBAL_PITCH_SHAPE.apply(-self.raw_rs_y),
            yaw: GIMBAL_YAW_SHAPE.apply(self.raw_rs_x),
        };
    }

    /// Current shaped gimbal demand (`[-1, 1]`).
    #[cfg(test)]
    #[must_use]
    pub const fn demand(&self) -> GimbalDemand {
        self.demand
    }

    /// Tracks `R3` press/release state with rising-edge gating.
    ///
    /// Returns `true` when a genuine rising edge triggered a recenter (which preserves zoom).
    pub fn set_reset_button(&mut self, held: bool, active: bool) -> bool {
        let outcome = reset_edge(held, self.reset_prev_held, active);
        self.reset_prev_held = outcome.baseline;
        if outcome.edge {
            self.recenter();
            self.pending_recenter = true;
        }
        outcome.edge
    }

    /// Stows pan and tilt to `(0, 0)` while deliberately preserving `zoom_detent`.
    pub const fn recenter(&mut self) {
        self.pan_rad = 0.0;
        self.tilt_rad = 0.0;
    }

    /// Steps one detent narrower (`1x -> 2x -> 4x -> 8x`). Returns `false` at the narrowest detent.
    pub const fn zoom_in(&mut self) -> bool {
        let last = GIMBAL_ZOOM_FACTORS.len().saturating_sub(1);
        if self.zoom_detent >= last {
            return false;
        }
        self.zoom_detent = self.zoom_detent.saturating_add(1);
        true
    }

    /// Steps one detent wider (`8x -> 4x -> 2x -> 1x`). Returns `false` at the widest detent.
    pub const fn zoom_out(&mut self) -> bool {
        if self.zoom_detent == 0 {
            return false;
        }
        self.zoom_detent = self.zoom_detent.saturating_sub(1);
        true
    }

    /// Selects a specific zoom detent index (`0..4`). Returns `false` if out of range.
    pub const fn set_zoom_detent(&mut self, detent: usize) -> bool {
        if detent >= GIMBAL_ZOOM_FACTORS.len() {
            return false;
        }
        self.zoom_detent = detent;
        true
    }

    /// Active zoom detent index (`0..4`).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    #[must_use]
    pub const fn zoom_detent(&self) -> usize {
        self.zoom_detent
    }

    /// Active zoom magnification factor (`1.0`, `2.0`, `4.0`, or `8.0`).
    #[must_use]
    pub fn zoom_factor(&self) -> f64 {
        GIMBAL_ZOOM_FACTORS
            .get(self.zoom_detent)
            .copied()
            .unwrap_or(1.0)
    }

    /// Active horizontal field of view in degrees (`100°`, `60°`, `30°`, or `12°`).
    #[must_use]
    pub fn hfov_deg(&self) -> f64 {
        GIMBAL_ZOOM_HFOV_DEG
            .get(self.zoom_detent)
            .copied()
            .unwrap_or(100.0)
    }

    /// Computes vertical field of view in radians for `aspect` (`width / height`).
    #[must_use]
    pub fn vertical_fov_rad(&self, aspect: f64) -> f64 {
        let safe_aspect = if aspect.is_finite() && aspect > 0.1 {
            aspect
        } else {
            16.0 / 9.0
        };
        let half_hfov = self.hfov_deg().to_radians() * 0.5;
        2.0 * (half_hfov.tan() / safe_aspect).atan()
    }

    /// Plans this tick's gimbal frame and advances `streaming` (emitting one trailing
    /// neutral frame on quasimode exit).
    pub fn plan_tick(&mut self) -> Option<GimbalFramePlan> {
        let recenter = std::mem::take(&mut self.pending_recenter);
        let plan = plan_gimbal_frame(self.modifier_held, recenter, self.streaming, self.demand);
        if let Some(frame) = plan {
            self.streaming = frame.streaming;
        }
        plan
    }

    /// Plans this tick's frame and integrates nonzero quasimode rates over `dt_s`.
    pub fn step(&mut self, dt_s: f64) -> Option<GimbalFramePlan> {
        let plan = self.plan_tick()?;
        if plan.streaming && dt_s.is_finite() && dt_s > 0.0 {
            let _clamped = self.integrate_rate(plan.pitch_rate_rps, plan.yaw_rate_rps, dt_s);
        }
        Some(plan)
    }

    /// Integrates commanded rates (rad/s) over `dt_s`, sanitizing non-finite values to zero
    /// and clamping to travel and rate limits. Returns `true` if clamped.
    pub fn integrate_rate(&mut self, pitch_rate_rps: f64, yaw_rate_rps: f64, dt_s: f64) -> bool {
        if !dt_s.is_finite() || dt_s <= 0.0 {
            return false;
        }
        let (pr, p_clamped) = sanitize_rate(pitch_rate_rps, GIMBAL_MAX_PITCH_RATE_RPS);
        let (yr, y_clamped) = sanitize_rate(yaw_rate_rps, GIMBAL_MAX_YAW_RATE_RPS);
        let next_pan = self.pan_rad + yr * dt_s;
        let next_tilt = self.tilt_rad + pr * dt_s;
        let pan_clamped = !(-GIMBAL_PAN_LIMIT_RAD..=GIMBAL_PAN_LIMIT_RAD).contains(&next_pan);
        let tilt_clamped = !(GIMBAL_TILT_MIN_RAD..=GIMBAL_TILT_MAX_RAD).contains(&next_tilt);
        self.pan_rad = next_pan.clamp(-GIMBAL_PAN_LIMIT_RAD, GIMBAL_PAN_LIMIT_RAD);
        self.tilt_rad = next_tilt.clamp(GIMBAL_TILT_MIN_RAD, GIMBAL_TILT_MAX_RAD);
        p_clamped || y_clamped || pan_clamped || tilt_clamped
    }

    /// Sets absolute pointing angles (clamped to travel limits). Returns `false` if non-finite.
    pub fn set_pointing(&mut self, pan_rad: f64, tilt_rad: f64) -> bool {
        if !(pan_rad.is_finite() && tilt_rad.is_finite()) {
            return false;
        }
        self.pan_rad = pan_rad.clamp(-GIMBAL_PAN_LIMIT_RAD, GIMBAL_PAN_LIMIT_RAD);
        self.tilt_rad = tilt_rad.clamp(GIMBAL_TILT_MIN_RAD, GIMBAL_TILT_MAX_RAD);
        true
    }

    /// Applies an incremental keyboard nudge to pan/tilt.
    pub fn nudge(&mut self, d_pan_rad: f64, d_tilt_rad: f64) {
        if d_pan_rad.is_finite() {
            self.pan_rad =
                (self.pan_rad + d_pan_rad).clamp(-GIMBAL_PAN_LIMIT_RAD, GIMBAL_PAN_LIMIT_RAD);
        }
        if d_tilt_rad.is_finite() {
            self.tilt_rad =
                (self.tilt_rad + d_tilt_rad).clamp(GIMBAL_TILT_MIN_RAD, GIMBAL_TILT_MAX_RAD);
        }
    }

    /// Commands gimbal pan angle (`+` right relative to airframe nose, radians).
    #[must_use]
    pub const fn pan_rad(&self) -> f64 {
        self.pan_rad
    }

    /// Commands gimbal tilt angle (`+` up, world-stabilized, radians).
    #[must_use]
    pub const fn tilt_rad(&self) -> f64 {
        self.tilt_rad
    }

    /// Commands gimbal roll angle (`+` right-wing down, radians).
    #[must_use]
    pub const fn roll_rad(&self) -> f64 {
        self.roll_rad
    }

    /// Sets the counter-roll stabilization angle matching the current airframe bank.
    pub fn set_roll_rad(&mut self, roll_rad: f64) {
        if roll_rad.is_finite() {
            self.roll_rad = roll_rad.clamp(-FRAC_PI_2, FRAC_PI_2);
        }
    }

    /// Active X500 camera mode (`FPV`, `Gimbal`, `Chase`).
    #[must_use]
    pub const fn camera_mode(&self) -> X500CameraMode {
        self.camera_mode
    }

    /// Cycles the active X500 camera mode (`FPV -> Gimbal -> Chase -> Fpv`).
    pub const fn cycle_camera_mode(&mut self) -> X500CameraMode {
        self.camera_mode = self.camera_mode.cycle_next();
        self.camera_mode
    }

    /// Sets the active X500 camera mode directly.
    pub const fn set_camera_mode(&mut self, mode: X500CameraMode) {
        self.camera_mode = mode;
    }

    /// Neutralizes held quasimode demand and modifier state (used on operator/remote handover).
    pub const fn neutralize_rates(&mut self) {
        self.modifier_held = false;
        self.streaming = false;
        self.raw_rs_x = 0.0;
        self.raw_rs_y = 0.0;
        self.demand = GimbalDemand {
            pitch: 0.0,
            yaw: 0.0,
        };
    }
}

fn sanitize_rate(value: f64, limit: f64) -> (f64, bool) {
    if !value.is_finite() {
        return (0.0, true);
    }
    let clamped = value.clamp(-limit, limit);
    (clamped, (clamped - value).abs() > f64::EPSILON)
}
