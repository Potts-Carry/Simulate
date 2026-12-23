//! Stateful C2 engine managing cohorts, `TransferFraction`, automatic `BatteryRotationPolicy`,
//! spatial fields, external actors, turn-wave impulses, and frozen partial-info contact tracks.

mod rotation;

use crate::c2::tracks::{
    apply_phase_regime, compute_next_tracks, faction_centroid, overall_centroid, step_one_actor,
    transfer_score,
};
use crate::c2::types::{
    BatteryRotationPolicy, C2Event, CohortConfig, ExternalActor, Faction, MAX_COHORTS,
    SpatialField, TransferFraction, TurnWaveImpulse,
};
use crate::c2::validate::validate_command;
use crate::c2::wire::{SensedContactLobe, SwarmControlCommand};
use crate::preset::FlockParams;
use crate::soa::AgentBuffers;
use crate::world::FlockError;

const MAX_EVENT_LOG: usize = 64;

/// Stateful collective command-and-control engine attached to a [`crate::FlockWorld`].
#[derive(Debug, Clone, Default)]
pub struct C2Engine {
    cohorts: Vec<CohortConfig>,
    fields: Vec<SpatialField>,
    actors: Vec<ExternalActor>,
    turn_waves: Vec<TurnWaveImpulse>,
    rotation_policy: Option<BatteryRotationPolicy>,
    rotations_rtb: [u64; MAX_COHORTS],
    rotations_backfill: [u64; MAX_COHORTS],
    backfill_deficits: [usize; MAX_COHORTS],
    event_log: Vec<C2Event>,
    blue_tracks: Vec<SensedContactLobe>,
    red_tracks: Vec<SensedContactLobe>,
    actor_timer_s: f32,
}

impl C2Engine {
    /// Creates an empty C2 engine with no cohorts, fields, or policies configured.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Looks up a cohort configuration by `cohort_id`.
    #[must_use]
    pub fn cohort(&self, cohort_id: u8) -> Option<&CohortConfig> {
        self.cohorts.iter().find(|c| c.cohort_id == cohort_id)
    }

    /// All configured cohorts.
    #[must_use]
    pub fn cohorts(&self) -> &[CohortConfig] {
        &self.cohorts
    }

    /// All active spatial control fields.
    #[must_use]
    pub fn fields(&self) -> &[SpatialField] {
        &self.fields
    }

    /// All configured external hero actors.
    #[must_use]
    pub fn actors(&self) -> &[ExternalActor] {
        &self.actors
    }

    /// Active transient turn-wave impulses.
    #[must_use]
    pub fn turn_waves(&self) -> &[TurnWaveImpulse] {
        &self.turn_waves
    }

    /// Active battery rotation policy, if configured.
    #[must_use]
    pub fn rotation_policy(&self) -> Option<&BatteryRotationPolicy> {
        self.rotation_policy.as_ref()
    }

    /// Recent C2 events recorded by this engine.
    #[must_use]
    pub fn event_log(&self) -> &[C2Event] {
        &self.event_log
    }

    /// Frozen partial-information enemy contact tracks held by `faction`.
    #[must_use]
    pub fn tracks_for(&self, faction: Faction) -> &[SensedContactLobe] {
        match faction {
            Faction::Blue => &self.blue_tracks,
            Faction::Red => &self.red_tracks,
            Faction::Neutral => &[],
        }
    }

    /// Cumulative RTB rotation count for `cohort_id`.
    #[must_use]
    pub fn rotations_rtb(&self, cohort_id: u8) -> u64 {
        self.rotations_rtb
            .get(usize::from(cohort_id))
            .copied()
            .unwrap_or(0)
    }

    /// Cumulative Reserve backfill count for `cohort_id`.
    #[must_use]
    pub fn rotations_backfill(&self, cohort_id: u8) -> u64 {
        self.rotations_backfill
            .get(usize::from(cohort_id))
            .copied()
            .unwrap_or(0)
    }

