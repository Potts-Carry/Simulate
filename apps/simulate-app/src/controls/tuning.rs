//! Per-control invert / deadzone / expo tuning and the bindings table the hub shows.

use sim_input::{AxisShape, AxisSource, Control, GamepadAxis, InputRange, OutputRange};

use super::labels::{button_label, set_control};
use super::{
    AxisBind, AxisRow, BindKind, CONTROLS, ControlPreset, ControlScheme, DEADZONE_STEP, EXPO_STEP,
    GimbalState, InputSource, PadButton, control_index, source_label,
};

impl ControlScheme {
    /// Flips the direction of every axis driving `control`. Additive inputs (a trigger
    /// pair on one rudder) swap their sign instead, since inverting a `0..1` trigger's
    /// shape would make its released position read as full deflection.
    pub fn toggle_invert(&mut self, control: Control) {
        for bind in self.axes.iter_mut().filter(|b| b.control == control) {
            match &mut bind.kind {
                BindKind::Additive(sign) => *sign = -*sign,
                BindKind::Absolute | BindKind::Rate => bind.shape.invert = !bind.shape.invert,
            }
        }
        self.additive.clear();
    }

    /// Steps the deadzone of `control`'s centred axes by `±0.02` within `0..=0.4`.
    pub fn step_deadzone(&mut self, control: Control, forward: bool) {
        let delta = if forward {
            DEADZONE_STEP
        } else {
            -DEADZONE_STEP
        };
        self.tune(control, |shape| {
            if shape.output == OutputRange::Centered {
                shape.deadzone = (shape.deadzone + delta).clamp(0.0, 0.4);
            }
        });
    }

    /// Steps the expo of `control`'s centred axes by `±0.1` within `0..=1`.
    pub fn step_expo(&mut self, control: Control, forward: bool) {
        let delta = if forward { EXPO_STEP } else { -EXPO_STEP };
        self.tune(control, |shape| {
            if shape.output == OutputRange::Centered {
                shape.expo = (shape.expo + delta).clamp(0.0, 1.0);
            }
        });
    }

    fn tune(&mut self, control: Control, f: impl Fn(&mut AxisShape)) {
        for bind in self.axes.iter_mut().filter(|b| b.control == control) {
            f(&mut bind.shape);
        }
    }

    /// Bindings of each flight control, for display.
    #[must_use]
    pub fn axis_rows(&self) -> Vec<AxisRow> {
        CONTROLS
            .into_iter()
            .map(|control| {
                let binds: Vec<&AxisBind> =
                    self.axes.iter().filter(|b| b.control == control).collect();
                let first = binds.first();
                let mut sources: Vec<String> =
                    binds.iter().map(|b| source_label(b.source)).collect();
                sources.extend(
                    self.buttons
                        .iter()
                        .filter(|b| b.control == control)
                        .map(|b| button_label(b.button).to_owned()),
                );
                AxisRow {
                    control,
                    sources: sources.join(" "),
                    invert: first.is_some_and(|b| self.is_inverted(b)),
                    deadzone: first.map_or(0.0, |b| b.shape.deadzone),
                    expo: first.map_or(0.0, |b| b.shape.expo),
                }
            })
            .collect()
    }

    /// Whether `bind` runs opposite to the preset: an additive input whose sign differs
    /// from the preset's bind of the same axis, otherwise an inverted shape.
    fn is_inverted(&self, bind: &AxisBind) -> bool {
        let BindKind::Additive(sign) = bind.kind else {
            return bind.shape.invert;
        };
        let preset_sign = self
            .preset()
            .axis_binds()
            .into_iter()
            .find(|p| p.source == bind.source && p.control == bind.control)
            .and_then(|p| match p.kind {
                BindKind::Additive(s) => Some(s),
                BindKind::Absolute | BindKind::Rate => None,
            });
        preset_sign.is_some_and(|s| s.signum() != sign.signum()) != bind.shape.invert
    }

    /// Gimbal state, quasimode tracker, and optical zoom detents.
    #[must_use]
    pub const fn gimbal(&self) -> &GimbalState {
        &self.gimbal
    }

    /// Mutable gimbal state, quasimode tracker, and optical zoom detents.
    pub const fn gimbal_mut(&mut self) -> &mut GimbalState {
        &mut self.gimbal
    }

    /// Consumes whether any local Xbox axis/button activity requested operator takeover.
    pub fn take_operator_activity(&mut self) -> bool {
        std::mem::take(&mut self.operator_activity)
    }

    /// Marks local operator input activity (for example a discrete safety/mode press).
    pub const fn note_operator_activity(&mut self) {
        self.operator_activity = true;
    }

    /// Reports whether local flight sticks/triggers are currently resting neutral.
    #[must_use]
    pub fn sticks_neutral(&self) -> bool {
        !self.gimbal.is_quasimode_held() && self.pad_active.iter().all(|&active| !active)
    }

