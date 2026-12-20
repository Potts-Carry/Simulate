use std::collections::BTreeMap;

use sim_airspace::{AirspaceEnv, Scenario};
use sim_effects::{
    EffectsEngine, EffectsRng, EngagementRequest, EvidenceTag, GuidanceMode, PkModel,
    PlatformDamageRecord,
};
use sim_emso::{EmitterKind, EmitterSpec, EmsoFaction, EmsoWorld, ReceiverSpec};
use sim_geo::Geodetic;
use sim_logistics::{ConsumptionProfile, LogisticsState, ResourceLedger, ThermalBudget};
use sim_oms::{
    ApertureAllocationRequest, ApertureCapability, CalEnvelope, CalQos, CalTopic, CalTransport,
    DeterministicCalBus, ElementId, OmsMessage, RfBandHz, SubsystemState, SubsystemStatus,
};
use sim_spacetime::SimInstant;

use crate::HarnessError;

pub const TURN_DT_S: f64 = 15.0;
pub const ORDNANCE_AAM: &str = "AAM";

pub struct CampaignSnapshots {
    pub air: sim_airspace::Snapshot,
    pub cal: sim_oms::CalBusSnapshot,
    pub emso: sim_emso::EmsoWorldSnapshot,
    pub logistics: sim_logistics::LogisticsStateSnapshot,
}

pub fn x_band() -> RfBandHz {
    RfBandHz {
        min_hz: 9_000_000_000,
        max_hz: 10_000_000_000,
    }
}

pub fn build_baseline_snapshots(seed: u64) -> Result<CampaignSnapshots, HarnessError> {
    let mut air = AirspaceEnv::new(Scenario::two_flights()?)?;
    let _obs = air.reset(seed)?;
    let emso = build_baseline_emso()?;
    let mut logistics = LogisticsState::new();
    logistics.register_entity(make_ledger("blue-1", 2_400.0, 4))?;
    logistics.register_entity(make_ledger("red-1", 2_200.0, 4))?;
    Ok(CampaignSnapshots {
        air: air.snapshot()?,
        cal: DeterministicCalBus::new().snapshot(),
        emso: emso.snapshot(),
        logistics: logistics.snapshot(),
    })
}

fn build_baseline_emso() -> Result<EmsoWorld, HarnessError> {
    let mut emso = EmsoWorld::new();
    for (id, max_tx, nf) in [("BLUE_AESA", 68.0, 3.0), ("RED_AESA", 70.0, 3.5)] {
        emso.register_aperture(ApertureCapability {
            aperture_id: String::from(id),
            band: x_band(),
            max_tx_power_dbm: max_tx,
            rx_noise_figure_db: nf,
            supports_jam_look_thru: true,
        });
    }
    register_emso_emitters(&mut emso)?;
    register_emso_receivers(&mut emso)?;
    Ok(emso)
}

fn register_emso_emitters(emso: &mut EmsoWorld) -> Result<(), HarnessError> {
    let l1_band = RfBandHz {
        min_hz: 1_565_000_000,
        max_hz: 1_585_000_000,
    };
    emso.register_emitter(EmitterSpec {
        id: ElementId(String::from("blue-radar")),
        aperture_id: String::from("BLUE_AESA"),
        faction: EmsoFaction::Blue,
        kind: EmitterKind::Radar,
        position: Geodetic::from_degrees(38.00, -75.00, 8_000.0),
        band: x_band(),
        center_freq_hz: 9_500_000_000.0,
        bandwidth_hz: 10_000_000.0,
        tx_power_dbm: 68.0,
        tx_gain_dbi: 31.0,
        priority: 10,
        active: true,
        spoof_drag_mps: None,
        spoof_bearing_deg: None,
    })?;
    emso.register_emitter(EmitterSpec {
        id: ElementId(String::from("red-radar")),
        aperture_id: String::from("RED_AESA"),
        faction: EmsoFaction::Red,
        kind: EmitterKind::Radar,
        position: Geodetic::from_degrees(38.40, -75.00, 7_500.0),
        band: x_band(),
        center_freq_hz: 9_600_000_000.0,
        bandwidth_hz: 12_000_000.0,
        tx_power_dbm: 70.0,
        tx_gain_dbi: 30.0,
        priority: 9,
        active: true,
        spoof_drag_mps: None,
        spoof_bearing_deg: None,
    })?;
    emso.register_emitter(EmitterSpec {
        id: ElementId(String::from("red-gnss-jam")),
        aperture_id: String::from("RED_GNSS"),
        faction: EmsoFaction::Red,
        kind: EmitterKind::GnssJammer,
        position: Geodetic::from_degrees(38.28, -75.00, 150.0),
        band: l1_band,
        center_freq_hz: 1_575_420_000.0,
        bandwidth_hz: 4_000_000.0,
        tx_power_dbm: 44.0,
        tx_gain_dbi: 6.0,
        priority: 6,
        active: true,
        spoof_drag_mps: None,
        spoof_bearing_deg: None,
    })?;
    emso.register_emitter(EmitterSpec {
        id: ElementId(String::from("blue-jammer")),
        aperture_id: String::from("BLUE_EW"),
        faction: EmsoFaction::Blue,
        kind: EmitterKind::Jammer,
        position: Geodetic::from_degrees(38.00, -75.00, 8_000.0),
        band: x_band(),
        center_freq_hz: 9_600_000_000.0,
        bandwidth_hz: 20_000_000.0,
        tx_power_dbm: 54.0,
        tx_gain_dbi: 14.0,
        priority: 7,
        active: true,
        spoof_drag_mps: None,
        spoof_bearing_deg: None,
    })?;
    Ok(())
}

