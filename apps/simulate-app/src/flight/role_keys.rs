//! Pure, graphics-free routing from simulator keys, buttons, and axes to cockpit
//! controls by [`Role`].
//!
//! Every emitted [`CrewAction::WorkControl`] is first validated against a scratch copy
//! of [`Positions`] via [`Cockpit::work`]. A shut guard is never opened or crossed;
//! instead the pilot receives a notice. When an aircraft with systems lacks any control
//! for a requested role, nothing is emitted and the pilot is notified once per flight.

mod planning;

use std::collections::{BTreeMap, BTreeSet};

use sim_aircraft_systems::{Cockpit, Control, ControlId, Positions, Refused, Role};
use sim_core::{ControlInputs, ControlWork, CrewAction};

use planning::{
    apply_active, apply_step, axis_value, guard_notice, hold_work, is_active, matching,
    release_work, toggle_target, try_work, work_action,
};

/// Deadband below which passive axis updates do not emit new control commands.
const AXIS_EPS: f64 = 1e-4;

/// Which role or role group an operator input targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoleTarget {
    /// Every control carrying this exact [`Role`].
    Exact(Role),
    /// Every control carrying `Role::ThrustLever(_)`.
    AllThrustLevers,
    /// Every control carrying `Role::Starter(_)`.
    AllStarters,
    /// Every control carrying `Role::FuelCutoff(_)`.
    AllFuelCutoffs,
    /// Every control carrying `Role::PitotHeat` or `Role::AirframeDeice`.
    AllAntiIce,
}

impl RoleTarget {
    pub(super) fn matches(self, role: Role) -> bool {
        match self {
            Self::Exact(wanted) => role == wanted,
            Self::AllThrustLevers => matches!(role, Role::ThrustLever(_)),
            Self::AllStarters => matches!(role, Role::Starter(_)),
            Self::AllFuelCutoffs => matches!(role, Role::FuelCutoff(_)),
            Self::AllAntiIce => matches!(role, Role::PitotHeat | Role::AirframeDeice),
        }
    }

    fn display_name(self) -> String {
        planning::target_name(self)
    }
}

/// Legacy keys that have no corresponding [`Role`] on aircraft with systems.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LegacyMissing {
    /// Ignition magneto selector.
    Magnetos,
    /// Airframe-specific toggle switch.
    TypeSwitch,
    /// Radiator coolant flaps and oil shutters.
    CoolingFlaps,
    /// Outer propeller feathering control.
    PropFeather,
    /// Carburetor heat control.
    CarbHeat,
}

impl LegacyMissing {
    const fn display_name(self) -> &'static str {
        planning::legacy_name(self)
    }
}

/// Continuous axis channel that can drive one or more cockpit controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AxisChannel {
    /// Bipolar pitch stick/column (`-1..=1`).
    Pitch,
    /// Bipolar roll stick/wheel (`-1..=1`).
    Roll,
    /// Bipolar rudder pedals (`-1..=1`).
    Yaw,
    /// Unipolar combined throttle (`0..=1`).
    ThrustAll,
    /// Unipolar single-engine thrust lever (`0..=1`).
    ThrustEngine(u8),
    /// Unipolar wheel brake axis (`0..=1`).
    WheelBrake,
}

impl AxisChannel {
    /// Whether this axis spans `-1..=1` around its rest position.
    #[must_use]
    pub const fn is_bipolar(self) -> bool {
        matches!(self, Self::Pitch | Self::Roll | Self::Yaw)
    }

    /// The role target driven by this axis channel.
    #[must_use]
    pub const fn target(self) -> RoleTarget {
        match self {
            Self::Pitch => RoleTarget::Exact(Role::Pitch),
            Self::Roll => RoleTarget::Exact(Role::Roll),
            Self::Yaw => RoleTarget::Exact(Role::Yaw),
            Self::ThrustAll => RoleTarget::AllThrustLevers,
            Self::ThrustEngine(n) => RoleTarget::Exact(Role::ThrustLever(n)),
            Self::WheelBrake => RoleTarget::Exact(Role::WheelBrake),
        }
    }
}

/// Action requested against a role target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RoleCommand {
    /// Advance detents or marks by `delta` steps without wrapping.
    Step(i8),
    /// Toggle matched controls between rest and active.
    Toggle,
    /// Set matched controls explicitly active (`true`) or at rest (`false`).
    SetActive(bool),
    /// Hold a momentary or range control (`true`) or release it (`false`).
    Hold(bool),
    /// Set a continuous axis channel to normalized `norm`.
    Axis {
        /// Which axis channel changed.
        channel: AxisChannel,
        /// Normalized value (`-1..=1` bipolar or `0..=1` unipolar).
        norm: f64,
        /// Whether the pilot actively commanded this axis (skips initial passive seed).
        explicit: bool,
    },
}

