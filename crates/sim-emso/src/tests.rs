use sim_geo::Geodetic;
use sim_oms::{
    ApertureAllocationRequest, ApertureCapability, DeterministicCalBus, ElementId, RfBandHz,
};
use sim_spacetime::SimInstant;

use crate::{
    EmitterKind, EmitterSpec, EmsoError, EmsoFaction, EmsoWorld, ReceiverSpec, bearing_deg_true,
    path_loss_db,
};

fn x_band() -> RfBandHz {
    RfBandHz {
        min_hz: 9_000_000_000,
        max_hz: 10_000_000_000,
    }
}

fn l1_band() -> RfBandHz {
    RfBandHz {
        min_hz: 1_565_000_000,
        max_hz: 1_585_000_000,
    }
}

fn build_fixture(supports_look_thru: bool) -> Result<EmsoWorld, EmsoError> {
    let mut world = EmsoWorld::new();
    world.register_aperture(ApertureCapability {
        aperture_id: String::from("RED_AESA"),
        band: RfBandHz {
            min_hz: 8_000_000_000,
            max_hz: 12_000_000_000,
        },
        max_tx_power_dbm: 72.0,
        rx_noise_figure_db: 3.0,
        supports_jam_look_thru: supports_look_thru,
    });
    world.register_emitter(EmitterSpec {
        id: ElementId(String::from("red-radar")),
        aperture_id: String::from("RED_AESA"),
        faction: EmsoFaction::Red,
        kind: EmitterKind::Radar,
        position: Geodetic::from_degrees(38.0, -75.0, 120.0),
        band: x_band(),
        center_freq_hz: 9_500_000_000.0,
        bandwidth_hz: 10_000_000.0,
        tx_power_dbm: 72.0,
        tx_gain_dbi: 32.0,
        priority: 10,
        active: true,
        spoof_drag_mps: None,
        spoof_bearing_deg: None,
    })?;
    world.register_receiver(ReceiverSpec {
        id: ElementId(String::from("blue-lead")),
        aperture_id: String::from("BLUE_ESM"),
        faction: EmsoFaction::Blue,
        position: Geodetic::from_degrees(38.25, -75.0, 6_000.0),
        band: x_band(),
        rx_gain_dbi: 8.0,
        noise_figure_db: 4.0,
        bandwidth_hz: 50_000_000.0,
        min_snr_db: 8.0,
        rcs_m2: 5.0,
        supports_jam_look_thru: true,
    })?;
    Ok(world)
}

#[test]
fn jamming_increases_js_and_reduces_detection_probability() -> Result<(), EmsoError> {
    let mut unjammed = build_fixture(true)?;
    let mut cal = DeterministicCalBus::new();
    let clean = unjammed.step(SimInstant::START, &[], Some(&mut cal))?;
    let obs_clean = clean
        .radar_observations
        .first()
        .ok_or_else(|| EmsoError::EmitterNotFound(String::from("missing clean obs")))?;
    assert!(obs_clean.js_ratio_db.is_none());
    assert!(!clean.esm_intercepts.is_empty());
    assert_eq!(cal.pending_len(), 1);

    let mut jammed = build_fixture(true)?;
    jammed.register_emitter(EmitterSpec {
        id: ElementId(String::from("blue-jammer")),
        aperture_id: String::from("BLUE_EW"),
        faction: EmsoFaction::Blue,
        kind: EmitterKind::Jammer,
        position: Geodetic::from_degrees(38.25, -75.0, 6_000.0),
        band: x_band(),
        center_freq_hz: 9_500_000_000.0,
        bandwidth_hz: 20_000_000.0,
        tx_power_dbm: 62.0,
        tx_gain_dbi: 18.0,
        priority: 8,
        active: true,
        spoof_drag_mps: None,
        spoof_bearing_deg: None,
    })?;
    let jam = jammed.step(SimInstant::START, &[], None)?;
    let obs_jam = jam
        .radar_observations
        .first()
        .ok_or_else(|| EmsoError::EmitterNotFound(String::from("missing jammed obs")))?;
    assert!(obs_jam.js_ratio_db.is_some());
    assert!(obs_jam.snr_db < obs_clean.snr_db);
    assert!(obs_jam.detection_probability <= obs_clean.detection_probability);
    Ok(())
}