    /// Inserts or replaces a cohort configuration.
    pub fn upsert_cohort(&mut self, cfg: CohortConfig) {
        if let Some(slot) = self
            .cohorts
            .iter_mut()
            .find(|c| c.cohort_id == cfg.cohort_id)
        {
            *slot = cfg;
        } else if self.cohorts.len() < MAX_COHORTS {
            self.cohorts.push(cfg);
        }
    }

    /// Inserts or replaces a spatial control field.
    pub fn upsert_field(&mut self, field: SpatialField) {
        if let Some(slot) = self.fields.iter_mut().find(|f| f.id == field.id) {
            *slot = field;
        } else {
            self.fields.push(field);
        }
    }

    /// Removes a spatial control field by `id`.
    pub fn remove_field(&mut self, id: u32) {
        self.fields.retain(|f| f.id != id);
    }

    /// Inserts or replaces an external actor.
    pub fn upsert_actor(&mut self, actor: ExternalActor) {
        if let Some(slot) = self.actors.iter_mut().find(|a| a.id == actor.id) {
            *slot = actor;
        } else {
            self.actors.push(actor);
        }
    }

    /// Removes an external actor by `id`.
    pub fn remove_actor(&mut self, id: u32) {
        self.actors.retain(|a| a.id != id);
    }

    /// Installs or updates the automatic battery rotation policy.
    pub fn set_rotation_policy(&mut self, policy: BatteryRotationPolicy) {
        self.rotation_policy = Some(policy);
    }

    /// Applies a [`SwarmControlCommand`] to this engine, `buffers`, and `params`.
    ///
    /// # Errors
    /// Returns a [`FlockError`] and changes nothing if the command names an unknown cohort, holds
    /// a number that is not finite, exceeds a limit, or needs a renderer this crate does not have.
    pub fn apply_command(
        &mut self,
        cmd: &SwarmControlCommand,
        buffers: &mut AgentBuffers,
        params: &mut FlockParams,
        time_s: f32,
    ) -> Result<Vec<C2Event>, FlockError> {
        validate_command(self, cmd)?;
        let mut emitted = Vec::new();
        match cmd {
            SwarmControlCommand::TransferFraction(tf) => {
                let moved = self.execute_transfer(*tf, buffers);
                if moved > 0 {
                    let ev = C2Event::TransferExecuted {
                        time_s,
                        from_cohort: tf.from_cohort,
                        to_cohort: tf.to_cohort,
                        moved_count: moved,
                    };
                    self.record_event(ev.clone());
                    emitted.push(ev);
                }
            }
            SwarmControlCommand::SetBatteryRotation(policy) => {
                self.set_rotation_policy(policy.clone());
            }
            SwarmControlCommand::UpsertCohort(cfg) => self.upsert_cohort(cfg.clone()),
            SwarmControlCommand::UpsertField(field) => self.upsert_field(*field),
            SwarmControlCommand::RemoveField { id } => self.remove_field(*id),
            SwarmControlCommand::UpsertActor(actor) => self.upsert_actor(actor.clone()),
            SwarmControlCommand::RemoveActor { id } => self.remove_actor(*id),
            SwarmControlCommand::TriggerTurnWave(wave) => {
                self.turn_waves.push(*wave);
                let ev = C2Event::TurnWaveTriggered {
                    time_s,
                    origin: wave.origin,
                    cohort_filter: wave.cohort_filter,
                };
                self.record_event(ev.clone());
                emitted.push(ev);
            }
            SwarmControlCommand::TriggerManualRotation {
                from_cohort,
                fraction,
            } => {
                emitted.extend(self.trigger_manual_rotation(
                    *from_cohort,
                    *fraction,
                    buffers,
                    time_s,
                ));
            }
            SwarmControlCommand::SetPhaseRegime { regime } => {
                apply_phase_regime(*regime, params);
                let ev = C2Event::PhaseRegimeChanged {
                    time_s,
                    regime: *regime,
                };
                self.record_event(ev.clone());
                emitted.push(ev);
            }
            SwarmControlCommand::LoadDrill { .. } | SwarmControlCommand::RequestKeyClip { .. } => {}
        }
        Ok(emitted)
    }