/// Result of dispatching one [`RoleCommand`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RoleOutcome {
    /// Validated crew actions to submit to the flight.
    pub actions: Vec<CrewAction>,
    /// Optional pilot-facing notice (guard refusal or first missing-role message).
    pub notice: Option<String>,
    /// Whether any matched control stands active after applying the actions.
    pub active_after: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum MissingKey {
    Target(RoleTarget),
    Legacy(LegacyMissing),
}

/// Stateful dispatcher mapping role-based keys, holds, and axes into validated
/// [`CrewAction`]s while preventing axes from fighting pointer hands.
#[derive(Debug, Default)]
pub struct RoleDriver {
    told_missing: BTreeSet<MissingKey>,
    held_by_role: BTreeSet<ControlId>,
    ever_held_by_role: BTreeSet<ControlId>,
    pointer_held: BTreeSet<ControlId>,
    last_axis: BTreeMap<(AxisChannel, ControlId), f64>,
    guard_reported_axis: BTreeSet<(AxisChannel, ControlId)>,
}

impl RoleDriver {
    /// Clears all per-flight state (notices, held keys, pointer holds, axis baselines).
    pub fn reset(&mut self) {
        self.told_missing.clear();
        self.held_by_role.clear();
        self.ever_held_by_role.clear();
        self.pointer_held.clear();
        self.last_axis.clear();
        self.guard_reported_axis.clear();
    }

    /// Marks whether a mouse or touch pointer currently holds `id`.
    pub fn set_pointer_held(&mut self, id: ControlId, held: bool) {
        if held {
            self.pointer_held.insert(id);
        } else {
            self.pointer_held.remove(&id);
        }
    }

    /// Clears all active pointer holds.
    pub fn clear_pointer_held(&mut self) {
        self.pointer_held.clear();
    }

    /// Returns a once-per-flight notice for a legacy key with no role on this aircraft.
    pub fn missing_legacy(&mut self, missing: LegacyMissing) -> Option<String> {
        if self.told_missing.insert(MissingKey::Legacy(missing)) {
            Some(format!(
                "NO {} CONTROL IN THIS AIRCRAFT",
                missing.display_name()
            ))
        } else {
            None
        }
    }

    /// Returns whether any matched control currently stands away from rest.
    #[must_use]
    pub fn any_active(cockpit: &Cockpit, positions: &Positions, target: RoleTarget) -> bool {
        matching(cockpit, target).into_iter().any(|(id, ctrl)| {
            positions
                .standing(id)
                .is_some_and(|standing| is_active(ctrl, standing))
        })
    }

    /// Dispatches `cmd` against all cockpit controls matching `target`.
    pub fn apply(
        &mut self,
        cockpit: &Cockpit,
        positions: &Positions,
        target: RoleTarget,
        cmd: RoleCommand,
    ) -> RoleOutcome {
        let matched = matching(cockpit, target);
        if matched.is_empty() {
            return self.missing_for_command(target, cmd);
        }
        let mut scratch = positions.clone();
        let mut out = RoleOutcome::default();
        match cmd {
            RoleCommand::Step(delta) => {
                apply_step(cockpit, &mut scratch, &matched, delta, &mut out)
            }
            RoleCommand::Toggle => {
                let want = toggle_target(&scratch, &matched);
                apply_active(cockpit, &mut scratch, &matched, want, &mut out);
            }
            RoleCommand::SetActive(active) => {
                apply_active(cockpit, &mut scratch, &matched, active, &mut out);
            }
            RoleCommand::Hold(pressed) => {
                self.apply_hold(cockpit, &mut scratch, &matched, pressed, &mut out);
            }
            RoleCommand::Axis {
                channel,
                norm,
                explicit,
            } => {
                self.apply_axis(
                    cockpit,
                    &mut scratch,
                    &matched,
                    (channel, norm, explicit),
                    &mut out,
                );
            }
        }
        out.active_after = Some(
            matched
                .iter()
                .any(|(id, ctrl)| scratch.standing(*id).is_some_and(|s| is_active(ctrl, s))),
        );
        out
    }

    /// Synchronizes primary flight axes and combined throttle with cockpit controls.
    pub fn sync_flight_axes(
        &mut self,
        cockpit: &Cockpit,
        positions: &Positions,
        controls: ControlInputs,
        throttle_explicit: bool,
    ) -> RoleOutcome {
        let mut combined = RoleOutcome::default();
        let channels = [
            (AxisChannel::Pitch, controls.pitch, false),
            (AxisChannel::Roll, controls.roll, false),
            (AxisChannel::Yaw, controls.yaw, false),
            (AxisChannel::ThrustAll, controls.throttle, throttle_explicit),
        ];
        for (channel, norm, explicit) in channels {
            let cmd = RoleCommand::Axis {
                channel,
                norm,
                explicit,
            };
            let outcome = self.apply(cockpit, positions, channel.target(), cmd);
            combined.actions.extend(outcome.actions);
            if combined.notice.is_none() {
                combined.notice = outcome.notice;
            }
        }
        combined
    }

