//! Closed-loop deterministic EMSO engine with SAIF arbitration, CAL output, and snapshot/fork.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sim_geo::Geodetic;
use sim_oms::{
    AnalyticalLinkEmulator, ApertureAllocationRequest, ApertureArbiter, ApertureCapability,
    CalEnvelope, CalQos, CalTopic, CalTransport, DeterministicCalBus, SharedApertureCatalog,
};
use sim_spacetime::{ContentHash, DomainHasher, SimInstant};

use crate::evaluators::{evaluate_esm, evaluate_gnss, evaluate_radars, summarize_grants};
use crate::{EmitterSpec, EmsoError, EmsoStepReport, ReceiverSpec};

/// Serializable exact snapshot of an [`EmsoWorld`] for branching and Monte Carlo forks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmsoWorldSnapshot {
    aperture_catalog: SharedApertureCatalog,
    emitters: BTreeMap<String, EmitterSpec>,
    receivers: BTreeMap<String, ReceiverSpec>,
    step_index: u64,
    total_blanking_pulses: u64,
    total_inhibit_signals: u64,
    total_intercepts: u64,
    /// Deterministic SHA-256 content digest captured with this snapshot.
    pub snapshot_digest: ContentHash,
}

/// Deterministic sans-IO EMSO simulation engine enforcing OMS SAIF aperture arbitration.
#[derive(Debug, Clone)]
pub struct EmsoWorld {
    aperture_catalog: SharedApertureCatalog,
    emitters: BTreeMap<String, EmitterSpec>,
    receivers: BTreeMap<String, ReceiverSpec>,
    step_index: u64,
    total_blanking_pulses: u64,
    total_inhibit_signals: u64,
    total_intercepts: u64,
    link_demod_threshold_db: f64,
}

impl Default for EmsoWorld {
    fn default() -> Self {
        Self::new()
    }
}

impl EmsoWorld {
    /// Creates an empty EMSO world with default demodulation threshold (`8.0` dB).
    #[must_use]
    pub fn new() -> Self {
        Self {
            aperture_catalog: SharedApertureCatalog::new(),
            emitters: BTreeMap::new(),
            receivers: BTreeMap::new(),
            step_index: 0,
            total_blanking_pulses: 0,
            total_inhibit_signals: 0,
            total_intercepts: 0,
            link_demod_threshold_db: 8.0,
        }
    }

    /// Registers a shared RF aperture capability in the SAIF catalog.
    pub fn register_aperture(&mut self, capability: ApertureCapability) {
        self.aperture_catalog.register(capability);
    }

    /// Registers or updates an emitter specification.
    pub fn register_emitter(&mut self, emitter: EmitterSpec) -> Result<(), EmsoError> {
        if !emitter.band.is_valid()
            || !emitter.center_freq_hz.is_finite()
            || emitter.center_freq_hz <= 0.0
            || !emitter.bandwidth_hz.is_finite()
            || emitter.bandwidth_hz <= 0.0
        {
            return Err(EmsoError::InvalidParameter {
                parameter: "emitter",
                detail: format!(
                    "invalid RF band or carrier parameters on `{}`",
                    emitter.id.0
                ),
            });
        }
        self.emitters.insert(emitter.id.0.clone(), emitter);
        Ok(())
    }

    /// Registers or updates a platform receiver specification.
    pub fn register_receiver(&mut self, receiver: ReceiverSpec) -> Result<(), EmsoError> {
        if !receiver.band.is_valid()
            || !receiver.bandwidth_hz.is_finite()
            || receiver.bandwidth_hz <= 0.0
            || !receiver.rcs_m2.is_finite()
            || receiver.rcs_m2 <= 0.0
        {
            return Err(EmsoError::InvalidParameter {
                parameter: "receiver",
                detail: format!("invalid receiver or RCS parameters on `{}`", receiver.id.0),
            });
        }
        self.receivers.insert(receiver.id.0.clone(), receiver);
        Ok(())
    }

    /// Updates an emitter's geodetic position.
    pub fn set_emitter_position(&mut self, id: &str, pos: Geodetic) -> Result<(), EmsoError> {
        let Some(emitter) = self.emitters.get_mut(id) else {
            return Err(EmsoError::EmitterNotFound(id.to_owned()));
        };
        emitter.position = pos;
        Ok(())
    }

    /// Enables or disables radiation for a registered emitter.
    pub fn set_emitter_active(&mut self, id: &str, active: bool) -> Result<(), EmsoError> {
        let Some(emitter) = self.emitters.get_mut(id) else {
            return Err(EmsoError::EmitterNotFound(id.to_owned()));
        };
        emitter.active = active;
        Ok(())
    }

    /// Updates a receiver/target platform's geodetic position.
    pub fn set_receiver_position(&mut self, id: &str, pos: Geodetic) -> Result<(), EmsoError> {
        let Some(receiver) = self.receivers.get_mut(id) else {
            return Err(EmsoError::ReceiverNotFound(id.to_owned()));
        };
        receiver.position = pos;
        Ok(())
    }

