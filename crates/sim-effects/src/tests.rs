use sim_geo::Geodetic;
use sim_oms::{ElementId, ServiceState, SubsystemState};
use sim_spacetime::SimInstant;

use crate::{
    EffectsEngine, EffectsError, EffectsRng, EngagementRequest, EvidenceTag, GuidanceMode, PkModel,
    PlatformDamageRecord,
};

fn build_target(id: &str) -> Result<PlatformDamageRecord, EffectsError> {
    let mut record = PlatformDamageRecord::new(ElementId(String::from(id)));
    record.add_subsystem(
        ElementId(format!("{id}-radar")),
        SubsystemState::Operate,
        SimInstant::START,
    );
    record.add_service(ElementId(format!("{id}-c2")), SimInstant::START)?;
    Ok(record)
}

fn sample_request(engagement_id: &str, jamming: f64) -> EngagementRequest {
    EngagementRequest {
        engagement_id: String::from(engagement_id),
        shooter_id: ElementId(String::from("blue-1")),
        target_id: ElementId(String::from("red-1")),
        shooter_pos: Geodetic::from_degrees(38.0, -75.0, 8_000.0),
        shooter_vel_ned_mps: [240.0, 0.0, 0.0],
        target_pos: Geodetic::from_degrees(38.15, -75.0, 7_500.0),
        target_vel_ned_mps: [-210.0, 0.0, 0.0],
        munition_speed_mps: 950.0,
        guidance: GuidanceMode::ProportionalNavigation,
        pk_model: PkModel::default(),
        jamming_degradation: jamming,
        at: SimInstant::START,
        branch_id: String::from("branch-0"),
        evidence_tag: EvidenceTag::Predicted,
    }
}

#[test]
fn damage_model_drives_oms_degraded_and_terminal_states() -> Result<(), EffectsError> {
    let mut target = build_target("red-1")?;
    let (sub1, svc1) = target.apply_hit(SimInstant::from_nanos(1_000), 0.45)?;
    assert_eq!(sub1.first().map(|t| t.to), Some(SubsystemState::Degraded));
    assert_eq!(svc1.first().map(|t| t.to), Some(ServiceState::Degraded));
    assert!(!target.is_killed());

    let (sub2, svc2) = target.apply_hit(SimInstant::from_nanos(2_000), 0.50)?;
    assert_eq!(sub2.first().map(|t| t.to), Some(SubsystemState::Shutdown));
    assert_eq!(svc2.first().map(|t| t.to), Some(ServiceState::Inoperable));
    assert!(target.is_killed());
    Ok(())
}

#[test]
fn jamming_reduces_evaluated_pk() {
    let model = PkModel::default();
    let clean = model.evaluate(15_000.0, 400.0, 0.0, GuidanceMode::ProportionalNavigation);
    let jammed = model.evaluate(15_000.0, 400.0, 0.9, GuidanceMode::ProportionalNavigation);
    assert!(jammed < clean);
}

#[test]
fn engagement_snapshot_and_fork_are_bit_identical() -> Result<(), EffectsError> {
    let mut engine = EffectsEngine::new(EffectsRng::from_seed(42, 0, 1));
    engine.register_platform(build_target("red-1")?);
    let snap = engine.snapshot();

    let mut fork_a = EffectsEngine::fork(&snap);
    let mut fork_b = EffectsEngine::fork(&snap);
    let req = sample_request("shot-1", 0.2);
    let bda_a = fork_a.evaluate_engagement(&req)?;
    let bda_b = fork_b.evaluate_engagement(&req)?;
    assert_eq!(bda_a.report_digest, bda_b.report_digest);
    assert_eq!(bda_a.rng_draw, bda_b.rng_draw);
    assert_eq!(bda_a.outcome, bda_b.outcome);
    assert_eq!(fork_a.state_digest(), fork_b.state_digest());
    Ok(())
}

#[test]
fn repeated_engagements_produce_valid_provenance_and_bda_digest() -> Result<(), EffectsError> {
    let mut engine = EffectsEngine::new(EffectsRng::from_seed(7, 1, 9));
    engine.register_platform(build_target("red-1")?);
    let bda = engine.evaluate_engagement(&sample_request("shot-a", 0.0))?;
    assert_eq!(bda.evidence_tag, EvidenceTag::Predicted);
    assert_eq!(bda.provenance.content_hash, bda.report_digest);
    assert!(bda.range_m > 10_000.0);
    assert!(bda.time_to_intercept_s > 0.0);
    Ok(())
}
