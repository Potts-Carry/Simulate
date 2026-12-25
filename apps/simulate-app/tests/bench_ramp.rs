//! The bench can reach both ground starts in one session.
use sim_core::ControlInputs;
use simulate_app::{Equipment, bench::Bench};

#[test]
fn ramp_and_threshold_remain_distinct() -> Result<(), Box<dyn std::error::Error>> {
    let mut bench = Bench::new(Equipment::default())?;
    bench.stand_at("KDOV")?;
    let threshold = bench.vehicle_state().position_ecef;
    bench.park_at("KDOV")?;
    assert!(
        bench
            .clearance_m()
            .is_some_and(|height| (0.0..3.0).contains(&height))
    );
    let ramp = bench.vehicle_state().position_ecef;
    assert!(threshold.distance(ramp) > 1.);
    bench.fly(1., 0.004, ControlInputs::default())?;
    assert!(bench.vehicle_state().position_ecef.distance(ramp) < 1.);
    assert!(bench.park_at("no such airport").is_err());
    bench.stand_at("KDOV")?;
    assert_eq!(threshold, bench.vehicle_state().position_ecef);
    Ok(())
}
