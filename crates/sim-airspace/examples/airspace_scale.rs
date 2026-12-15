//! Single-thread CPU scale measurement. No file sink or Python calls.
use std::hint::black_box;
use std::io::{self, Write};
use std::time::Instant;

use sim_airspace::{AirspaceEnv, Error, Fcfs, Metrics, Scenario};

fn workload(count: usize, fixed: bool) -> Result<Scenario, Error> {
    let mut spec = Scenario::ny_nj()?;
    spec.resize_demand(count)?;
    if fixed {
        // Five physical pads. Use long enough windows to serve every job.
        spec.horizon_s = 1_200 + 60 * u32::try_from(count).map_err(|_| Error::Invalid("fleet"))?;
        spec.step_ms = 300_000;
    } else {
        // Hold demand per pad constant. Every replica competes on the same
        // calendars, with no allocation of a dedicated pad to any aircraft.
        let factor = count / 10;
        for port in &mut spec.vertiports {
            let original = port.pads.clone();
            for repeat in 1..factor {
                port.pads
                    .extend(original.iter().map(|id| format!("{id}-{repeat:06}")));
            }
        }
        spec.horizon_s = 1_200;
    }
    Ok(spec)
}

fn median_us<T>(mut operation: impl FnMut() -> Result<T, Error>) -> Result<f64, Error> {
    let mut samples = Vec::new();
    for _ in 0..7 {
        let start = Instant::now();
        let value = black_box(operation()?);
        samples.push(start.elapsed().as_secs_f64() * 1e6);
        drop(value);
    }
    samples.sort_by(f64::total_cmp);
    samples
        .get(3)
        .copied()
        .ok_or(Error::Invalid("no measurement"))
}

fn time_rollouts(env: &mut AirspaceEnv) -> Result<(Metrics, f64), Error> {
    // Warm caches and obtain the reference result before starting the timer.
    env.reset(42)?;
    let metrics = env.rollout(&mut Fcfs, None)?;
    let reference = env.event_digest();
    let mut times = Vec::new();
    for _ in 0..3 {
        env.reset(42)?;
        let start = Instant::now();
        let repeated = env.rollout(&mut Fcfs, None)?;
        times.push(start.elapsed().as_secs_f64());
        if repeated != metrics || env.event_digest() != reference {
            return Err(Error::Replay);
        }
    }
    times.sort_by(f64::total_cmp);
    Ok((
        metrics,
        *times.get(1).ok_or(Error::Invalid("no timed rollout"))?,
    ))
}

fn measure(count: usize, fixed: bool) -> Result<(), Error> {
    let spec = workload(count, fixed)?;
    let pads = spec.vertiports.iter().map(|p| p.pads.len()).sum::<usize>();
    let mut env = AirspaceEnv::new(spec)?;
    let (metrics, elapsed) = time_rollouts(&mut env)?;
    let active = metrics.passenger_legs.departures + metrics.repositioning_legs.departures;
    let landed = metrics.passenger_legs.completions + metrics.repositioning_legs.completions;
    if active != count || landed != count || metrics.resource_overlaps != 0 {
        return Err(Error::Invalid("traffic or resource invariant failed"));
    }
    // Measure populated checkpoints separately from end-to-end rollout.
    env.reset(42)?;
    env.step(&[])?;
    let saved = env.snapshot()?;
    let snapshot = median_us(|| env.snapshot())?;
    let fork = median_us(|| AirspaceEnv::fork(&saved))?;
    writeln!(
        io::stdout(),
        "{},{pads},{active},{landed},{},{:.0},{:.6},{},{:.0},{snapshot:.2},{fork:.2},{}",
        metrics.registered_aircraft,
        metrics.peak_airborne,
        metrics.at.as_seconds(),
        elapsed,
        metrics.events,
        metrics.events as f64 / elapsed,
        metrics.resource_overlaps
    )?;
    Ok(())
}

fn main() -> Result<(), Error> {
    let fixed = std::env::args().skip(1).any(|arg| arg == "--fixed-pads");
    writeln!(
        io::stdout(),
        "registered,pads,departed,landed,peak_airborne,sim_s,wall_s,events,events_s,snapshot_us,fork_us,overlaps"
    )?;
    for count in [10, 100, 1_000, 10_000] {
        measure(count, fixed)?;
    }
    Ok(())
}
