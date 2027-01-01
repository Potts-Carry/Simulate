use super::*;
use world::surveillance::{
    Band, EngineConfig, ObservationTime, PositionObservation, ProducerInstanceId, SourceRef,
    SurveillanceEngine, TimeBasis, TrafficObservation, Wgs84Position,
};

fn make_cand(id: u64, icao: u32, delivery: DeliveryPath) -> Option<ProjectedCandidate> {
    let key = TrackKey::new(AddressNamespace::Icao, icao);
    let mut obs = TrafficObservation::new(
        ObservationTime {
            received_at_micros: 1_000_000,
            observed_at_micros: 1_000_000,
            basis: TimeBasis::LocalIngress,
        },
        SourceRef::new(1, 0, delivery),
        ObservationOrigin::AdsbDirect {
            band: Band::Adsb1090,
        },
        key,
    );
    obs.position = Some(PositionObservation::Decoded(Wgs84Position {
        latitude_deg: 40.70,
        longitude_deg: -74.15,
    }));
    let mut eng =
        SurveillanceEngine::new(EngineConfig::default(), ProducerInstanceId::new(1)).ok()?;
    eng.ingest(obs, |_| {}).ok()?;
    let snapshot = eng.snapshot(key)?.snapshot().clone();
    Some(ProjectedCandidate {
        snapshot,
        target: TrafficDisplayTarget {
            track_id: id,
            address_hex: format!("{icao:06X}"),
            callsign: "N123AB".to_owned(),
            placard: String::new(),
            latitude_deg: 40.70,
            longitude_deg: -74.15,
            altitude_msl_m: 1_000.0,
            ground_speed_kt: 120.0,
            offset_enu_m: [0.0; 3],
            velocity_enu_mps: [0.0, 60.0, 0.0],
            track_true_deg: Some(0.0),
            slant_range_nm: 1.0,
            rel_altitude_hundreds_ft: 0,
            vertical_trend: 0,
            time_to_cpa_s: 0.0,
            cpa_horizontal_m: 0.0,
            threat: crate::traffic::TrafficThreat::Other,
            on_ground: false,
            active: true,
            delivery_code: 0,
            source_mask: delivery_bit(delivery),
            ownship_shadow: false,
            display_tier: crate::traffic::TrafficDisplayTier::BackgroundTraffic,
            visible_in_filter: true,
            altitude_tag: String::new(),
        },
        has_explicit_callsign: true,
        has_altitude: true,
        has_relative_altitude: true,
        has_velocity: true,
    })
}

#[test]
fn panel_precedence_beats_gdl90_which_beats_internet() {
    assert_eq!(delivery_precedence(DeliveryPath::InstalledAvionics), 4);
    assert_eq!(delivery_precedence(DeliveryPath::LocalReceiver), 3);
    assert_eq!(delivery_precedence(DeliveryPath::NetworkProvider), 2);
    assert_eq!(delivery_precedence(DeliveryPath::Simulator), 1);
    assert_eq!(delivery_precedence(DeliveryPath::Replay), 1);
    let (Some(c_net), Some(c_gdl), Some(c_pnl)) = (
        make_cand(1, 0xAB_CDEF, DeliveryPath::NetworkProvider),
        make_cand(2, 0xAB_CDEF, DeliveryPath::LocalReceiver),
        make_cand(3, 0xAB_CDEF, DeliveryPath::InstalledAvionics),
    ) else {
        return;
    };
    assert!(authority_rank(&c_pnl) > authority_rank(&c_gdl));
    assert!(authority_rank(&c_gdl) > authority_rank(&c_net));
    let mut ledger = SourceLedger::default();
    let mut counts = SurveillanceSourceCounts::default();
    let out = deduplicate_candidates(
        vec![c_net, c_gdl, c_pnl],
        &mut ledger,
        1_000_000,
        &mut counts,
    );
    assert_eq!(out.len(), 1);
    assert_eq!(out.first().map(|c| c.target.track_id), Some(3));
    assert_eq!(
        out.first().map(|c| c.target.source_mask),
        Some(SOURCE_MASK_PANEL | SOURCE_MASK_GDL90 | SOURCE_MASK_INTERNET)
    );
}
