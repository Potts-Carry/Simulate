//! The systems of the aircraft flown: who builds them, how a flight gets them at its first
//! instant, and the hands of the crew on the controls of its cockpit.
//!
//! The systems themselves are aboard the plant and step with it. What is here is not part
//! of a flight's state: the makers, and which controls a finger or a key holds down at this
//! moment, which no rewind changes.

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod tests;

use std::collections::BTreeSet;
use std::sync::Arc;

use sim_aircraft_systems::{ControlId, FlightStart, Place, Role, Standing};
use sim_avionics_bay::{Fault, Signal};
use sim_core::{
    AntiIceControls, ControlInputs, ControlWork, CrewAction, EngineStartMode, SimInstant,
};
use tracing::info;

use super::Flight;
use super::mode::{FreeSpawn, Mode};
use super::plant_block::{Fitted, PlantBlock, SystemsError};
use super::role_keys::{
    AxisChannel, LegacyMissing, RoleCommand, RoleDriver, RoleOutcome, RoleTarget,
};
use crate::equipment::SystemsMakers;
use crate::error::AppSimError;

/// Seconds a role-dispatch notice (guard refusal or missing control) stays on screen.
const ROLE_NOTICE_HOLD_S: f64 = 4.0;

/// What chance in an aircraft's systems is drawn from. It is the same in every flight, so
/// that a flight repeats.
const SYSTEMS_SEED: u64 = 0x5EED_0FA1_5C0C_A7A7;

/// Who builds the systems of aircraft, and the hands on the cockpit of the one flown.
#[derive(Default)]
pub(super) struct SystemsCrew {
    makers: SystemsMakers,
    /// The controls a finger or a key holds at a place that springs back.
    hands: BTreeSet<ControlId>,
    /// Role-based keyboard, button, and axis routing state.
    roles: RoleDriver,
    /// Timed pilot notice emitted when a role control is guarded or missing.
    role_notice: Option<(String, f64)>,
}

fn release_of(control: ControlId) -> CrewAction {
    CrewAction::WorkControl {
        panel_id: control.panel,
        control_id: control.control,
        work: ControlWork::Release,
    }
}

impl Flight {
    /// Has `makers` build the systems of the aircraft they know; the first that builds an
    /// aircraft equips it. A free flight on an aircraft that gets systems by that begins
    /// again, so that they are in it from its first instant.
    ///
    /// # Errors
    ///
    /// Returns why the flight could not begin again: an installation that cannot be flown
    /// refuses it, with the reason.
    pub(crate) fn equip_systems(&mut self, makers: SystemsMakers) -> Result<(), AppSimError> {
        self.systems.makers = makers;
        let flown = matches!(self.mode, Mode::Free { .. });
        if flown && self.systems_wanted().is_some() {
            self.respawn_free(self.free_spawn)
        } else {
            Ok(())
        }
    }

    /// The aircraft a free flight flies, if a pilot flies it here and a maker builds its
    /// systems, with the number of the first maker that does.
    fn systems_wanted(&self) -> Option<(usize, &str)> {
        let vehicle = self.preferred_vehicle;
        if !vehicle.hand_flown() || self.page.is_some() {
            return None;
        }
        let aircraft = self.vehicle_aircraft_id(vehicle)?;
        let mut makers = self.systems.makers.iter();
        let maker = makers.position(|maker| maker.builds(aircraft))?;
        Some((maker, aircraft))
    }

