//! The controls of the cockpit by their [`Role`]: what the simulator's usual keys, buttons
//! and axes ask of an aircraft with systems of its own, and what the pilot is told of it.

use sim_aircraft_systems::{ControlId, Role};
use sim_core::{AntiIceControls, ControlInputs};
use tracing::info;

use super::Flight;
use crate::flight::plant_block::Fitted;
use crate::flight::role_keys::{
    AxisChannel, LegacyMissing, RoleCommand, RoleDriver, RoleOutcome, RoleTarget,
};

/// Seconds a role-dispatch notice (guard refusal or missing control) stays on screen.
const ROLE_NOTICE_HOLD_S: f64 = 4.0;

impl Flight {
    /// Whether the aircraft flown has its own systems installed.
    #[must_use]
    pub fn has_systems(&self) -> bool {
        self.fitted().is_some()
    }

    /// Current pilot notice from role-based input dispatch, if any.
    #[must_use]
    pub fn role_notice(&self) -> Option<&str> {
        self.systems
            .role_notice
            .as_ref()
            .map(|(text, _)| text.as_str())
    }

    /// Counts down the active role-dispatch notice by `elapsed_s` seconds.
    pub fn tick_role_notice(&mut self, elapsed_s: f64) {
        if let Some((_, left)) = self.systems.role_notice.as_mut() {
            *left -= elapsed_s.max(0.0);
            if *left <= 0.0 {
                self.systems.role_notice = None;
            }
        }
    }

    fn show_role_notice(&mut self, notice: Option<String>) {
        if let Some(text) = notice {
            info!(notice = %text, "role control notice");
            self.systems.role_notice = Some((text, ROLE_NOTICE_HOLD_S));
        }
    }

    /// Marks whether a mouse or touch pointer currently holds cockpit control `control`.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "called by 3D cockpit pointer integration")
    )]
    pub fn set_pointer_held(&mut self, control: ControlId, held: bool) {
        self.systems.roles.set_pointer_held(control, held);
    }

    /// Clears all active pointer holds on cockpit controls.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "called by 3D cockpit pointer integration")
    )]
    pub fn clear_pointer_held(&mut self) {
        self.systems.roles.clear_pointer_held();
    }

    /// Routes `command` to every cockpit control matching `target`, returning whether any
    /// matched control stands active afterward.
    pub fn apply_role_command(&mut self, target: RoleTarget, command: RoleCommand) -> bool {
        let now = self.now();
        let outcome = self.ask_roles(|roles, fitted| {
            let projected = fitted.projected_positions(now);
            roles.apply(fitted.cockpit(), &projected, target, command)
        });
        outcome.is_some_and(|outcome| self.carry_out_roles(outcome))
    }

    /// What `ask` makes of the routing of the keys and the systems flown with; `None` in
    /// an aircraft without systems. The routing is taken out of the flight meanwhile.
    pub(super) fn ask_roles<T>(
        &mut self,
        ask: impl FnOnce(&mut RoleDriver, &Fitted) -> T,
    ) -> Option<T> {
        let mut roles = std::mem::take(&mut self.systems.roles);
        let answer = self.fitted().map(|fitted| ask(&mut roles, fitted));
        self.systems.roles = roles;
        answer
    }

    /// Works what the routing asked for and shows its notice; returns whether a control
    /// it was asked for stands active then.
    fn carry_out_roles(&mut self, outcome: RoleOutcome) -> bool {
        self.show_role_notice(outcome.notice);
        for action in outcome.actions {
            let _ = self.work(action);
        }
        outcome.active_after.unwrap_or(false)
    }

    /// Records a legacy key press that has no corresponding [`Role`] on systems aircraft.
    pub fn note_legacy_role_missing(&mut self, missing: LegacyMissing) {
        if !self.has_systems() {
            return;
        }
        let notice = self.systems.roles.missing_legacy(missing);
        self.show_role_notice(notice);
    }

    /// Synchronizes primary flight axes and combined throttle with role-mapped controls.
    pub fn sync_role_axes(&mut self, controls: ControlInputs, throttle_explicit: bool) {
        let now = self.now();
        let outcome = self.ask_roles(|roles, fitted| {
            let projected = fitted.projected_positions(now);
            roles.sync_flight_axes(fitted.cockpit(), &projected, controls, throttle_explicit)
        });
        if let Some(outcome) = outcome {
            self.carry_out_roles(outcome);
        }
    }

    /// Sets all thrust levers (`None`) or a single engine's thrust lever (`Some(engine)`).
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "entry point for per-engine throttle controls")
    )]
    pub fn set_thrust_lever(&mut self, engine: Option<u8>, norm: f64, explicit: bool) {
        let channel = engine.map_or(AxisChannel::ThrustAll, AxisChannel::ThrustEngine);
        let _ = self.apply_role_command(
            channel.target(),
            RoleCommand::Axis {
                channel,
                norm,
                explicit,
            },
        );
    }

    /// Holds or releases the wheel brake control(s) on an aircraft with systems.
    pub fn hold_wheel_brakes(&mut self, pressed: bool) {
        let _ = self.apply_role_command(
            RoleTarget::Exact(Role::WheelBrake),
            RoleCommand::Hold(pressed),
        );
    }

    /// Sets the continuous wheel brake pedal axis (`0..=1`) on an aircraft with systems.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "entry point for continuous wheel brake pedal axes"
        )
    )]
    pub fn set_wheel_brake_axis(&mut self, norm: f64, explicit: bool) {
        let _ = self.apply_role_command(
            RoleTarget::Exact(Role::WheelBrake),
            RoleCommand::Axis {
                channel: AxisChannel::WheelBrake,
                norm,
                explicit,
            },
        );
    }

    /// Holds or releases all starters (`None`) or one engine's starter (`Some(engine)`).
    pub fn hold_starter(&mut self, engine: Option<u8>, pressed: bool) {
        let target = engine.map_or(RoleTarget::AllStarters, |n| {
            RoleTarget::Exact(Role::Starter(n))
        });
        let _ = self.apply_role_command(target, RoleCommand::Hold(pressed));
    }

    /// Reads the projected active states of role-mapped anti-ice controls.
    pub(crate) fn role_anti_ice_states(&self) -> AntiIceControls {
        let now = self.now();
        let Some(fitted) = self.fitted() else {
            return AntiIceControls::default();
        };
        let projected = fitted.projected_positions(now);
        let pitot_heat = RoleDriver::any_active(
            fitted.cockpit(),
            &projected,
            RoleTarget::Exact(Role::PitotHeat),
        );
        let airframe_deice = RoleDriver::any_active(
            fitted.cockpit(),
            &projected,
            RoleTarget::Exact(Role::AirframeDeice),
        );
        AntiIceControls {
            pitot_heat,
            carb_heat: false,
            airframe_deice,
            prop_deice: airframe_deice,
            windshield_heat: airframe_deice,
        }
    }
}
