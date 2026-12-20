use super::{
    BarrierFace, BarrierShaderGlobalState, FixedWingBarrierParams, OwnshipBarrierState,
    compute_barrier_envelope, compute_soft_wall_damping, evaluate_prism_barrier,
};

fn level_state(ve: f64, vn: f64, vu: f64) -> OwnshipBarrierState {
    OwnshipBarrierState {
        lat_deg: 40.6895,
        lon_deg: -74.1745,
        alt_m: 600.0,
        vel_east_mps: ve,
        vel_north_mps: vn,
        vel_up_mps: vu,
    }
}

#[test]
fn envelope_scales_with_fixed_wing_turn_radius_and_vertical_speed() {
    let params = FixedWingBarrierParams::default();
    let slow = compute_barrier_envelope(level_state(30.0, 0.0, 0.0), params);
    let fast = compute_barrier_envelope(level_state(90.0, 0.0, 0.0), params);
    assert!(fast.min_turn_radius_m > slow.min_turn_radius_m * 4.0);
    assert!(fast.stop_horiz_m > slow.stop_horiz_m);
    assert!(fast.warn_horiz_m > fast.stop_horiz_m);

    let climb = compute_barrier_envelope(level_state(50.0, 0.0, 6.0), params);
    let level = compute_barrier_envelope(level_state(50.0, 0.0, 0.0), params);
    assert!(climb.stop_vert_m > level.stop_vert_m);
}

#[test]
fn prism_barrier_distinguishes_closing_vs_receding_and_floor_vs_wall() {
    let params = FixedWingBarrierParams::default();
    let east_wall = [
        (900.0, -2_000.0),
        (3_000.0, -2_000.0),
        (3_000.0, 2_000.0),
        (900.0, 2_000.0),
    ];
    let closing = evaluate_prism_barrier(
        level_state(55.0, 0.0, 0.0),
        &east_wall,
        -200.0,
        400.0,
        params,
    );
    let receding = evaluate_prism_barrier(
        level_state(-55.0, 0.0, 0.0),
        &east_wall,
        -200.0,
        400.0,
        params,
    );
    assert_eq!(closing.dominant_face, BarrierFace::SideWall);
    assert!(closing.proximity > receding.proximity);
    assert!(closing.ttc_s.is_some());
    assert!(receding.ttc_s.is_none());

    let overhead_shelf = [
        (-2_000.0, -2_000.0),
        (2_000.0, -2_000.0),
        (2_000.0, 2_000.0),
        (-2_000.0, 2_000.0),
    ];
    let floor_eval = evaluate_prism_barrier(
        level_state(0.0, 0.0, 5.0),
        &overhead_shelf,
        120.0,
        900.0,
        params,
    );
    assert_eq!(floor_eval.dominant_face, BarrierFace::Floor);
    assert!(floor_eval.proximity > 0.5);
    assert!(floor_eval.grad_enu[2] < -0.9);
}

#[test]
fn soft_wall_damping_pushes_away_from_penetrated_or_closing_boundary() {
    let params = FixedWingBarrierParams::default();
    let box_ahead = [
        (700.0, -1_000.0),
        (2_000.0, -1_000.0),
        (2_000.0, 1_000.0),
        (700.0, 1_000.0),
    ];
    let eval = evaluate_prism_barrier(
        level_state(50.0, 0.0, 0.0),
        &box_ahead,
        -300.0,
        300.0,
        params,
    );
    let damp = compute_soft_wall_damping(eval, [50.0, 0.0, 0.0], params);
    assert!(damp.active);
    assert!(damp.correction_vel_enu_mps[0] < 0.0);

    let gs = BarrierShaderGlobalState::from_ownship(level_state(50.0, 0.0, 0.0), params);
    assert!((gs.merc_x - 0.293_96).abs() < 1e-3);
    assert!(gs.meters_per_merc > 25_000_000.0 && gs.meters_per_merc < 35_000_000.0);
    assert!(gs.warn_horiz_m > gs.stop_horiz_m);
}
