//! Multi-vehicle GCS monitor and fenced single-vehicle release-before-take lease slot.

use std::collections::BTreeMap;

use pilotage_client_session::{ClientAction, ClientConfig, ClientEngine, TransportEvent};
use pilotage_protocol::{Generation, ScopeId, VehicleId};
use serde::{Deserialize, Serialize};

use crate::error::PilotageAdapterError;

/// Backing host runtime kind for a monitored vehicle endpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VehicleEndpointKind {
    /// Simulated vehicle served by `pilotage-host-core`.
    SimulatedHost,
    /// Real aircraft served by `session-host --adapter dji`.
    RealDjiAdapter,
}

/// Connection and identity metadata for one selectable vehicle endpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VehicleEndpointSpec {
    /// Stable endpoint identifier (e.g. `"sim-c172-1"`, `"dji-mavic-1"`).
    pub id: String,
    /// Human-readable label shown in the EFB vehicle switcher.
    pub label: String,
    /// Backing host kind (`SimulatedHost` vs `RealDjiAdapter`).
    pub kind: VehicleEndpointKind,
    /// Transport endpoint URI (WebTransport / WebSocket / local bridge).
    pub uri: String,
    /// Canonical Pilotage vehicle ID.
    pub vehicle_id: VehicleId,
    /// Primary control scope requested on takeover (e.g. `DIRECT_SCOPE` or `MOTION_SCOPE`).
    pub scope: ScopeId,
}

/// Fenced lifecycle state of the EFB's single-vehicle control takeover slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ControlLeaseState {
    /// Read-only observation across all endpoints (no control lease held).
    Observing,
    /// Lease request emitted; awaiting host response carrying a fenced [`Generation`].
    PendingTake {
        /// Target endpoint identifier.
        endpoint_id: String,
        /// Target Pilotage vehicle ID.
        vehicle_id: VehicleId,
        /// Target control scope.
        scope: ScopeId,
    },
    /// Active fenced control lease held for exactly one `(vehicle_id, scope)`.
    Held {
        /// Holding endpoint identifier.
        endpoint_id: String,
        /// Controlled Pilotage vehicle ID.
        vehicle_id: VehicleId,
        /// Controlled scope.
        scope: ScopeId,
        /// Authoritative fencing generation issued by the Pilotage host.
        generation: Generation,
    },
    /// Release requested; takeover of any other vehicle stays blocked until confirmed released.
    PendingRelease {
        /// Endpoint releasing control.
        endpoint_id: String,
        /// Vehicle being released.
        vehicle_id: VehicleId,
        /// Scope being released.
        scope: ScopeId,
        /// Fencing generation being relinquished.
        generation: Generation,
    },
}

/// Single-vehicle takeover guard tracking real fenced [`Generation`] tokens.
///
/// Replaces any local-only boolean "has control" flag: only one vehicle/scope can occupy this
/// slot at a time, and taking another vehicle is rejected until the current lease is released.
#[derive(Clone, Debug)]
pub struct VehicleTakeoverSlot {
    state: ControlLeaseState,
    high_water_generation: BTreeMap<(u64, String), u64>,
}

impl Default for VehicleTakeoverSlot {
    fn default() -> Self {
        Self::new()
    }
}