    /// Handles `R3` press/release with Pilotage rising-edge gating on `QuadCamDrone`.
    /// Returns `true` when the gimbal recentered (preserving zoom detent).
    pub fn handle_gimbal_reset_button(&mut self, held: bool) -> bool {
        let active = self.preset() == ControlPreset::QuadCamDrone;
        let recentered = self.gimbal.set_reset_button(held, active);
        if held && active {
            self.operator_activity = true;
        }
        recentered
    }

    pub(super) fn handle_quad_bumper_zoom(&mut self, button: PadButton) {
        match button {
            PadButton::LeftBumper => {
                let _changed = self.gimbal.zoom_out();
            }
            PadButton::RightBumper => {
                let _changed = self.gimbal.zoom_in();
            }
        }
    }

    /// Intercepts `LT` and (while `LT` is held) `RS X`/`RS Y` on `QuadCamDrone`, returning
    /// `Some(neutral_writes)` whenever the input is captured by the gimbal quasimode.
    pub(super) fn handle_gimbal_quasimode_axis(
        &mut self,
        source: AxisSource,
        raw: f32,
    ) -> Option<Vec<(Control, f64)>> {
        if self.preset() != ControlPreset::QuadCamDrone {
            return None;
        }
        match source {
            AxisSource::Gamepad(GamepadAxis::LeftTrigger) => {
                let was_held = self.gimbal.is_quasimode_held();
                let held = self.gimbal.set_modifier(raw);
                self.source = InputSource::Gamepad;
                if held && !was_held {
                    self.operator_activity = true;
                    return Some(self.neutralize_right_stick_flight());
                }
                if !held && was_held {
                    self.gimbal.update_right_stick(0.0, 0.0);
                }
                Some(Vec::new())
            }
            AxisSource::Gamepad(GamepadAxis::RightStickX) if self.gimbal.is_quasimode_held() => {
                self.gimbal.set_raw_rs_x(raw);
                self.source = InputSource::Gamepad;
                if raw.abs() > 0.12 {
                    self.operator_activity = true;
                }
                Some(Vec::new())
            }
            AxisSource::Gamepad(GamepadAxis::RightStickY) if self.gimbal.is_quasimode_held() => {
                self.gimbal.set_raw_rs_y(raw);
                self.source = InputSource::Gamepad;
                if raw.abs() > 0.12 {
                    self.operator_activity = true;
                }
                Some(Vec::new())
            }
            _ => None,
        }
    }

    /// Emits a single neutral write for every flight control bound to the right stick so
    /// entering the `LT` gimbal quasimode never freezes the aircraft in a bank or pitch.
    fn neutralize_right_stick_flight(&mut self) -> Vec<(Control, f64)> {
        let mut writes = Vec::new();
        for source in [
            AxisSource::Gamepad(GamepadAxis::RightStickX),
            AxisSource::Gamepad(GamepadAxis::RightStickY),
        ] {
            let controls: Vec<Control> = self
                .axes
                .iter()
                .filter(|b| b.source == source)
                .map(|b| b.control)
                .collect();
            for control in controls {
                let idx = control_index(control);
                if let Some(slot) = self.pad_active.get_mut(idx)
                    && *slot
                {
                    *slot = false;
                    set_control(&mut self.live, control, 0.0);
                    writes.push((control, 0.0));
                }
            }
        }
        writes
    }

    /// Records `raw` as camera look when `source` is a right-stick axis no flight
    /// control is bound to under a preset that frees the right stick.
    pub(super) fn track_camera_look(&mut self, source: AxisSource, raw: f32) {
        let slot = match source {
            AxisSource::Gamepad(GamepadAxis::RightStickX) => 0,
            AxisSource::Gamepad(GamepadAxis::RightStickY) => 1,
            _ => return,
        };
        let free =
            self.preset().frees_right_stick() && self.axes.iter().all(|b| b.source != source);
        if let Some(axis) = self.camera_look_axes.get_mut(slot) {
            *axis = if free {
                AxisShape::STICK.apply(raw)
            } else {
                0.0
            };
        }
    }

    pub(super) fn rebind_axis(&mut self, control: Control, source: AxisSource) {
        let raw_device = matches!(source, AxisSource::Raw(_));
        let template = self
            .axes
            .iter()
            .find(|b| b.control == control && matches!(b.source, AxisSource::Raw(_)) == raw_device)
            .copied();
        self.axes.retain(|b| {
            b.source != source
                && !(b.control == control && matches!(b.source, AxisSource::Raw(_)) == raw_device)
        });
        let (kind, shape) = match template {
            Some(AxisBind {
                kind: BindKind::Additive(_),
                shape,
                ..
            }) => (
                BindKind::Absolute,
                AxisShape {
                    input: InputRange::Bipolar,
                    ..shape
                },
            ),
            Some(bind) => (bind.kind, bind.shape),
            None if control == Control::Throttle => (BindKind::Absolute, AxisShape::LEVER),
            None => (BindKind::Absolute, AxisShape::STICK),
        };
        self.axes.push(AxisBind {
            source,
            control,
            kind,
            shape,
        });
        self.additive.retain(|(s, _)| *s != source);
        self.camera_look_axes = [0.0; 2];
    }
}
