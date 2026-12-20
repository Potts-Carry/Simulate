//! Functional subsystem and service damage model driven by OMS state machines.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sim_oms::{
    ElementId, ServiceState, ServiceStateMachine, StatusPeriodSec, SubsystemState,
    SubsystemStateMachine, TransitionTrigger,
};
use sim_spacetime::SimInstant;

use crate::EffectsError;

const DEGRADED_INTEGRITY_THRESHOLD: f64 = 0.70;
const TERMINAL_INTEGRITY_THRESHOLD: f64 = 0.25;

/// Tracked physical integrity and OMS lifecycle machine for one platform subsystem.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubsystemDamageState {
    /// Subsystem OMS element identifier.
    pub subsystem_id: ElementId,
    /// Authoritative OMS Figure 6.2-3 state machine.
    pub machine: SubsystemStateMachine,
    /// Functional integrity fraction in `[0.0, 1.0]`.
    pub integrity: f64,
    /// Severity of the most recent hit applied.
    pub last_hit_severity: f64,
}

impl SubsystemDamageState {
    /// Creates a new subsystem damage tracker initialized to `initial_state`.
    #[must_use]
    pub fn new(subsystem_id: ElementId, initial_state: SubsystemState, at: SimInstant) -> Self {
        Self {
            subsystem_id,
            machine: SubsystemStateMachine::new(initial_state, at, StatusPeriodSec::default()),
            integrity: 1.0,
            last_hit_severity: 0.0,
        }
    }
}

/// Tracked physical integrity and OMS lifecycle machine for one platform service.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServiceDamageState {
    /// Service OMS element identifier.
    pub service_id: ElementId,
    /// Authoritative OMS Figure 6.1-3 state machine.
    pub machine: ServiceStateMachine,
    /// Functional integrity fraction in `[0.0, 1.0]`.
    pub integrity: f64,
    /// Severity of the most recent hit applied.
    pub last_hit_severity: f64,
}

impl ServiceDamageState {
    /// Creates a new service damage tracker initialized into `Normal` (via valid transition).
    pub fn new_operational(service_id: ElementId, at: SimInstant) -> Result<Self, EffectsError> {
        let mut machine = ServiceStateMachine::new(at, StatusPeriodSec::default());
        machine.transition(at, ServiceState::Normal, TransitionTrigger::Automatic)?;
        Ok(Self {
            service_id,
            machine,
            integrity: 1.0,
            last_hit_severity: 0.0,
        })
    }
}

/// Recorded OMS subsystem transition emitted during damage resolution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubsystemDamageTransition {
    /// Affected subsystem identifier.
    pub subsystem_id: ElementId,
    /// Previous OMS subsystem state.
    pub from: SubsystemState,
    /// New OMS subsystem state.
    pub to: SubsystemState,
    /// Trigger recorded on the state machine.
    pub trigger: TransitionTrigger,
    /// Remaining functional integrity in `[0.0, 1.0]`.
    pub integrity_after: f64,
}

/// Recorded OMS service transition emitted during damage resolution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServiceDamageTransition {
    /// Affected service identifier.
    pub service_id: ElementId,
    /// Previous OMS service state.
    pub from: ServiceState,
    /// New OMS service state.
    pub to: ServiceState,
    /// Trigger recorded on the state machine.
    pub trigger: TransitionTrigger,
    /// Remaining functional integrity in `[0.0, 1.0]`.
    pub integrity_after: f64,
}

/// Per-platform collection of OMS-backed subsystems and services subject to combat damage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlatformDamageRecord {
    /// Platform OMS element identifier.
    pub platform_id: ElementId,
    /// Subsystems keyed by element identifier string.
    pub subsystems: BTreeMap<String, SubsystemDamageState>,
    /// Services keyed by element identifier string.
    pub services: BTreeMap<String, ServiceDamageState>,
}

