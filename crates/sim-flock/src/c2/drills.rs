//! Deterministic scenario builders for flagship swarm C2 drills (`CounterSwarmDrill`
//! and `MurmurationFilming`).

use glam::Vec3;
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};

use crate::c2::engine::C2Engine;
use crate::c2::types::{
    ActorRole, BatteryRotationPolicy, CohortConfig, CohortRole, DrillKind, ExternalActor, Faction,
    SpatialField, SpatialFieldKind,
};
use crate::preset::{FlockParams, FlockPreset, PredatorMode};
use crate::soa::AgentBuffers;

/// Cohort ID for Blue Main effort in [`DrillKind::CounterSwarmDrill`].
pub const COHORT_BLUE_MAIN: u8 = 0;
/// Cohort ID for Blue Flank split lobe in [`DrillKind::CounterSwarmDrill`].
pub const COHORT_BLUE_FLANK: u8 = 1;
/// Cohort ID for Blue Reserve orbiting Home Base.
pub const COHORT_BLUE_RESERVE: u8 = 2;
/// Cohort ID for Blue RTB low-battery agents returning to recharge.
pub const COHORT_BLUE_RTB: u8 = 3;
/// Cohort ID for opposing Red Swarm collective.
pub const COHORT_RED_SWARM: u8 = 4;

/// Builds tuned `(FlockPreset, FlockParams, C2Engine)` and initializes `buffers` for `drill`.
pub fn build_drill(
    drill: DrillKind,
    buffers: &mut AgentBuffers,
    seed: u64,
) -> (FlockPreset, FlockParams, C2Engine) {
    match drill {
        DrillKind::CounterSwarmDrill => build_counter_swarm_drill(buffers, seed),
        DrillKind::MurmurationFilming => build_murmuration_filming_drill(buffers, seed),
    }
}

fn build_counter_swarm_drill(
    buffers: &mut AgentBuffers,
    seed: u64,
) -> (FlockPreset, FlockParams, C2Engine) {
    let mut params = FlockPreset::StarlingMurmurationRibbon.default_params();
    params.boundary_half_extents = Vec3::new(92.0, 34.0, 72.0);
    params.boundary_weight = 1.6;
    params.predator_mode = PredatorMode::None;
    params.warmup_steps = 0;

    let home_base = [-44.0, -2.0, -22.0];
    let mut c2 = C2Engine::new();
    configure_counter_swarm_cohorts(&mut c2, home_base);
    configure_counter_swarm_fields_and_actors(&mut c2, home_base);
    populate_counter_swarm_buffers(buffers, home_base, seed);
    (FlockPreset::StarlingMurmurationRibbon, params, c2)
}

fn configure_counter_swarm_cohorts(c2: &mut C2Engine, home_base: [f32; 3]) {
    let cohorts = [
        CohortConfig {
            cohort_id: COHORT_BLUE_MAIN,
            label: "Blue Main".to_owned(),
            faction: Faction::Blue,
            role: CohortRole::Main,
            goal: [14.0, 4.0, 2.0],
            home_base,
            target_speed_mps: 12.5,
            drain_pct_per_s: 2.8,
            recharge_pct_per_s: 22.0,
            sensor_radius_m: 44.0,
        },
        CohortConfig {
            cohort_id: COHORT_BLUE_FLANK,
            label: "Blue Flank".to_owned(),
            faction: Faction::Blue,
            role: CohortRole::Flank,
            goal: [24.0, 12.0, -26.0],
            home_base,
            target_speed_mps: 13.5,
            drain_pct_per_s: 3.0,
            recharge_pct_per_s: 22.0,
            sensor_radius_m: 46.0,
        },
        CohortConfig {
            cohort_id: COHORT_BLUE_RESERVE,
            label: "Blue Reserve".to_owned(),
            faction: Faction::Blue,
            role: CohortRole::Reserve,
            goal: home_base,
            home_base,
            target_speed_mps: 11.5,
            drain_pct_per_s: 0.4,
            recharge_pct_per_s: 24.0,
            sensor_radius_m: 28.0,
        },
        CohortConfig {
            cohort_id: COHORT_BLUE_RTB,
            label: "Blue RTB".to_owned(),
            faction: Faction::Blue,
            role: CohortRole::Rtb,
            goal: home_base,
            home_base,
            target_speed_mps: 13.0,
            drain_pct_per_s: 1.0,
            recharge_pct_per_s: 28.0,
            sensor_radius_m: 22.0,
        },
        CohortConfig {
            cohort_id: COHORT_RED_SWARM,
            label: "Red Swarm".to_owned(),
            faction: Faction::Red,
            role: CohortRole::Main,
            goal: [-8.0, 5.0, 12.0],
            home_base: [52.0, 4.0, 24.0],
            target_speed_mps: 12.5,
            drain_pct_per_s: 1.5,
            recharge_pct_per_s: 18.0,
            sensor_radius_m: 42.0,
        },
    ];
    for cfg in cohorts {
        c2.upsert_cohort(cfg);
    }
}

