//! Unit tests for collective C2, `TransferFraction`, `BatteryRotationPolicy`, spatial fields,
//! external actors, honest partial-information fog of war, and JSON wire serialization.

use crate::c2::drills::{
    COHORT_BLUE_FLANK, COHORT_BLUE_MAIN, COHORT_BLUE_RESERVE, COHORT_BLUE_RTB, COHORT_RED_SWARM,
};
use crate::{
    ActorRole, BatteryRotationPolicy, C2Event, CohortConfig, CohortRole, DrillKind, ExternalActor,
    Faction, FactionObservationSnapshot, FlockError, FlockWorld, Perspective, PhaseRegime,
    SpatialField, SpatialFieldKind, SwarmControlCommand, TransferCriteria, TransferFraction,
    TurnWaveImpulse,
};

#[test]
fn transfer_fraction_highest_lowest_lasso_and_edge_cases() {
    let mut world = FlockWorld::from_drill(DrillKind::CounterSwarmDrill, 400, 101).unwrap();
    let initial_main = count_cohort(&world, COHORT_BLUE_MAIN);
    assert!(initial_main > 100);

    // Transfer 35% highest-battery agents from Blue Main -> Blue Flank.
    let events = world
        .apply_command(&SwarmControlCommand::TransferFraction(TransferFraction {
            from_cohort: COHORT_BLUE_MAIN,
            to_cohort: COHORT_BLUE_FLANK,
            fraction: 0.35,
            criteria: TransferCriteria::HighestBattery,
        }))
        .unwrap();
    let expected = ((initial_main as f32) * 0.35).round() as usize;
    assert_eq!(count_cohort(&world, COHORT_BLUE_FLANK), expected);
    assert_eq!(
        count_cohort(&world, COHORT_BLUE_MAIN),
        initial_main - expected
    );
    assert!(matches!(
        events.first(),
        Some(C2Event::TransferExecuted { moved_count, .. }) if *moved_count == expected
    ));

    // Verify Flank mean battery > Main mean battery because we selected HighestBattery.
    let snap = world.observe(Perspective::Blue);
    let main_bat = snap
        .cohorts
        .iter()
        .find(|c| c.cohort_id == COHORT_BLUE_MAIN)
        .unwrap()
        .mean_battery_pct;
    let flank_bat = snap
        .cohorts
        .iter()
        .find(|c| c.cohort_id == COHORT_BLUE_FLANK)
        .unwrap()
        .mean_battery_pct;
    assert!(
        flank_bat > main_bat + 10.0,
        "expected flank ({flank_bat}) > main ({main_bat})"
    );

    // Same-cohort and zero-fraction transfers are safe no-ops.
    let noop = world
        .apply_command(&SwarmControlCommand::TransferFraction(TransferFraction {
            from_cohort: COHORT_BLUE_MAIN,
            to_cohort: COHORT_BLUE_MAIN,
            fraction: 0.5,
            criteria: TransferCriteria::LowestBattery,
        }))
        .unwrap();
    assert!(noop.is_empty());

    // Spatial lasso split moves agents closest to a target center.
    let before_flank = count_cohort(&world, COHORT_BLUE_FLANK);
    let _ = world
        .apply_command(&SwarmControlCommand::TransferFraction(TransferFraction {
            from_cohort: COHORT_BLUE_MAIN,
            to_cohort: COHORT_BLUE_FLANK,
            fraction: 0.25,
            criteria: TransferCriteria::SpatialLasso {
                center: [-18.0, 4.0, 0.0],
                radius_m: 15.0,
            },
        }))
        .unwrap();
    assert!(count_cohort(&world, COHORT_BLUE_FLANK) > before_flank);
}

