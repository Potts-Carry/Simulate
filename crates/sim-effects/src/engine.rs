//! Stateful deterministic engagement effects engine with snapshot/fork support.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sim_oms::{ServiceState, SubsystemState};
use sim_spacetime::{ContentHash, DataProvenance, DomainHasher, TdbEpoch, ValidEpochInterval};

use crate::damage::PlatformDamageRecord;
use crate::kinematics::compute_intercept_kinematics;
use crate::{BdaReport, EffectsError, EffectsRng, EngagementRequest, InterceptOutcome};

/// Serializable exact snapshot of an [`EffectsEngine`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectsSnapshot {
    rng: EffectsRng,
    platforms: BTreeMap<String, PlatformDamageRecord>,
    engagement_count: u64,
    hit_count: u64,
    /// Deterministic SHA-256 content digest captured with this snapshot.
    pub snapshot_digest: ContentHash,
}

/// Deterministic sans-IO engagement evaluator and OMS-backed damage registry.
#[derive(Debug, Clone)]
pub struct EffectsEngine {
    rng: EffectsRng,
    platforms: BTreeMap<String, PlatformDamageRecord>,
    engagement_count: u64,
    hit_count: u64,
}

impl EffectsEngine {
    /// Creates a new engine with a seeded deterministic [`EffectsRng`].
    #[must_use]
    pub fn new(rng: EffectsRng) -> Self {
        Self {
            rng,
            platforms: BTreeMap::new(),
            engagement_count: 0,
            hit_count: 0,
        }
    }

    /// Registers a platform damage record.
    pub fn register_platform(&mut self, record: PlatformDamageRecord) {
        self.platforms.insert(record.platform_id.0.clone(), record);
    }

    /// Looks up a platform damage record by ID.
    #[must_use]
    pub fn platform(&self, platform_id: &str) -> Option<&PlatformDamageRecord> {
        self.platforms.get(platform_id)
    }

    /// Counts `(degraded_subsystems, shutdown_subsystems, degraded_services, inoperable_services)`.
    #[must_use]
    pub fn oms_damage_counts(&self) -> (u64, u64, u64, u64) {
        let mut sub_deg = 0_u64;
        let mut sub_down = 0_u64;
        let mut svc_deg = 0_u64;
        let mut svc_inop = 0_u64;
        for platform in self.platforms.values() {
            for sub in platform.subsystems.values() {
                match sub.machine.state() {
                    SubsystemState::Degraded => sub_deg = sub_deg.wrapping_add(1),
                    SubsystemState::Shutdown => sub_down = sub_down.wrapping_add(1),
                    _ => {}
                }
            }
            for svc in platform.services.values() {
                match svc.machine.state() {
                    ServiceState::Degraded => svc_deg = svc_deg.wrapping_add(1),
                    ServiceState::Inoperable => svc_inop = svc_inop.wrapping_add(1),
                    _ => {}
                }
            }
        }
        (sub_deg, sub_down, svc_deg, svc_inop)
    }

    /// Evaluates one deterministic engagement request, applies OMS damage transitions to the
    /// target platform, and returns a provenance-tagged [`BdaReport`].
    pub fn evaluate_engagement(
        &mut self,
        req: &EngagementRequest,
    ) -> Result<BdaReport, EffectsError> {
        let kin = compute_intercept_kinematics(req)?;
        let pk = req.pk_model.evaluate(
            kin.range_m,
            kin.closing_speed_mps,
            req.jamming_degradation,
            req.guidance,
        );
        let draw = self.rng.next_f64_unit();
        let outcome = classify_outcome(
            draw,
            pk,
            req.pk_model.lethal_radius_m,
            kin.nominal_miss_distance_m,
        );

        let (sub_tx, svc_tx, killed) = {
            let Some(platform) = self.platforms.get_mut(&req.target_id.0) else {
                return Err(EffectsError::UnknownPlatform(req.target_id.0.clone()));
            };
            let (sub_tx, svc_tx) = platform.apply_hit(req.at, outcome.severity())?;
            (sub_tx, svc_tx, platform.is_killed())
        };

        self.engagement_count = self.engagement_count.wrapping_add(1);
        if outcome.is_hit() {
            self.hit_count = self.hit_count.wrapping_add(1);
        }

        let report_digest = digest_bda(req, pk, draw, outcome, killed);
        let epoch = TdbEpoch::J2000;
        let provenance = DataProvenance::new(
            format!("sim-effects/{}", req.branch_id),
            "v1",
            ValidEpochInterval::new(epoch, epoch),
            report_digest,
        );

        Ok(BdaReport {
            report_id: format!("bda-{}-{}", req.engagement_id, self.engagement_count),
            engagement_id: req.engagement_id.clone(),
            shooter_id: req.shooter_id.clone(),
            target_id: req.target_id.clone(),
            at: req.at,
            range_m: kin.range_m,
            time_to_intercept_s: kin.time_to_intercept_s,
            pk_evaluated: pk,
            rng_draw: draw,
            outcome,
            subsystem_transitions: sub_tx,
            service_transitions: svc_tx,
            platform_killed: killed,
            branch_id: req.branch_id.clone(),
            evidence_tag: req.evidence_tag,
            provenance,
            report_digest,
        })
    }