impl VehicleTakeoverSlot {
    /// Creates an unoccupied slot in [`ControlLeaseState::Observing`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: ControlLeaseState::Observing,
            high_water_generation: BTreeMap::new(),
        }
    }

    /// Current fenced lease state.
    #[must_use]
    pub const fn state(&self) -> &ControlLeaseState {
        &self.state
    }

    /// Currently active fenced [`Generation`], if this slot holds a live lease.
    #[must_use]
    pub const fn active_generation(&self) -> Option<Generation> {
        match self.state {
            ControlLeaseState::Held { generation, .. } => Some(generation),
            _ => None,
        }
    }

    /// Endpoint ID currently occupying the slot (pending or held), if any.
    #[must_use]
    pub fn occupying_endpoint(&self) -> Option<&str> {
        match &self.state {
            ControlLeaseState::Observing => None,
            ControlLeaseState::PendingTake { endpoint_id, .. }
            | ControlLeaseState::Held { endpoint_id, .. }
            | ControlLeaseState::PendingRelease { endpoint_id, .. } => Some(endpoint_id.as_str()),
        }
    }

    /// Marks `endpoint` as pending lease acquisition, rejecting if another endpoint occupies the slot.
    ///
    /// # Errors
    ///
    /// Returns [`PilotageAdapterError::ReleaseBeforeTakeRequired`] when the slot is not idle.
    pub fn begin_take(
        &mut self,
        endpoint: &VehicleEndpointSpec,
    ) -> Result<(), PilotageAdapterError> {
        if let Some(held) = self.occupying_endpoint() {
            return Err(PilotageAdapterError::ReleaseBeforeTakeRequired {
                held: held.to_owned(),
                requested: endpoint.id.clone(),
            });
        }
        self.state = ControlLeaseState::PendingTake {
            endpoint_id: endpoint.id.clone(),
            vehicle_id: endpoint.vehicle_id,
            scope: endpoint.scope.clone(),
        };
        Ok(())
    }

    /// Records a host-granted fenced [`Generation`] for `endpoint_id`, rejecting stale values.
    ///
    /// # Errors
    ///
    /// Returns [`PilotageAdapterError::NoActiveLease`] or [`PilotageAdapterError::StaleGeneration`].
    pub fn record_grant(
        &mut self,
        endpoint_id: &str,
        vehicle_id: VehicleId,
        scope: ScopeId,
        generation: Generation,
    ) -> Result<(), PilotageAdapterError> {
        if let Some(occupied) = self.occupying_endpoint()
            && occupied != endpoint_id
        {
            return Err(PilotageAdapterError::ReleaseBeforeTakeRequired {
                held: occupied.to_owned(),
                requested: endpoint_id.to_owned(),
            });
        }
        let key = (vehicle_id.as_u64(), scope.as_str().to_owned());
        if let Some(&prev) = self.high_water_generation.get(&key)
            && generation.as_u64() <= prev
        {
            return Err(PilotageAdapterError::StaleGeneration {
                endpoint_id: endpoint_id.to_owned(),
                current: prev,
                received: generation.as_u64(),
            });
        }
        self.high_water_generation.insert(key, generation.as_u64());
        self.state = ControlLeaseState::Held {
            endpoint_id: endpoint_id.to_owned(),
            vehicle_id,
            scope,
            generation,
        };
        Ok(())
    }

    /// Transitions a held lease into [`ControlLeaseState::PendingRelease`].
    ///
    /// # Errors
    ///
    /// Returns [`PilotageAdapterError::NoActiveLease`] if `endpoint_id` does not hold the lease.
    pub fn begin_release(&mut self, endpoint_id: &str) -> Result<Generation, PilotageAdapterError> {
        match &self.state {
            ControlLeaseState::Held {
                endpoint_id: held,
                vehicle_id,
                scope,
                generation,
            } if held == endpoint_id => {
                let lease_gen = *generation;
                self.state = ControlLeaseState::PendingRelease {
                    endpoint_id: held.clone(),
                    vehicle_id: *vehicle_id,
                    scope: scope.clone(),
                    generation: lease_gen,
                };
                Ok(lease_gen)
            }
            _ => Err(PilotageAdapterError::NoActiveLease(endpoint_id.to_owned())),
        }
    }

    /// Completes lease release (or clears a cancelled/denied pending request), returning to observing.
    pub fn confirm_released(&mut self, endpoint_id: &str) -> bool {
        if self.occupying_endpoint() == Some(endpoint_id) {
            self.state = ControlLeaseState::Observing;
            true
        } else {
            false
        }
    }
}

/// Manages selectable Pilotage endpoints (simulated and real DJI), delegates protocol handling
/// to [`ClientEngine`], and enforces single-vehicle release-before-take fencing.
#[derive(Debug)]
pub struct EfbGcsMonitor {
    endpoints: BTreeMap<String, VehicleEndpointSpec>,
    active_monitored_id: Option<String>,
    engine: ClientEngine,
    takeover: VehicleTakeoverSlot,
}

impl EfbGcsMonitor {
    /// Creates a read-only GCS monitor backed by a fresh [`ClientEngine`].
    #[must_use]
    pub fn new(config: ClientConfig) -> Self {
        Self {
            endpoints: BTreeMap::new(),
            active_monitored_id: None,
            engine: ClientEngine::new(config),
            takeover: VehicleTakeoverSlot::new(),
        }
    }

    /// Registers a simulated (`pilotage-host-core`) or real DJI (`session-host --adapter dji`)
    /// vehicle endpoint.
    ///
    /// # Errors
    ///
    /// Returns [`PilotageAdapterError::InvalidEndpoint`] when `id` or `uri` is blank.
    pub fn register_endpoint(
        &mut self,
        spec: VehicleEndpointSpec,
    ) -> Result<(), PilotageAdapterError> {
        if spec.id.trim().is_empty() || spec.uri.trim().is_empty() {
            return Err(PilotageAdapterError::InvalidEndpoint {
                id: spec.id,
                reason: "endpoint id and uri must be non-empty",
            });
        }
        if self.active_monitored_id.is_none() {
            self.active_monitored_id = Some(spec.id.clone());
        }
        self.endpoints.insert(spec.id.clone(), spec);
        Ok(())
    }

    /// Switches which vehicle endpoint is monitored (read-only view switch).
    ///
    /// Does **not** automatically transfer control; any existing lease remains fenced to its
    /// owning vehicle until explicitly released.
    ///
    /// # Errors
    ///
    /// Returns [`PilotageAdapterError::UnknownEndpoint`] if `endpoint_id` is not registered.
    pub fn select_monitored_endpoint(
        &mut self,
        endpoint_id: &str,
    ) -> Result<&VehicleEndpointSpec, PilotageAdapterError> {
        let Some(spec) = self.endpoints.get(endpoint_id) else {
            return Err(PilotageAdapterError::UnknownEndpoint(
                endpoint_id.to_owned(),
            ));
        };
        self.active_monitored_id = Some(endpoint_id.to_owned());
        Ok(spec)
    }