#[test]
fn battery_rotation_auto_rtb_recharge_and_per_cohort_backfill() {
    let mut world = FlockWorld::from_drill(DrillKind::CounterSwarmDrill, 300, 202).unwrap();

    // Transfer 30% to Flank so both Main and Flank are active cohorts.
    let _ = world
        .apply_command(&SwarmControlCommand::TransferFraction(TransferFraction {
            from_cohort: COHORT_BLUE_MAIN,
            to_cohort: COHORT_BLUE_FLANK,
            fraction: 0.30,
            criteria: TransferCriteria::LowestBattery,
        }))
        .unwrap();

    let start_flank = count_cohort(&world, COHORT_BLUE_FLANK);
    // Run 8 seconds (480 steps at 60 Hz) so low-battery agents drop < 30%, rotate to RTB,
    // Reserve backfills specifically into depleted cohorts, and RTB agents at base recharge.
    for _ in 0..480 {
        world.step(1.0 / 60.0);
    }

    let snap = world.observe(Perspective::Blue);
    let main_tel = snap
        .cohorts
        .iter()
        .find(|c| c.cohort_id == COHORT_BLUE_MAIN)
        .unwrap();
    let flank_tel = snap
        .cohorts
        .iter()
        .find(|c| c.cohort_id == COHORT_BLUE_FLANK)
        .unwrap();
    let total_rtb = main_tel.rotations_rtb + flank_tel.rotations_rtb;
    let total_bf = main_tel.rotations_backfill + flank_tel.rotations_backfill;

    assert!(
        total_rtb > 0,
        "expected automatic low-battery RTB rotations within 8s"
    );
    assert!(
        total_bf > 0,
        "expected automatic Reserve backfill into active cohorts"
    );
    assert!(
        flank_tel.rotations_backfill > 0,
        "expected depleted Flank cohort to receive targeted backfill (start_flank={start_flank}, flank_rtb={}, flank_bf={})",
        flank_tel.rotations_rtb,
        flank_tel.rotations_backfill
    );
    assert!(
        count_cohort(&world, COHORT_BLUE_RTB) > 0 || count_cohort(&world, COHORT_BLUE_RESERVE) > 0
    );
}

#[test]
fn partial_info_hides_enemy_cohorts_fields_and_events() {
    let mut world = FlockWorld::from_drill(DrillKind::CounterSwarmDrill, 240, 303).unwrap();
    let hidden_red_id = 7_u8;
    let _ = world
        .apply_command(&SwarmControlCommand::UpsertCohort(CohortConfig {
            cohort_id: hidden_red_id,
            label: "Red Secret Flanking Force".to_owned(),
            faction: Faction::Red,
            role: CohortRole::Flank,
            goal: [400.0, 10.0, 200.0],
            home_base: [420.0, 10.0, 200.0],
            target_speed_mps: 12.0,
            drain_pct_per_s: 1.0,
            recharge_pct_per_s: 15.0,
            sensor_radius_m: 30.0,
        }))
        .unwrap();
    let _ = world
        .apply_command(&SwarmControlCommand::UpsertField(SpatialField {
            id: 99,
            faction_filter: Some(Faction::Red),
            cohort_filter: None,
            center: [390.0, 10.0, 200.0],
            radius_m: 25.0,
            kind: SpatialFieldKind::Attractor { strength: 12.0 },
        }))
        .unwrap();
    let _ = world
        .apply_command(&SwarmControlCommand::TransferFraction(TransferFraction {
            from_cohort: COHORT_RED_SWARM,
            to_cohort: hidden_red_id,
            fraction: 0.5,
            criteria: TransferCriteria::HighestBattery,
        }))
        .unwrap();

    world.step(1.0 / 60.0);
    let blue_snap = world.observe(Perspective::Blue);
    let truth_snap = world.observe(Perspective::GroundTruth);

    assert!(
        truth_snap
            .cohorts
            .iter()
            .any(|c| c.cohort_id == hidden_red_id)
    );
    assert!(truth_snap.fields.iter().any(|f| f.id == 99));
    assert!(blue_snap.cohorts.iter().all(|c| c.faction == Faction::Blue));
    assert!(blue_snap.fields.iter().all(|f| f.id != 99));
    assert!(blue_snap.recent_events.iter().all(|ev| match ev {
        C2Event::TransferExecuted { from_cohort, .. } => *from_cohort != COHORT_RED_SWARM,
        _ => true,
    }));
    assert!(
        (blue_snap.macro_metrics.bounding_extent_m[0]
            - truth_snap.macro_metrics.bounding_extent_m[0])
            .abs()
            > 1.0
    );
}