fn register_emso_receivers(emso: &mut EmsoWorld) -> Result<(), HarnessError> {
    emso.register_receiver(ReceiverSpec {
        id: ElementId(String::from("blue-1")),
        aperture_id: String::from("BLUE_AESA"),
        faction: EmsoFaction::Blue,
        position: Geodetic::from_degrees(38.00, -75.00, 8_000.0),
        band: x_band(),
        rx_gain_dbi: 9.0,
        noise_figure_db: 3.5,
        bandwidth_hz: 40_000_000.0,
        min_snr_db: 7.0,
        rcs_m2: 2.5,
        supports_jam_look_thru: true,
    })?;
    emso.register_receiver(ReceiverSpec {
        id: ElementId(String::from("red-1")),
        aperture_id: String::from("RED_AESA"),
        faction: EmsoFaction::Red,
        position: Geodetic::from_degrees(38.40, -75.00, 7_500.0),
        band: x_band(),
        rx_gain_dbi: 8.0,
        noise_figure_db: 4.0,
        bandwidth_hz: 40_000_000.0,
        min_snr_db: 7.5,
        rcs_m2: 5.0,
        supports_jam_look_thru: true,
    })?;
    Ok(())
}

fn make_ledger(id: &str, fuel_kg: f64, missiles: u32) -> ResourceLedger {
    let mut ordnance = BTreeMap::new();
    ordnance.insert(String::from(ORDNANCE_AAM), missiles);
    ResourceLedger {
        entity_id: ElementId(String::from(id)),
        fuel_kg,
        fuel_capacity_kg: fuel_kg,
        fuel_bingo_kg: fuel_kg * 0.25,
        battery_wh: 800.0,
        battery_capacity_wh: 800.0,
        battery_bingo_wh: 160.0,
        ordnance,
        peak_power_draw_w: 0.0,
        thermal: ThermalBudget {
            ambient_c: 15.0,
            temperature_c: 20.0,
            derate_threshold_c: 75.0,
            max_operating_c: 95.0,
            thermal_capacity_j_per_c: 1_800.0,
            dissipation_w_per_c: 10.0,
        },
        consumption: ConsumptionProfile {
            fuel_kg_per_s: 1.8,
            battery_wh_per_s: 0.25,
            base_power_w: 320.0,
            max_power_w: 2_000.0,
            thermal_load_fraction: 0.35,
        },
        violations: Vec::new(),
    }
}

pub fn build_effects(seed: u64, branch_id: u64) -> Result<EffectsEngine, HarnessError> {
    let mut effects = EffectsEngine::new(EffectsRng::from_seed(seed, branch_id, 1));
    let mut blue = PlatformDamageRecord::new(ElementId(String::from("blue-1")));
    blue.add_subsystem(
        ElementId(String::from("blue-1-radar")),
        SubsystemState::Operate,
        SimInstant::START,
    );
    blue.add_service(ElementId(String::from("blue-1-c2")), SimInstant::START)?;
    let mut red = PlatformDamageRecord::new(ElementId(String::from("red-1")));
    red.add_subsystem(
        ElementId(String::from("red-1-radar")),
        SubsystemState::Operate,
        SimInstant::START,
    );
    red.add_service(ElementId(String::from("red-1-c2")), SimInstant::START)?;
    effects.register_platform(blue);
    effects.register_platform(red);
    Ok(effects)
}

pub fn look_thru_requests(at: SimInstant) -> Vec<ApertureAllocationRequest> {
    vec![
        ApertureAllocationRequest {
            requester: ElementId(String::from("blue-radar")),
            aperture_id: String::from("BLUE_AESA"),
            band: x_band(),
            is_transmit: true,
            priority: 10,
            start_at: at,
            duration_us: 1_500,
        },
        ApertureAllocationRequest {
            requester: ElementId(String::from("blue-esm")),
            aperture_id: String::from("BLUE_AESA"),
            band: x_band(),
            is_transmit: false,
            priority: 6,
            start_at: at,
            duration_us: 1_500,
        },
    ]
}

pub fn publish_status_heartbeat(cal: &mut DeterministicCalBus, at: SimInstant) {
    cal.publish(CalEnvelope {
        seq: 0,
        epoch: 0,
        topic: CalTopic(String::from("uci.SubsystemStatus")),
        source: ElementId(String::from("blue-1")),
        sent_at: at,
        deliver_at: at,
        qos: CalQos::BestEffortLatest { depth: 1 },
        payload: OmsMessage::SubsystemStatus(SubsystemStatus {
            subsystem_id: ElementId(String::from("blue-1-radar")),
            state: SubsystemState::Operate,
            status_period_sec: 5,
            timestamp: at,
        }),
    });
    let _drained = cal.drain_due(at);
}

#[allow(clippy::too_many_arguments)]
pub fn make_shot(
    branch_id: usize,
    turn: u32,
    shooter: &str,
    target: &str,
    shooter_pos: Geodetic,
    target_pos: Geodetic,
    at: SimInstant,
    jam_deg: f64,
) -> EngagementRequest {
    EngagementRequest {
        engagement_id: format!("b{branch_id}-t{turn}-{shooter}"),
        shooter_id: ElementId(String::from(shooter)),
        target_id: ElementId(String::from(target)),
        shooter_pos,
        shooter_vel_ned_mps: [240.0, 0.0, 0.0],
        target_pos,
        target_vel_ned_mps: [-220.0, 0.0, 0.0],
        munition_speed_mps: 1_050.0,
        guidance: GuidanceMode::ProportionalNavigation,
        pk_model: PkModel::default(),
        jamming_degradation: jam_deg,
        at,
        branch_id: format!("mc-branch-{branch_id}"),
        evidence_tag: EvidenceTag::Predicted,
    }
}