    /// Puts the systems of the aircraft in the free flight `mode`, which was just built
    /// from `spawn` and has not stepped. Nothing happens in an aircraft that no maker
    /// equips.
    pub(super) fn fit_systems(&self, mode: &mut Mode, spawn: FreeSpawn) -> Result<(), AppSimError> {
        let Some((maker, aircraft)) = self.systems_wanted() else {
            return Ok(());
        };
        let (Some(maker), Mode::Free { world, .. }) = (self.systems.makers.get(maker), mode) else {
            return Ok(());
        };
        let Some(session) = world.session_mut() else {
            return Ok(());
        };
        let cold = matches!(spawn, FreeSpawn::Ground { cold: true, .. });
        let start = FlightStart {
            engines: if cold {
                EngineStartMode::ColdAndDark
            } else {
                EngineStartMode::Running
            },
            airborne: !matches!(spawn, FreeSpawn::Ground { .. }),
            seed: SYSTEMS_SEED,
        };
        let installation = maker
            .install(aircraft, &start)
            .map_err(|err| SystemsError::from(err).refuses(aircraft))?;
        let now = session.physics_time();
        session.block_mut().fit(aircraft, installation, now)?;
        info!(aircraft, "installed the systems of the aircraft");
        Ok(())
    }

    /// The systems of the aircraft flown.
    pub(super) fn fitted(&self) -> Option<&Fitted> {
        let Mode::Free { world, .. } = &self.mode else {
            return None;
        };
        world.session()?.block().fitted()
    }

    pub(super) fn plant_block_mut(&mut self) -> Option<&mut PlantBlock> {
        let Mode::Free { world, .. } = &mut self.mode else {
            return None;
        };
        Some(world.session_mut()?.block_mut())
    }