#[test]
fn saif_blanking_and_inhibit_arbitration_enforced() -> Result<(), EmsoError> {
    let mut world = build_fixture(true)?;
    let requests = vec![
        ApertureAllocationRequest {
            requester: ElementId(String::from("red-esm")),
            aperture_id: String::from("RED_AESA"),
            band: x_band(),
            is_transmit: false,
            priority: 12,
            start_at: SimInstant::START,
            duration_us: 1_000,
        },
        ApertureAllocationRequest {
            requester: ElementId(String::from("red-radar")),
            aperture_id: String::from("RED_AESA"),
            band: x_band(),
            is_transmit: true,
            priority: 5,
            start_at: SimInstant::START,
            duration_us: 1_000,
        },
    ];
    let report = world.step(SimInstant::START, &requests, None)?;
    assert!(report.blanking_pulses_issued >= 1);
    assert!(report.transmit_inhibits_issued >= 1);
    let obs = report
        .radar_observations
        .first()
        .ok_or_else(|| EmsoError::EmitterNotFound(String::from("missing inhibited obs")))?;
    assert!(obs.transmit_inhibited);
    assert_eq!(obs.detection_probability, 0.0);

    let mut no_lt = build_fixture(false)?;
    assert!(no_lt.step(SimInstant::START, &requests, None).is_err());
    Ok(())
}

#[test]
fn gnss_jammer_and_spoofer_emit_typed_impairment_hooks() -> Result<(), EmsoError> {
    let mut world = build_fixture(true)?;
    world.register_emitter(EmitterSpec {
        id: ElementId(String::from("red-gnss-jam")),
        aperture_id: String::from("RED_GNSS"),
        faction: EmsoFaction::Red,
        kind: EmitterKind::GnssJammer,
        position: Geodetic::from_degrees(38.24, -75.0, 200.0),
        band: l1_band(),
        center_freq_hz: 1_575_420_000.0,
        bandwidth_hz: 4_000_000.0,
        tx_power_dbm: 45.0,
        tx_gain_dbi: 6.0,
        priority: 5,
        active: true,
        spoof_drag_mps: None,
        spoof_bearing_deg: None,
    })?;
    world.register_emitter(EmitterSpec {
        id: ElementId(String::from("red-gnss-spoof")),
        aperture_id: String::from("RED_SPOOF"),
        faction: EmsoFaction::Red,
        kind: EmitterKind::GnssSpoofer,
        position: Geodetic::from_degrees(38.24, -75.0, 200.0),
        band: l1_band(),
        center_freq_hz: 1_575_420_000.0,
        bandwidth_hz: 2_000_000.0,
        tx_power_dbm: 35.0,
        tx_gain_dbi: 6.0,
        priority: 5,
        active: true,
        spoof_drag_mps: Some(8.5),
        spoof_bearing_deg: Some(135.0),
    })?;
    let report = world.step(SimInstant::START, &[], None)?;
    let hook = report
        .gnss_impairments
        .first()
        .ok_or_else(|| EmsoError::ReceiverNotFound(String::from("missing gnss hook")))?;
    assert!(hook.outage_recommended);
    assert!(hook.jamming_intensity > 0.5);
    assert!(hook.spoof_recommended);
    assert_eq!(hook.spoof_drag_mps, Some(8.5));
    assert_eq!(hook.spoof_bearing_deg, Some(135.0));
    Ok(())
}

#[test]
fn snapshot_fork_is_deterministic_and_bearing_is_north() -> Result<(), EmsoError> {
    let origin = Geodetic::from_degrees(38.0, -75.0, 100.0);
    let north = Geodetic::from_degrees(38.5, -75.0, 100.0);
    let brg = bearing_deg_true(&origin, &north);
    assert!(brg < 1.0 || brg > 359.0);
    let _loss = path_loss_db(&origin, &north, 9_500_000_000.0)?;

    let world = build_fixture(true)?;
    let snap = world.snapshot();
    let mut fork_a = EmsoWorld::fork(&snap);
    let mut fork_b = EmsoWorld::fork(&snap);
    let _a = fork_a.step(SimInstant::START, &[], None)?;
    let _b = fork_b.step(SimInstant::START, &[], None)?;
    assert_eq!(fork_a.state_digest(), fork_b.state_digest());
    Ok(())
}