    /// Advances the closed-loop EMSO model by one tick, arbitrating SAIF apertures,
    /// computing radar detections, ESM intercepts, GNSS impairments, and optional CAL outputs.
    pub fn step(
        &mut self,
        at: SimInstant,
        look_thru_requests: &[ApertureAllocationRequest],
        cal_bus: Option<&mut DeterministicCalBus>,
    ) -> Result<EmsoStepReport, EmsoError> {
        let arbiter = ApertureArbiter::new(self.aperture_catalog.clone());
        let aperture_grants = arbiter.arbitrate(look_thru_requests)?;
        let (blanked, inhibited, blanking_pulses, inhibit_signals) =
            summarize_grants(&aperture_grants);

        let mut emulator = AnalyticalLinkEmulator {
            demod_threshold_db: self.link_demod_threshold_db,
        };
        let (radar_observations, mut link_evaluations) = evaluate_radars(
            &self.emitters,
            &self.receivers,
            at,
            &blanked,
            &inhibited,
            &mut emulator,
        )?;
        let (esm_intercepts, esm_links) =
            evaluate_esm(&self.emitters, &self.receivers, at, &mut emulator)?;
        link_evaluations.extend(esm_links);
        let gnss_impairments = evaluate_gnss(&self.emitters, &self.receivers, at)?;

        let mut cal_messages_published = 0_u64;
        if let Some(bus) = cal_bus {
            for intercept in &esm_intercepts {
                bus.publish(CalEnvelope {
                    seq: 0,
                    epoch: 0,
                    topic: CalTopic(String::from("uci.SignalReport")),
                    source: intercept.receiver_id.clone(),
                    sent_at: at,
                    deliver_at: at,
                    qos: CalQos::ReliableOrdered { depth: 64 },
                    payload: sim_oms::OmsMessage::SignalReport(intercept.to_signal_report()),
                });
                cal_messages_published = cal_messages_published.wrapping_add(1);
            }
        }

        self.step_index = self.step_index.wrapping_add(1);
        self.total_blanking_pulses = self.total_blanking_pulses.wrapping_add(blanking_pulses);
        self.total_inhibit_signals = self.total_inhibit_signals.wrapping_add(inhibit_signals);
        self.total_intercepts = self
            .total_intercepts
            .wrapping_add(esm_intercepts.len() as u64);

        Ok(EmsoStepReport {
            at,
            aperture_grants,
            blanking_pulses_issued: blanking_pulses,
            transmit_inhibits_issued: inhibit_signals,
            radar_observations,
            esm_intercepts,
            gnss_impairments,
            link_evaluations,
            cal_messages_published,
        })
    }

    /// Captures an exact serializable snapshot.
    #[must_use]
    pub fn snapshot(&self) -> EmsoWorldSnapshot {
        EmsoWorldSnapshot {
            aperture_catalog: self.aperture_catalog.clone(),
            emitters: self.emitters.clone(),
            receivers: self.receivers.clone(),
            step_index: self.step_index,
            total_blanking_pulses: self.total_blanking_pulses,
            total_inhibit_signals: self.total_inhibit_signals,
            total_intercepts: self.total_intercepts,
            snapshot_digest: self.state_digest(),
        }
    }

    /// Restores engine state from a previously captured [`EmsoWorldSnapshot`].
    pub fn restore(&mut self, snapshot: &EmsoWorldSnapshot) {
        self.aperture_catalog = snapshot.aperture_catalog.clone();
        self.emitters = snapshot.emitters.clone();
        self.receivers = snapshot.receivers.clone();
        self.step_index = snapshot.step_index;
        self.total_blanking_pulses = snapshot.total_blanking_pulses;
        self.total_inhibit_signals = snapshot.total_inhibit_signals;
        self.total_intercepts = snapshot.total_intercepts;
    }

    /// Forks an independent world clone from `snapshot`.
    #[must_use]
    pub fn fork(snapshot: &EmsoWorldSnapshot) -> Self {
        let mut world = Self::new();
        world.restore(snapshot);
        world
    }

    /// Computes a deterministic SHA-256 content digest over EMSO world state and counters.
    #[must_use]
    pub fn state_digest(&self) -> ContentHash {
        let mut hasher = DomainHasher::new(b"sim-emso/world/v1");
        hasher.write_u64(self.step_index);
        hasher.write_u64(self.total_blanking_pulses);
        hasher.write_u64(self.total_inhibit_signals);
        hasher.write_u64(self.total_intercepts);
        hasher.write_u64(self.emitters.len() as u64);
        for (id, em) in &self.emitters {
            hasher.write_bytes(id.as_bytes());
            hasher.write_u8(u8::from(em.active));
            hasher.write_u64(em.position.lat_rad.to_bits());
            hasher.write_u64(em.position.lon_rad.to_bits());
            hasher.write_u64(em.position.height_m.to_bits());
            hasher.write_u64(em.tx_power_dbm.to_bits());
        }
        hasher.write_u64(self.receivers.len() as u64);
        for (id, rx) in &self.receivers {
            hasher.write_bytes(id.as_bytes());
            hasher.write_u64(rx.position.lat_rad.to_bits());
            hasher.write_u64(rx.position.lon_rad.to_bits());
            hasher.write_u64(rx.position.height_m.to_bits());
        }
        hasher.finish()
    }
}
