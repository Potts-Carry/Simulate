//! Integration tests for `flightdeck-pilotage` multi-vehicle monitoring and fenced takeover.

use flightdeck_pilotage::{
    ClientConfig, ControlLeaseState, DIRECT_SCOPE, EfbGcsMonitor, Generation, PilotageAdapterError,
    ScopeId, VehicleEndpointKind, VehicleEndpointSpec, VehicleId, VehicleTakeoverSlot,
};
use pilotage_client_session::ReconnectPolicy;

fn sim_endpoint() -> VehicleEndpointSpec {
    VehicleEndpointSpec {
        id: "sim-c172".to_owned(),
        label: "Simulated C172".to_owned(),
        kind: VehicleEndpointKind::SimulatedHost,
        uri: "wt://127.0.0.1:4433/sim".to_owned(),
        vehicle_id: VehicleId::new(1),
        scope: ScopeId::new(DIRECT_SCOPE),
    }
}

fn dji_endpoint() -> VehicleEndpointSpec {
    VehicleEndpointSpec {
        id: "dji-mavic".to_owned(),
        label: "DJI Mavic 3".to_owned(),
        kind: VehicleEndpointKind::RealDjiAdapter,
        uri: "wt://127.0.0.1:4434/dji".to_owned(),
        vehicle_id: VehicleId::new(2),
        scope: ScopeId::new(DIRECT_SCOPE),
    }
}

#[test]
fn monitors_simulated_and_real_dji_endpoints() {
    let mut monitor = EfbGcsMonitor::new(ClientConfig {
        client_name: "efb-test".to_owned(),
        reconnect: ReconnectPolicy::default(),
        join_token: None,
    });
    monitor.register_endpoint(sim_endpoint()).expect("sim");
    monitor.register_endpoint(dji_endpoint()).expect("dji");
    assert_eq!(monitor.endpoints().len(), 2);
    assert_eq!(
        monitor.active_monitored_endpoint().map(|e| e.kind),
        Some(VehicleEndpointKind::SimulatedHost)
    );
    let selected = monitor
        .select_monitored_endpoint("dji-mavic")
        .expect("select dji");
    assert_eq!(selected.kind, VehicleEndpointKind::RealDjiAdapter);
}

#[test]
fn enforces_single_vehicle_release_before_take_and_monotonic_generation() {
    let sim = sim_endpoint();
    let dji = dji_endpoint();
    let mut slot = VehicleTakeoverSlot::new();

    slot.begin_take(&sim).expect("begin sim take");
    slot.record_grant(
        &sim.id,
        sim.vehicle_id,
        sim.scope.clone(),
        Generation::new(4),
    )
    .expect("grant gen 4");
    assert_eq!(slot.active_generation(), Some(Generation::new(4)));

    let err = slot.begin_take(&dji).expect_err("must release sim first");
    assert!(matches!(
        err,
        PilotageAdapterError::ReleaseBeforeTakeRequired { .. }
    ));

    let released_gen = slot.begin_release(&sim.id).expect("begin release");
    assert_eq!(released_gen, Generation::new(4));
    assert!(matches!(
        slot.begin_take(&dji),
        Err(PilotageAdapterError::ReleaseBeforeTakeRequired { .. })
    ));

    assert!(slot.confirm_released(&sim.id));
    assert_eq!(slot.state(), &ControlLeaseState::Observing);

    // Regressed generation on the same vehicle/scope must be rejected.
    slot.begin_take(&sim).expect("retake sim");
    let stale = slot.record_grant(
        &sim.id,
        sim.vehicle_id,
        sim.scope.clone(),
        Generation::new(3),
    );
    assert!(matches!(
        stale,
        Err(PilotageAdapterError::StaleGeneration { .. })
    ));
    slot.confirm_released(&sim.id);

    // Higher generation on DJI succeeds after release.
    slot.begin_take(&dji).expect("take dji");
    slot.record_grant(&dji.id, dji.vehicle_id, dji.scope, Generation::new(1))
        .expect("grant dji gen 1");
    assert_eq!(slot.active_generation(), Some(Generation::new(1)));
}