#[test]
fn stale_enemy_contact_freezes_position_outside_sensor_range() {
    let mut world = FlockWorld::from_drill(DrillKind::CounterSwarmDrill, 240, 304).unwrap();
    let _ = world
        .apply_command(&SwarmControlCommand::UpsertActor(ExternalActor {
            id: 50,
            callsign: "BLUE-RECON-1".to_owned(),
            faction: Faction::Blue,
            role: ActorRole::Camera,
            pos: [36.0, 6.0, 12.0],
            vel: [0.0, 0.0, 0.0],
            target: Some([36.0, 6.0, 12.0]),
            sensor_radius_m: 35.0,
            influence_radius_m: 1.0,
            influence_strength: 0.0,
            active: true,
        }))
        .unwrap();
    world.step(1.0 / 60.0);
    let fresh = world.observe(Perspective::Blue);
    let red_track = fresh
        .sensed_contacts
        .iter()
        .find(|t| t.faction == Faction::Red && t.staleness_s == 0.0)
        .expect("expected fresh Red contact while recon is overhead");
    let frozen_centroid = red_track.centroid;
    let initial_unc = red_track.uncertainty_radius_m;

    let _ = world
        .apply_command(&SwarmControlCommand::RemoveActor { id: 50 })
        .unwrap();
    for cid in [
        COHORT_BLUE_MAIN,
        COHORT_BLUE_FLANK,
        COHORT_BLUE_RESERVE,
        COHORT_BLUE_RTB,
    ] {
        let mut cfg = world.c2().unwrap().cohort(cid).unwrap().clone();
        cfg.sensor_radius_m = 1.0;
        let _ = world
            .apply_command(&SwarmControlCommand::UpsertCohort(cfg))
            .unwrap();
    }
    for actor_id in [1_u32, 2_u32] {
        let _ = world
            .apply_command(&SwarmControlCommand::RemoveActor { id: actor_id })
            .unwrap();
    }
    for _ in 0..60 {
        world.step(1.0 / 60.0);
    }
    let stale = world.observe(Perspective::Blue);
    let stale_track = stale
        .sensed_contacts
        .iter()
        .find(|t| t.track_id == red_track.track_id)
        .expect("expected stale frozen track to persist briefly");
    assert_eq!(stale_track.centroid, frozen_centroid);
    assert!(stale_track.staleness_s > 0.8);
    assert!(stale_track.uncertainty_radius_m > initial_unc + 1.0);
}

#[test]
fn drill_determinism_and_wire_json_roundtrip() {
    let mut a = FlockWorld::from_drill(DrillKind::CounterSwarmDrill, 300, 777).unwrap();
    let mut b = FlockWorld::from_drill(DrillKind::CounterSwarmDrill, 300, 777).unwrap();

    let cmds = [
        SwarmControlCommand::TransferFraction(TransferFraction {
            from_cohort: COHORT_BLUE_MAIN,
            to_cohort: COHORT_BLUE_FLANK,
            fraction: 0.35,
            criteria: TransferCriteria::HighestBattery,
        }),
        SwarmControlCommand::TriggerTurnWave(TurnWaveImpulse {
            origin: [0.0, 4.0, 0.0],
            radius_m: 32.0,
            torque: [0.0, 14.0, 5.0],
            cohort_filter: Some(COHORT_BLUE_MAIN),
            ttl_s: 1.5,
        }),
        SwarmControlCommand::SetPhaseRegime {
            regime: PhaseRegime::Stream,
        },
        SwarmControlCommand::SetBatteryRotation(BatteryRotationPolicy {
            enabled: true,
            active_cohorts: vec![COHORT_BLUE_MAIN, COHORT_BLUE_FLANK],
            rtb_cohort: COHORT_BLUE_RTB,
            reserve_cohort: COHORT_BLUE_RESERVE,
            low_battery_threshold_pct: 32.0,
            ready_battery_pct: 85.0,
            home_base: [-44.0, -2.0, -22.0],
            base_radius_m: 16.0,
            auto_backfill: true,
        }),
    ];

    for cmd in &cmds {
        let json = serde_json::to_string(cmd).unwrap();
        let decoded: SwarmControlCommand = serde_json::from_str(&json).unwrap();
        assert_eq!(&decoded, cmd);
        let _ = a.apply_command(cmd).unwrap();
        let _ = b.apply_command(&decoded).unwrap();
    }
    for _ in 0..30 {
        a.step(1.0 / 60.0);
        b.step(1.0 / 60.0);
    }
    assert_eq!(a.buffers().state_hash_u64(), b.buffers().state_hash_u64());

    let snap_a = a.observe(Perspective::Blue);
    let snap_json = serde_json::to_string(&snap_a).unwrap();
    assert!(snap_json.contains("\"perspective\":\"blue\""));
    let snap_roundtrip: FactionObservationSnapshot = serde_json::from_str(&snap_json).unwrap();
    assert_eq!(snap_roundtrip, snap_a);
}

fn count_cohort(world: &FlockWorld, cohort_id: u8) -> usize {
    world
        .buffers()
        .cohort_id
        .iter()
        .filter(|&&c| c == cohort_id)
        .count()
}

fn drill(count: usize) -> FlockWorld {
    FlockWorld::from_drill(DrillKind::CounterSwarmDrill, count, 7).unwrap()
}

#[test]
fn oversized_flocks_are_refused_before_anything_is_allocated() {
    let mut world = drill(200);
    let before = world.buffers().state_hash_u64();
    let refused = world.apply_command(&SwarmControlCommand::LoadDrill {
        drill: "counter_swarm_drill".to_owned(),
        agent_count: usize::MAX,
        seed: 1,
    });
    assert_eq!(
        refused,
        Err(FlockError::TooManyAgents {
            requested: usize::MAX
        })
    );
    assert_eq!(world.buffers().state_hash_u64(), before);
}