    /// Releases every control held via role keys/buttons and clears pointer holds.
    pub fn release_all_held(
        &mut self,
        cockpit: &Cockpit,
        positions: &Positions,
    ) -> Vec<CrewAction> {
        let held = std::mem::take(&mut self.held_by_role);
        self.pointer_held.clear();
        let mut actions = Vec::new();
        for id in held {
            if let (Some(ctrl), Some(standing)) = (cockpit.control(id), positions.standing(id)) {
                let work = release_work(ctrl, standing);
                actions.push(work_action(id, work));
            }
        }
        actions
    }

    /// Releases any range or detent control that was held earlier by a role key in this
    /// flight, is no longer held now, and stands away from rest after a rewind.
    pub fn release_unheld_after_rewind(
        &mut self,
        cockpit: &Cockpit,
        positions: &Positions,
    ) -> Vec<CrewAction> {
        let mut actions = Vec::new();
        for &id in &self.ever_held_by_role {
            if self.held_by_role.contains(&id) {
                continue;
            }
            if let (Some(ctrl), Some(standing)) = (cockpit.control(id), positions.standing(id))
                && is_active(ctrl, standing)
            {
                let work = release_work(ctrl, standing);
                actions.push(work_action(id, work));
            }
        }
        actions
    }

    fn missing_for_command(&mut self, target: RoleTarget, cmd: RoleCommand) -> RoleOutcome {
        let quiet = matches!(
            cmd,
            RoleCommand::Axis {
                channel: AxisChannel::Pitch
                    | AxisChannel::Roll
                    | AxisChannel::Yaw
                    | AxisChannel::ThrustAll,
                ..
            } | RoleCommand::Axis {
                explicit: false,
                ..
            } | RoleCommand::Hold(false)
        );
        if quiet {
            return RoleOutcome::default();
        }
        let notice = self
            .told_missing
            .insert(MissingKey::Target(target))
            .then(|| format!("NO {} CONTROL IN THIS AIRCRAFT", target.display_name()));
        RoleOutcome {
            notice,
            ..RoleOutcome::default()
        }
    }

    fn apply_hold(
        &mut self,
        cockpit: &Cockpit,
        scratch: &mut Positions,
        matched: &[(ControlId, &Control)],
        pressed: bool,
        out: &mut RoleOutcome,
    ) {
        for &(id, ctrl) in matched {
            let Some(standing) = scratch.standing(id) else {
                continue;
            };
            if pressed {
                let Some(work) = hold_work(ctrl) else {
                    continue;
                };
                if try_work(cockpit, scratch, id, ctrl, work, out) {
                    self.held_by_role.insert(id);
                    self.ever_held_by_role.insert(id);
                }
            } else {
                self.held_by_role.remove(&id);
                let work = release_work(ctrl, standing);
                let _ = try_work(cockpit, scratch, id, ctrl, work, out);
            }
        }
    }

    fn apply_axis(
        &mut self,
        cockpit: &Cockpit,
        scratch: &mut Positions,
        matched: &[(ControlId, &Control)],
        (channel, raw_norm, explicit): (AxisChannel, f64, bool),
        out: &mut RoleOutcome,
    ) {
        if !raw_norm.is_finite() {
            return;
        }
        let norm = if channel.is_bipolar() {
            raw_norm.clamp(-1.0, 1.0)
        } else {
            raw_norm.clamp(0.0, 1.0)
        };
        for &(id, ctrl) in matched {
            let key = (channel, id);
            if self.pointer_held.contains(&id) {
                self.last_axis.insert(key, norm);
                continue;
            }
            let Some(prev) = self.last_axis.get(&key).copied() else {
                self.last_axis.insert(key, norm);
                if explicit {
                    self.drive_one_axis(cockpit, scratch, (id, ctrl), key, norm, out);
                }
                continue;
            };
            if !explicit && (norm - prev).abs() <= AXIS_EPS {
                continue;
            }
            self.drive_one_axis(cockpit, scratch, (id, ctrl), key, norm, out);
        }
    }

    fn drive_one_axis(
        &mut self,
        cockpit: &Cockpit,
        scratch: &mut Positions,
        (id, ctrl): (ControlId, &Control),
        key: (AxisChannel, ControlId),
        norm: f64,
        out: &mut RoleOutcome,
    ) {
        let Some(standing) = scratch.standing(id) else {
            return;
        };
        let Some(target_val) = axis_value(ctrl, standing, key.0.is_bipolar(), norm) else {
            return;
        };
        self.last_axis.insert(key, norm);
        match cockpit.work(scratch, id, ControlWork::To(target_val)) {
            Ok(()) => {
                self.guard_reported_axis.remove(&key);
                out.actions
                    .push(work_action(id, ControlWork::To(target_val)));
            }
            Err(Refused::GuardShut) => {
                if self.guard_reported_axis.insert(key) && out.notice.is_none() {
                    out.notice = Some(guard_notice(ctrl));
                }
            }
            Err(_) => {}
        }
    }
}