    /// Executes a deterministic [`TransferFraction`] selection over `buffers`.
    pub fn execute_transfer(&mut self, tf: TransferFraction, buffers: &mut AgentBuffers) -> usize {
        let frac = tf.fraction.clamp(0.0, 1.0);
        if tf.from_cohort == tf.to_cohort || frac <= 0.0 {
            return 0;
        }
        let mut candidates: Vec<(usize, f32)> = Vec::new();
        for (i, &cid) in buffers.cohort_id.iter().enumerate() {
            if cid != tf.from_cohort {
                continue;
            }
            candidates.push((i, transfer_score(i, buffers, tf.criteria)));
        }
        if candidates.is_empty() {
            return 0;
        }
        let target_n = ((candidates.len() as f32) * frac).round() as usize;
        let move_n = target_n.clamp(1, candidates.len());
        candidates.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let mut moved = 0_usize;
        for &(idx, _) in candidates.iter().take(move_n) {
            if let Some(slot) = buffers.cohort_id.get_mut(idx) {
                *slot = tf.to_cohort;
                moved = moved.wrapping_add(1);
            }
        }
        moved
    }

    /// Advances active external actors, decays turn-wave impulses, and updates honest
    /// partial-information enemy contact tracks.
    pub fn step_actors_and_tracks(&mut self, dt_s: f32, buffers: &AgentBuffers, step_index: u64) {
        self.actor_timer_s += dt_s;
        for wave in &mut self.turn_waves {
            wave.ttl_s -= dt_s;
        }
        self.turn_waves.retain(|w| w.ttl_s > 0.0);

        let blue_center = faction_centroid(self, buffers, Faction::Blue);
        let red_center = faction_centroid(self, buffers, Faction::Red);
        let all_center = overall_centroid(buffers);
        let t = self.actor_timer_s;
        for actor in &mut self.actors {
            if actor.active {
                step_one_actor(actor, dt_s, t, blue_center, red_center, all_center);
            }
        }
        let blue_next = compute_next_tracks(
            self,
            Faction::Blue,
            &self.blue_tracks,
            dt_s,
            buffers,
            step_index,
        );
        let red_next = compute_next_tracks(
            self,
            Faction::Red,
            &self.red_tracks,
            dt_s,
            buffers,
            step_index,
        );
        self.blue_tracks = blue_next;
        self.red_tracks = red_next;
    }

    /// Returns whether an event is visible to `faction` under partial information.
    #[must_use]
    pub fn event_visible_to(&self, event: &C2Event, faction: Faction) -> bool {
        match event {
            C2Event::TransferExecuted { from_cohort, .. }
            | C2Event::RotationRtb { from_cohort, .. } => self
                .cohort(*from_cohort)
                .is_some_and(|c| c.faction == faction),
            C2Event::RotationBackfill { to_cohort, .. } => self
                .cohort(*to_cohort)
                .is_some_and(|c| c.faction == faction),
            C2Event::RechargedToReserve { .. } => self
                .rotation_policy
                .as_ref()
                .and_then(|p| self.cohort(p.reserve_cohort))
                .is_some_and(|c| c.faction == faction),
            C2Event::TurnWaveTriggered { cohort_filter, .. } => {
                cohort_filter.is_none_or(|id| self.cohort(id).is_some_and(|c| c.faction == faction))
            }
            C2Event::PhaseRegimeChanged { .. } => true,
        }
    }

    fn record_event(&mut self, ev: C2Event) {
        if self.event_log.len() >= MAX_EVENT_LOG {
            let _ = self.event_log.remove(0);
        }
        self.event_log.push(ev);
    }
}