    /// Currently monitored vehicle endpoint, if any.
    #[must_use]
    pub fn active_monitored_endpoint(&self) -> Option<&VehicleEndpointSpec> {
        self.active_monitored_id
            .as_deref()
            .and_then(|id| self.endpoints.get(id))
    }

    /// All registered endpoints in deterministic ID order.
    #[must_use]
    pub fn endpoints(&self) -> Vec<&VehicleEndpointSpec> {
        self.endpoints.values().collect()
    }

    /// Borrows the fenced single-vehicle [`VehicleTakeoverSlot`].
    #[must_use]
    pub const fn takeover_slot(&self) -> &VehicleTakeoverSlot {
        &self.takeover
    }

    /// Borrows the underlying sans-IO [`ClientEngine`].
    #[must_use]
    pub const fn engine(&self) -> &ClientEngine {
        &self.engine
    }

    /// Feeds a [`TransportEvent`] into [`ClientEngine`] and synchronizes the fenced slot when a
    /// lease is granted, revoked, or lost on reconnect.
    pub fn handle_transport_event(
        &mut self,
        event: TransportEvent,
        now_ms: u64,
    ) -> Vec<ClientAction> {
        let is_lost = matches!(event, TransportEvent::TransportLost { .. });
        let actions = self.engine.handle(event, now_ms);
        if is_lost {
            if let Some(id) = self.takeover.occupying_endpoint().map(str::to_owned) {
                self.takeover.confirm_released(&id);
            }
            return actions;
        }
        self.sync_slot_from_engine();
        actions
    }

    /// Requests a control lease for `endpoint_id` via [`ClientEngine::request_lease`], enforcing
    /// strict single-vehicle release-before-take.
    ///
    /// # Errors
    ///
    /// Returns [`PilotageAdapterError::UnknownEndpoint`] or
    /// [`PilotageAdapterError::ReleaseBeforeTakeRequired`].
    pub fn request_takeover(
        &mut self,
        endpoint_id: &str,
    ) -> Result<Vec<ClientAction>, PilotageAdapterError> {
        let Some(spec) = self.endpoints.get(endpoint_id).cloned() else {
            return Err(PilotageAdapterError::UnknownEndpoint(
                endpoint_id.to_owned(),
            ));
        };
        self.takeover.begin_take(&spec)?;
        let actions = self
            .engine
            .request_lease(spec.vehicle_id.as_u64(), spec.scope.as_str());
        if actions.is_empty() {
            // Engine was not yet admitted; leave the slot observing instead of wedged pending.
            self.takeover.confirm_released(&spec.id);
        }
        Ok(actions)
    }

    /// Releases the currently held lease and returns the [`ClientEngine::release_lease`] actions.
    ///
    /// # Errors
    ///
    /// Returns [`PilotageAdapterError::NoActiveLease`] if no lease is held on `endpoint_id`.
    pub fn release_control(
        &mut self,
        endpoint_id: &str,
    ) -> Result<Vec<ClientAction>, PilotageAdapterError> {
        let _prev_gen = self.takeover.begin_release(endpoint_id)?;
        let Some(spec) = self.endpoints.get(endpoint_id) else {
            self.takeover.confirm_released(endpoint_id);
            return Err(PilotageAdapterError::UnknownEndpoint(
                endpoint_id.to_owned(),
            ));
        };
        Ok(self
            .engine
            .release_lease(spec.vehicle_id.as_u64(), spec.scope.as_str()))
    }

    /// Explicitly confirms that a pending release completed on the host.
    pub fn confirm_release(&mut self, endpoint_id: &str) -> bool {
        self.takeover.confirm_released(endpoint_id)
    }

    /// Synchronizes [`VehicleTakeoverSlot`] from [`ClientEngine::control_generation`] after host
    /// authority messages arrive.
    pub fn sync_slot_from_engine(&mut self) {
        let Some((id, vehicle_id, scope)) = (match self.takeover.state() {
            ControlLeaseState::PendingTake {
                endpoint_id,
                vehicle_id,
                scope,
            }
            | ControlLeaseState::Held {
                endpoint_id,
                vehicle_id,
                scope,
                ..
            } => Some((endpoint_id.clone(), *vehicle_id, scope.clone())),
            ControlLeaseState::Observing | ControlLeaseState::PendingRelease { .. } => None,
        }) else {
            return;
        };
        match self
            .engine
            .control_generation(vehicle_id.as_u64(), scope.as_str())
        {
            Some(lease_gen) => {
                let _ignored =
                    self.takeover
                        .record_grant(&id, vehicle_id, scope, Generation::new(lease_gen));
            }
            None if matches!(self.takeover.state(), ControlLeaseState::Held { .. }) => {
                self.takeover.confirm_released(&id);
            }
            None => {}
        }
    }
}