    /// Captures an exact serializable snapshot.
    #[must_use]
    pub fn snapshot(&self) -> EffectsSnapshot {
        EffectsSnapshot {
            rng: self.rng.clone(),
            platforms: self.platforms.clone(),
            engagement_count: self.engagement_count,
            hit_count: self.hit_count,
            snapshot_digest: self.state_digest(),
        }
    }

    /// Restores engine state from a previously captured [`EffectsSnapshot`].
    pub fn restore(&mut self, snapshot: &EffectsSnapshot) {
        self.rng = snapshot.rng.clone();
        self.platforms = snapshot.platforms.clone();
        self.engagement_count = snapshot.engagement_count;
        self.hit_count = snapshot.hit_count;
    }

    /// Creates an independent fork from `snapshot`.
    #[must_use]
    pub fn fork(snapshot: &EffectsSnapshot) -> Self {
        Self {
            rng: snapshot.rng.clone(),
            platforms: snapshot.platforms.clone(),
            engagement_count: snapshot.engagement_count,
            hit_count: snapshot.hit_count,
        }
    }

    /// Computes a deterministic SHA-256 content digest of engine state.
    #[must_use]
    pub fn state_digest(&self) -> ContentHash {
        let mut h = DomainHasher::new(b"sim-effects/engine/v1");
        h.write_u64(self.rng.key().run_seed);
        h.write_u64(self.rng.key().trial_index);
        h.write_u64(self.rng.key().stream_tag);
        h.write_u64(self.rng.draws());
        h.write_u64(self.engagement_count);
        h.write_u64(self.hit_count);
        h.write_u64(self.platforms.len() as u64);
        for (id, p) in &self.platforms {
            h.write_bytes(id.as_bytes());
            for (sid, s) in &p.subsystems {
                h.write_bytes(sid.as_bytes());
                h.write_u64(s.integrity.to_bits());
                h.write_u8(s.machine.state() as u8);
            }
            for (sid, s) in &p.services {
                h.write_bytes(sid.as_bytes());
                h.write_u64(s.integrity.to_bits());
                h.write_u8(s.machine.state() as u8);
            }
        }
        h.finish()
    }
}

fn classify_outcome(
    draw: f64,
    pk: f64,
    lethal_radius_m: f64,
    nominal_miss_m: f64,
) -> InterceptOutcome {
    if draw >= pk {
        let margin = (draw - pk) / (1.0 - pk).max(1.0e-6);
        return InterceptOutcome::Miss {
            miss_distance_m: lethal_radius_m + nominal_miss_m.max(1.0) * (1.0 + margin),
        };
    }
    let hit_ratio = (draw / pk.max(1.0e-6)).clamp(0.0, 1.0);
    if hit_ratio <= 0.35 {
        let severity = (0.85 + 0.15 * (1.0 - hit_ratio / 0.35)).clamp(0.75, 1.0);
        InterceptOutcome::DirectHit {
            miss_distance_m: (hit_ratio * 2.0).max(0.1),
            severity,
        }
    } else {
        let proximity_factor = 1.0 - (hit_ratio - 0.35) / 0.65;
        let severity = (0.35 + 0.35 * proximity_factor).clamp(0.35, 0.70);
        InterceptOutcome::ProximityHit {
            miss_distance_m: (2.0 + (1.0 - proximity_factor) * lethal_radius_m.max(1.0)).max(2.0),
            severity,
        }
    }
}

fn digest_bda(
    req: &EngagementRequest,
    pk: f64,
    draw: f64,
    outcome: InterceptOutcome,
    killed: bool,
) -> ContentHash {
    let mut h = DomainHasher::new(b"sim-effects/bda/v1");
    h.write_bytes(req.engagement_id.as_bytes());
    h.write_bytes(req.shooter_id.0.as_bytes());
    h.write_bytes(req.target_id.0.as_bytes());
    h.write_bytes(req.branch_id.as_bytes());
    h.write_u128(req.at.ticks_u128());
    h.write_u64(pk.to_bits());
    h.write_u64(draw.to_bits());
    h.write_u64(outcome.severity().to_bits());
    h.write_u8(u8::from(killed));
    h.finish()
}