impl PlatformDamageRecord {
    /// Creates an empty damage record for `platform_id`.
    #[must_use]
    pub fn new(platform_id: ElementId) -> Self {
        Self {
            platform_id,
            subsystems: BTreeMap::new(),
            services: BTreeMap::new(),
        }
    }

    /// Registers a subsystem initialized in `initial_state`.
    pub fn add_subsystem(
        &mut self,
        subsystem_id: ElementId,
        initial_state: SubsystemState,
        at: SimInstant,
    ) {
        self.subsystems.insert(
            subsystem_id.0.clone(),
            SubsystemDamageState::new(subsystem_id, initial_state, at),
        );
    }

    /// Registers a service initialized in [`ServiceState::Normal`].
    pub fn add_service(
        &mut self,
        service_id: ElementId,
        at: SimInstant,
    ) -> Result<(), EffectsError> {
        let state = ServiceDamageState::new_operational(service_id.clone(), at)?;
        self.services.insert(service_id.0, state);
        Ok(())
    }

    /// Returns `true` when all tracked subsystems are `Shutdown` or all tracked services are `Inoperable`.
    #[must_use]
    pub fn is_killed(&self) -> bool {
        let sub_kill = !self.subsystems.is_empty()
            && self
                .subsystems
                .values()
                .all(|s| s.machine.state() == SubsystemState::Shutdown);
        let svc_kill = !self.services.is_empty()
            && self
                .services
                .values()
                .all(|s| s.machine.state() == ServiceState::Inoperable);
        sub_kill || svc_kill
    }

    /// Applies normalized physical hit severity `severity` in `[0.0, 1.0]` across all
    /// subsystems and services, driving valid OMS fault transitions.
    pub fn apply_hit(
        &mut self,
        at: SimInstant,
        severity: f64,
    ) -> Result<(Vec<SubsystemDamageTransition>, Vec<ServiceDamageTransition>), EffectsError> {
        let clamped = severity.clamp(0.0, 1.0);
        if clamped <= 0.0 {
            return Ok((Vec::new(), Vec::new()));
        }
        let mut sub_tx = Vec::new();
        for sub in self.subsystems.values_mut() {
            sub.integrity = (sub.integrity - clamped).max(0.0);
            sub.last_hit_severity = clamped;
            let from = sub.machine.state();
            let target = if sub.integrity <= TERMINAL_INTEGRITY_THRESHOLD {
                SubsystemState::Shutdown
            } else if sub.integrity <= DEGRADED_INTEGRITY_THRESHOLD {
                SubsystemState::Degraded
            } else {
                from
            };
            if target != from && sub.machine.can_transition(target, TransitionTrigger::Fault) {
                sub.machine
                    .transition(at, target, TransitionTrigger::Fault)?;
                sub_tx.push(SubsystemDamageTransition {
                    subsystem_id: sub.subsystem_id.clone(),
                    from,
                    to: target,
                    trigger: TransitionTrigger::Fault,
                    integrity_after: sub.integrity,
                });
            }
        }
        let mut svc_tx = Vec::new();
        for svc in self.services.values_mut() {
            svc.integrity = (svc.integrity - clamped).max(0.0);
            svc.last_hit_severity = clamped;
            let from = svc.machine.state();
            let target = if svc.integrity <= TERMINAL_INTEGRITY_THRESHOLD {
                ServiceState::Inoperable
            } else if svc.integrity <= DEGRADED_INTEGRITY_THRESHOLD {
                ServiceState::Degraded
            } else {
                from
            };
            if target != from && svc.machine.can_transition(target, TransitionTrigger::Fault) {
                svc.machine
                    .transition(at, target, TransitionTrigger::Fault)?;
                svc_tx.push(ServiceDamageTransition {
                    service_id: svc.service_id.clone(),
                    from,
                    to: target,
                    trigger: TransitionTrigger::Fault,
                    integrity_after: svc.integrity,
                });
            }
        }
        Ok((sub_tx, svc_tx))
    }
}