#[test]
fn commands_naming_unknown_cohorts_or_bad_numbers_change_nothing() {
    let mut world = drill(200);
    let before = world.buffers().cohort_id.clone();
    let transfer = |to_cohort, fraction| {
        SwarmControlCommand::TransferFraction(TransferFraction {
            from_cohort: 0,
            to_cohort,
            fraction,
            criteria: TransferCriteria::HighestBattery,
        })
    };
    assert_eq!(
        world.apply_command(&transfer(200, 0.5)),
        Err(FlockError::UnknownCohort(200))
    );
    assert_eq!(
        world.apply_command(&transfer(1, f32::NAN)),
        Err(FlockError::NotFinite("fraction"))
    );
    assert_eq!(
        world.apply_command(&SwarmControlCommand::RequestKeyClip {
            clip_id: "clip".to_owned(),
            duration_s: 5,
        }),
        Err(FlockError::NeedsRenderer)
    );
    assert_eq!(world.buffers().cohort_id, before);
}

#[test]
fn spatial_fields_stop_at_the_limit_but_known_ones_still_update() {
    let mut world = drill(100);
    let field = |id| {
        SwarmControlCommand::UpsertField(SpatialField {
            id,
            faction_filter: None,
            cohort_filter: None,
            center: [0.0; 3],
            radius_m: 5.0,
            kind: SpatialFieldKind::Attractor { strength: 1.0 },
        })
    };
    let refused = (5_000..5_100).find(|&id| world.apply_command(&field(id)).is_err());
    let first_refused = refused.unwrap();
    assert!(world.apply_command(&field(first_refused - 1)).is_ok());
    assert_eq!(world.c2().unwrap().fields().len(), 64);
}

#[test]
fn manual_rotation_reports_its_backfill_when_the_event_log_is_full() {
    let mut world = drill(1_000);
    let wave = SwarmControlCommand::TriggerTurnWave(TurnWaveImpulse {
        origin: [0.0; 3],
        radius_m: 5.0,
        torque: [0.0; 3],
        cohort_filter: None,
        ttl_s: 0.01,
    });
    for _ in 0..80 {
        world.apply_command(&wave).unwrap();
        world.step(1.0 / 60.0);
    }
    let policy = world.c2().unwrap().rotation_policy().unwrap().clone();
    let events = world
        .apply_command(&SwarmControlCommand::TriggerManualRotation {
            from_cohort: policy.active_cohorts[0],
            fraction: 0.1,
        })
        .unwrap();
    assert!(
        events
            .iter()
            .any(|ev| matches!(ev, C2Event::RotationBackfill { .. })),
        "{events:?}"
    );
}

#[test]
fn a_turn_wave_aimed_at_one_cohort_is_not_reported_to_the_enemy() {
    let mut world = drill(200);
    let blue = world
        .c2()
        .unwrap()
        .cohorts()
        .iter()
        .find(|c| c.faction == Faction::Blue)
        .unwrap()
        .cohort_id;
    world
        .apply_command(&SwarmControlCommand::TriggerTurnWave(TurnWaveImpulse {
            origin: [1.0, 2.0, 3.0],
            radius_m: 5.0,
            torque: [0.0, 1.0, 0.0],
            cohort_filter: Some(blue),
            ttl_s: 1.0,
        }))
        .unwrap();
    let sees = |p| {
        world
            .observe(p)
            .recent_events
            .iter()
            .any(|ev| matches!(ev, C2Event::TurnWaveTriggered { .. }))
    };
    assert!(sees(Perspective::Blue));
    assert!(!sees(Perspective::Red));
}

#[test]
fn torus_regime_makes_birds_mill() {
    let milling = |regime| {
        let mut world = FlockWorld::from_drill(DrillKind::MurmurationFilming, 600, 3).unwrap();
        world
            .apply_command(&SwarmControlCommand::SetPhaseRegime { regime })
            .unwrap();
        let mut sum = 0.0;
        for step in 0..900 {
            world.step(1.0 / 60.0);
            if step >= 600 {
                sum += world.compute_metrics().milling_rotation / 300.0;
            }
        }
        sum
    };
    let (torus, stream) = (milling(PhaseRegime::Torus), milling(PhaseRegime::Stream));
    assert!(torus > stream + 0.15, "torus {torus:.2} stream {stream:.2}");
}

#[test]
fn own_spacing_is_measured_for_each_side() {
    let world = drill(400);
    for perspective in [Perspective::Blue, Perspective::Red] {
        let spacing = world
            .observe(perspective)
            .macro_metrics
            .mean_nearest_neighbor_m;
        assert!(
            spacing > 0.05 && spacing < 50.0,
            "{perspective:?} {spacing}"
        );
    }
}