fn configure_counter_swarm_fields_and_actors(c2: &mut C2Engine, home_base: [f32; 3]) {
    c2.set_rotation_policy(BatteryRotationPolicy {
        enabled: true,
        active_cohorts: vec![COHORT_BLUE_MAIN, COHORT_BLUE_FLANK],
        rtb_cohort: COHORT_BLUE_RTB,
        reserve_cohort: COHORT_BLUE_RESERVE,
        low_battery_threshold_pct: 30.0,
        ready_battery_pct: 85.0,
        home_base,
        base_radius_m: 16.0,
        auto_backfill: true,
    });
    c2.upsert_field(SpatialField {
        id: 1,
        faction_filter: Some(Faction::Blue),
        cohort_filter: Some(COHORT_BLUE_MAIN),
        center: [-4.0, 4.0, 0.0],
        radius_m: 38.0,
        kind: SpatialFieldKind::FlowCorridor {
            direction: [1.0, 0.08, 0.06],
            strength: 8.5,
        },
    });
    c2.upsert_field(SpatialField {
        id: 2,
        faction_filter: None,
        cohort_filter: None,
        center: [2.0, -4.0, 28.0],
        radius_m: 16.0,
        kind: SpatialFieldKind::Repulsor { strength: 16.0 },
    });
    for actor in [
        ExternalActor {
            id: 1,
            callsign: "SHEPHERD-1".to_owned(),
            faction: Faction::Blue,
            role: ActorRole::Shepherd,
            pos: [-22.0, 8.0, -8.0],
            vel: [10.0, 0.0, 2.0],
            target: None,
            sensor_radius_m: 48.0,
            influence_radius_m: 16.0,
            influence_strength: 6.5,
            active: true,
        },
        ExternalActor {
            id: 2,
            callsign: "CAM-1".to_owned(),
            faction: Faction::Blue,
            role: ActorRole::Camera,
            pos: [-12.0, 14.0, 26.0],
            vel: [4.0, 0.0, -2.0],
            target: None,
            sensor_radius_m: 54.0,
            influence_radius_m: 5.0,
            influence_strength: 4.0,
            active: true,
        },
        ExternalActor {
            id: 3,
            callsign: "RED-FALCON-1".to_owned(),
            faction: Faction::Red,
            role: ActorRole::Predator,
            pos: [26.0, 18.0, 10.0],
            vel: [-20.0, -5.0, -4.0],
            target: None,
            sensor_radius_m: 52.0,
            influence_radius_m: 20.0,
            influence_strength: 24.0,
            active: true,
        },
    ] {
        c2.upsert_actor(actor);
    }
}

fn populate_counter_swarm_buffers(buffers: &mut AgentBuffers, home_base: [f32; 3], seed: u64) {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let n = buffers.len();
    let base = Vec3::from_array(home_base);
    let blue_main_end = (n * 48) / 100;
    let blue_res_end = (n * 68) / 100;
    let blue_rtb_end = (n * 73) / 100;

    for i in 0..n {
        let (cid, pos, vel, bat) = if i < blue_main_end {
            let p = Vec3::new(
                -18.0 + rand_signed(&mut rng) * 14.0,
                4.0 + rand_signed(&mut rng) * 6.5,
                rand_signed(&mut rng) * 11.0,
            );
            let v = Vec3::new(
                11.5,
                rand_signed(&mut rng) * 1.2,
                rand_signed(&mut rng) * 1.6,
            );
            (COHORT_BLUE_MAIN, p, v, 31.0 + rand01(&mut rng) * 65.0)
        } else if i < blue_res_end {
            let ang = rand01(&mut rng) * std::f32::consts::TAU;
            let rad = 6.0 + rand01(&mut rng) * 6.0;
            let p = base
                + Vec3::new(
                    rad * ang.cos(),
                    rand_signed(&mut rng) * 3.0,
                    rad * ang.sin(),
                );
            let v = Vec3::new(-ang.sin(), 0.0, ang.cos()) * 10.5;
            (COHORT_BLUE_RESERVE, p, v, 88.0 + rand01(&mut rng) * 12.0)
        } else if i < blue_rtb_end {
            let p = Vec3::new(
                -30.0 + rand_signed(&mut rng) * 6.0,
                1.0 + rand_signed(&mut rng) * 3.0,
                -12.0 + rand_signed(&mut rng) * 6.0,
            );
            let v = (base - p).normalize_or(-Vec3::X) * 12.0;
            (COHORT_BLUE_RTB, p, v, 22.0 + rand01(&mut rng) * 7.0)
        } else {
            let p = Vec3::new(
                36.0 + rand_signed(&mut rng) * 12.0,
                6.0 + rand_signed(&mut rng) * 6.0,
                12.0 + rand_signed(&mut rng) * 10.0,
            );
            let v = Vec3::new(
                -11.0,
                rand_signed(&mut rng) * 1.2,
                -1.8 + rand_signed(&mut rng),
            );
            (COHORT_RED_SWARM, p, v, 60.0 + rand01(&mut rng) * 35.0)
        };
        write_agent_init(buffers, i, cid, pos, vel, bat, &mut rng);
    }
}