    /// The control called `name` in the cockpit of the aircraft flown; none in an aircraft
    /// without systems.
    #[cfg_attr(
        target_arch = "wasm32",
        allow(dead_code, reason = "the bench works controls by name, on native")
    )]
    #[must_use]
    pub fn control_called(&self, name: &str) -> Option<ControlId> {
        self.fitted()?.cockpit().find(name)
    }

    /// Where `control` stands, with everything the crew did up to the aircraft's last step
    /// carried out.
    #[cfg_attr(
        target_arch = "wasm32",
        allow(dead_code, reason = "the bench reads the cockpit, on native")
    )]
    #[must_use]
    pub fn standing(&self, control: ControlId) -> Option<Standing> {
        self.fitted()?.positions().standing(control)
    }

    /// What the systems of the aircraft flown tell under `name`, as their last step left
    /// it. `None` in an aircraft without systems, for a name they do not tell, and where
    /// there is nothing to tell: a sensor without power gives no value.
    #[cfg_attr(
        target_arch = "wasm32",
        allow(dead_code, reason = "the bench reads the signals, on native")
    )]
    #[must_use]
    pub fn signal(&self, name: &str) -> Option<f64> {
        self.fitted()?.signal(name)
    }

    /// Every signal the systems of the aircraft flown tell, for the avionics switched on
    /// in it; none in an aircraft without systems.
    pub(super) fn told_names(&self) -> Arc<[Signal]> {
        let names = self.fitted().map(|fitted| Arc::clone(fitted.told_names()));
        names.unwrap_or_default()
    }

    /// Everything the systems of the aircraft flown take by name from the avionics
    /// switched on in it; nothing in an aircraft without systems.
    pub(super) fn taken_names(&self) -> Arc<[Signal]> {
        let names = self.fitted().map(|fitted| Arc::clone(fitted.takes()));
        names.unwrap_or_default()
    }

    /// What the systems of the aircraft flown tell, as their last step left it, in the
    /// order of [`told_names`](Self::told_names); nothing in an aircraft without systems.
    pub(super) fn told(&self) -> &[Option<f64>] {
        self.fitted().map(Fitted::told).unwrap_or_default()
    }

    /// What the crew does in the cockpit, from the aircraft's next step on: the action is
    /// stamped for that step and queued in the aircraft. `false`, and nothing queued, in
    /// an aircraft without systems.
    pub fn work(&mut self, action: CrewAction) -> bool {
        self.work_at(self.now(), action)
    }

    /// What the crew does in the cockpit at `at`: carried out at the first step of the
    /// aircraft that begins at or after it. `false`, and nothing queued, in an aircraft
    /// without systems and for an instant that has passed.
    pub fn work_at(&mut self, at: SimInstant, action: CrewAction) -> bool {
        let taken = self
            .plant_block_mut()
            .is_some_and(|block| block.submit_work(at, action));
        if taken {
            self.note_hand(&action);
        }
        taken
    }

    /// Keeps whether a hand is on the control `action` works: it is while the control is
    /// put at a place that springs back, and is not once it is put elsewhere or let go.
    fn note_hand(&mut self, action: &CrewAction) {
        let CrewAction::WorkControl {
            panel_id,
            control_id,
            work,
        } = *action
        else {
            return;
        };
        let id = ControlId {
            panel: panel_id,
            control: control_id,
        };
        let holds = match work {
            ControlWork::ToDetent(place) => self
                .fitted()
                .and_then(|fitted| fitted.cockpit().control(id))
                .is_some_and(|control| control.is_held(Place::Detent(place))),
            ControlWork::To(_) | ControlWork::Release => false,
            ControlWork::Guard { .. } => return,
        };
        if holds {
            self.systems.hands.insert(id);
        } else {
            self.systems.hands.remove(&id);
        }
    }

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
    fn ask_roles<T>(&mut self, ask: impl FnOnce(&mut RoleDriver, &Fitted) -> T) -> Option<T> {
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

    /// Takes every hand off the cockpit, as when a touch is cancelled, the window loses
    /// its focus or a menu takes the keys: every control that a hand held, or that stands
    /// at a place that springs back, is let go at the aircraft's next step.
    pub fn take_hands_off(&mut self) {
        let now = self.now();
        let role_releases = self.ask_roles(|roles, fitted| {
            let projected = fitted.projected_positions(now);
            roles.release_all_held(fitted.cockpit(), &projected)
        });
        for action in role_releases.into_iter().flatten() {
            let _ = self.work(action);
        }
        let mut loose = std::mem::take(&mut self.systems.hands);
        if let Some(fitted) = self.fitted() {
            loose.extend(fitted.cockpit().held(fitted.positions()));
        }
        self.release(loose);
    }

    /// The flight was put back to an earlier moment, which may have a control held at a
    /// place that springs back whose release lies in the time that was dropped. Each such
    /// control that no hand holds now is let go at the aircraft's next step. What was
    /// restored is not changed, so a flight that a hand is still on repeats bit for bit.
    pub(super) fn release_unheld(&mut self) {
        let role_releases = self.ask_roles(|roles, fitted| {
            roles.release_unheld_after_rewind(fitted.cockpit(), fitted.positions())
        });
        let Some(fitted) = self.fitted() else {
            return;
        };
        let held = fitted.cockpit().held(fitted.positions());
        let loose: Vec<ControlId> = held
            .into_iter()
            .filter(|control| !self.systems.hands.contains(control))
            .collect();
        for action in role_releases.into_iter().flatten() {
            let _ = self.work(action);
        }
        self.release(loose);
    }

    /// A new flight has no hand on anything.
    pub(super) fn forget_hands(&mut self) {
        self.systems.hands.clear();
        self.systems.roles.reset();
        self.systems.role_notice = None;
    }

    fn release(&mut self, controls: impl IntoIterator<Item = ControlId>) {
        let at = self.now();
        let Some(block) = self.plant_block_mut() else {
            return;
        };
        for control in controls {
            block.submit_work(at, release_of(control));
        }
    }

    /// What an instructor can break in the systems of the aircraft flown, with what is
    /// broken now.
    #[cfg_attr(
        target_arch = "wasm32",
        allow(dead_code, reason = "the bench lists the faults, on native")
    )]
    #[must_use]
    pub fn systems_faults(&self) -> Vec<Fault> {
        self.fitted().map(Fitted::faults).unwrap_or_default()
    }

    /// Breaks or mends the fault called `id` in the systems of the aircraft flown, from
    /// the aircraft's next step on. `false` when they have no fault of that name.
    #[cfg_attr(
        target_arch = "wasm32",
        allow(dead_code, reason = "the bench switches the faults, on native")
    )]
    pub fn switch_systems_fault(&mut self, id: &str, active: bool) -> bool {
        let at = self.now();
        self.plant_block_mut()
            .is_some_and(|block| block.queue_systems_fault(at, id, active))
    }
}