fn build_murmuration_filming_drill(
    buffers: &mut AgentBuffers,
    seed: u64,
) -> (FlockPreset, FlockParams, C2Engine) {
    let mut params = FlockPreset::StarlingTurnWaveIsm.default_params();
    params.boundary_half_extents = Vec3::new(68.0, 26.0, 52.0);
    params.wave_pulse_enabled = false;
    params.warmup_steps = 0;

    let mut c2 = C2Engine::new();
    configure_filming_c2(&mut c2);
    populate_filming_buffers(buffers, seed);
    (FlockPreset::StarlingTurnWaveIsm, params, c2)
}

fn configure_filming_c2(c2: &mut C2Engine) {
    let roost = [-30.0, -4.0, -18.0];
    c2.upsert_cohort(CohortConfig {
        cohort_id: 0,
        label: "Murmuration Ribbon A".to_owned(),
        faction: Faction::Blue,
        role: CohortRole::FilmingTarget,
        goal: [6.0, 6.0, 0.0],
        home_base: roost,
        target_speed_mps: 12.5,
        drain_pct_per_s: 0.4,
        recharge_pct_per_s: 16.0,
        sensor_radius_m: 60.0,
    });
    c2.upsert_cohort(CohortConfig {
        cohort_id: 1,
        label: "Murmuration Split B".to_owned(),
        faction: Faction::Blue,
        role: CohortRole::Flank,
        goal: [-14.0, 10.0, -18.0],
        home_base: roost,
        target_speed_mps: 13.0,
        drain_pct_per_s: 0.4,
        recharge_pct_per_s: 16.0,
        sensor_radius_m: 60.0,
    });
    c2.upsert_field(SpatialField {
        id: 10,
        faction_filter: Some(Faction::Blue),
        cohort_filter: None,
        center: [0.0, 5.0, 0.0],
        radius_m: 44.0,
        kind: SpatialFieldKind::Vortex {
            axis: [0.0, 1.0, 0.15],
            swirl: 6.5,
        },
    });
    c2.upsert_actor(ExternalActor {
        id: 10,
        callsign: "SHEPHERD-1".to_owned(),
        faction: Faction::Blue,
        role: ActorRole::Shepherd,
        pos: [-16.0, 7.0, 12.0],
        vel: [12.0, 1.0, -4.0],
        target: None,
        sensor_radius_m: 55.0,
        influence_radius_m: 18.0,
        influence_strength: 9.0,
        active: true,
    });
    c2.upsert_actor(ExternalActor {
        id: 11,
        callsign: "CAM-1".to_owned(),
        faction: Faction::Blue,
        role: ActorRole::Camera,
        pos: [0.0, 11.0, 32.0],
        vel: [4.0, 0.0, 0.0],
        target: None,
        sensor_radius_m: 70.0,
        influence_radius_m: 4.5,
        influence_strength: 3.5,
        active: true,
    });
}

fn populate_filming_buffers(buffers: &mut AgentBuffers, seed: u64) {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    for i in 0..buffers.len() {
        let u = rand_signed(&mut rng);
        let p = Vec3::new(
            u * 28.0,
            4.0 + (u * 2.8).sin() * 5.0 + rand_signed(&mut rng) * 3.8,
            (u * 2.2).cos() * 9.0 + rand_signed(&mut rng) * 5.5,
        );
        let v = Vec3::new(
            10.5,
            rand_signed(&mut rng) * 1.5,
            -5.5 + rand_signed(&mut rng),
        );
        write_agent_init(
            buffers,
            i,
            0,
            p,
            v,
            72.0 + rand01(&mut rng) * 26.0,
            &mut rng,
        );
    }
}

fn write_agent_init(
    buffers: &mut AgentBuffers,
    i: usize,
    cid: u8,
    pos: Vec3,
    vel: Vec3,
    bat: f32,
    rng: &mut ChaCha8Rng,
) {
    if let Some(x) = buffers.pos_x.get_mut(i) {
        *x = pos.x;
    }
    if let Some(y) = buffers.pos_y.get_mut(i) {
        *y = pos.y;
    }
    if let Some(z) = buffers.pos_z.get_mut(i) {
        *z = pos.z;
    }
    if let Some(vx) = buffers.vel_x.get_mut(i) {
        *vx = vel.x;
    }
    if let Some(vy) = buffers.vel_y.get_mut(i) {
        *vy = vel.y;
    }
    if let Some(vz) = buffers.vel_z.get_mut(i) {
        *vz = vel.z;
    }
    if let Some(ph) = buffers.phase.get_mut(i) {
        *ph = rand01(rng) * std::f32::consts::TAU;
    }
    if let Some(bt) = buffers.burst_timer.get_mut(i) {
        *bt = rand01(rng);
    }
    if let Some(c) = buffers.cohort_id.get_mut(i) {
        *c = cid;
    }
    if let Some(b) = buffers.battery_pct.get_mut(i) {
        *b = bat;
    }
}

fn rand01(rng: &mut ChaCha8Rng) -> f32 {
    let v = rng.next_u32() >> 8;
    (v as f32) / ((1_u32 << 24) as f32)
}

fn rand_signed(rng: &mut ChaCha8Rng) -> f32 {
    rand01(rng) * 2.0 - 1.0
}
