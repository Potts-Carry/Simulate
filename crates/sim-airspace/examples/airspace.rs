//! Three counterfactuals from a shared pre-dispatch checkpoint.
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Write};
use std::path::PathBuf;

use sim_airspace::{
    AirspaceEnv, BatchJob, DeferDeparture, Error, Fcfs, ObservationFrame, PadClosure, Report,
    RolloutDataset, Scenario, WindowConfig, run_batch, seconds,
};

struct Options {
    scenario: Scenario,
    seed: u64,
    out: PathBuf,
    delay_s: u32,
    closure_s: u32,
    summary: bool,
}

fn number<T: std::str::FromStr>(s: &str) -> Result<T, Error> {
    s.parse()
        .map_err(|_| Error::Invalid("invalid numeric option"))
}

fn options() -> Result<Option<Options>, Error> {
    let mut args = std::env::args().skip(1);
    let mut opts = Options {
        scenario: Scenario::ny_nj()?,
        seed: 42,
        out: "target/airspace".into(),
        delay_s: 120,
        closure_s: 120,
        summary: false,
    };
    let (mut count, mut step_ms, mut horizon_s) = (None, None, None);
    while let Some(name) = args.next() {
        if name == "--help" {
            writeln!(
                io::stdout(),
                "airspace [--scenario FILE] [--seed N] [--aircraft N] \
                [--step-ms N] [--horizon-s N] [--delay-s N] [--closure-s N] [--out DIR] [--summary]\n\
                airspace --replay FILE"
            )?;
            return Ok(None);
        }
        if name == "--summary" {
            opts.summary = true;
            continue;
        }
        let value = args.next().ok_or(Error::Invalid("option needs a value"))?;
        match name.as_str() {
            "--scenario" => opts.scenario = Scenario::from_json(&fs::read_to_string(value)?)?,
            "--seed" => opts.seed = number(&value)?,
            "--aircraft" => count = Some(number(&value)?),
            "--step-ms" => step_ms = Some(number(&value)?),
            "--horizon-s" => horizon_s = Some(number(&value)?),
            "--delay-s" => opts.delay_s = number(&value)?,
            "--closure-s" => opts.closure_s = number(&value)?,
            "--out" => opts.out = value.into(),
            _ => return Err(Error::Invalid("unknown option, see --help")),
        }
    }
    if let Some(count) = count {
        opts.scenario.resize_demand(count)?;
    }
    if let Some(step) = step_ms {
        opts.scenario.step_ms = step;
    }
    if let Some(end) = horizon_s {
        opts.scenario.horizon_s = end;
    }
    Ok(Some(opts))
}

fn experiment(opts: &Options) -> Result<BTreeMap<String, AirspaceEnv>, Error> {
    let mut parent = AirspaceEnv::new(opts.scenario.clone())?;
    let initial = parent.reset(opts.seed)?;
    let snapshot = parent.snapshot()?;
    let baseline = AirspaceEnv::fork(&snapshot)?;
    let deferred = AirspaceEnv::fork(&snapshot)?;
    let mut closed = AirspaceEnv::fork(&snapshot)?;
    let first = &initial
        .flights
        .first()
        .ok_or(Error::Invalid("no flight"))?
        .value
        .schedule;
    let pad_id = initial
        .ports
        .iter()
        .find(|p| p.entity_id == first.destination)
        .and_then(|p| p.value.pads.first())
        .ok_or(Error::Invalid("no pad"))?;
    let eta = u64::from(first.scheduled_s) + u64::from(first.duration_s);
    closed.close_pad(PadClosure {
        id: "maintenance".into(),
        pad_id: pad_id.clone(),
        announced_at: initial.at,
        start: seconds(eta),
        end: seconds(eta + u64::from(opts.closure_s)),
    })?;
    let until = seconds(u64::from(first.scheduled_s) + u64::from(opts.delay_s));
    let policy = |frame: &ObservationFrame| {
        Ok(if frame.at == initial.at {
            vec![DeferDeparture::new("defer", frame.at, &first.id, until)]
        } else {
            Vec::new()
        })
    };
    let results = run_batch([
        ("baseline".into(), BatchJob::new(baseline.snapshot()?, Fcfs)),
        ("defer".into(), BatchJob::new(deferred.snapshot()?, policy)),
        ("closure".into(), BatchJob::new(closed.snapshot()?, Fcfs)),
    ]);
    results
        .into_iter()
        .map(|(id, result)| Ok((id, result?)))
        .collect()
}

fn export(opts: &Options, label: &str, env: &AirspaceEnv) -> Result<usize, Error> {
    let log = opts.out.join(format!("{label}.jsonl"));
    env.export_jsonl(BufWriter::new(File::create(&log)?))?;
    let replay = AirspaceEnv::replay_jsonl(BufReader::new(File::open(log)?))?;
    if replay.report()? != env.report()? {
        return Err(Error::Replay);
    }
    // Least whole-second interval on this decision grid.
    let step = env.scenario().step_ms;
    let (mut a, mut b) = (step, 1000);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    let offset = step / a;
    let long = offset
        .checked_mul(3)
        .ok_or(Error::Invalid("window too long"))?;
    let config = WindowConfig {
        history_s: long,
        horizons_s: vec![offset, long],
    };
    let dataset = RolloutDataset::new(&replay, config)?;
    let windows = opts.out.join(format!("{label}.windows.jsonl"));
    dataset.export_jsonl(BufWriter::new(File::create(windows)?))?;
    Ok(dataset.len())
}

fn display(report: &Report, label: &str, windows: Option<usize>) -> Result<(), Error> {
    let m = &report.metrics;
    let show = |x: Option<f64>| x.map_or_else(|| "N/A".to_owned(), |value| format!("{value:.2}"));
    let time = |s: Option<usize>| s.map_or_else(|| "N/A".to_owned(), |v| v.to_string());
    let second = report
        .flights
        .iter()
        .nth(1)
        .and_then(|(_, v)| v.arrival.as_ref());
    writeln!(
        io::stdout(),
        "{label:9} {:>5.0} {:>6} {:>6} {:>6} {:>7} {:>6} {:>6} {:>5} {:>7} {:>6}",
        m.at.as_seconds(),
        m.passenger_completions,
        show(m.mean_wait_s),
        show(m.p95_wait_s),
        m.passenger_backlog,
        m.repositioning_legs.completions,
        show(m.pad_utilization.map(|f| 100.0 * f)),
        m.resource_overlaps,
        time(windows),
        show(second.map(|s| s.start.as_seconds()))
    )?;
    Ok(())
}

fn main() -> Result<(), Error> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--replay") {
        let path = args.next().ok_or(Error::Invalid("provide a JSONL file"))?;
        if args.next().is_some() {
            return Err(Error::Invalid("replay uses the recorded configuration"));
        }
        let env = AirspaceEnv::replay_jsonl(BufReader::new(File::open(path)?))?;
        let mut out = io::stdout().lock();
        serde_json::to_writer_pretty(&mut out, &env.report()?)?;
        writeln!(out)?;
        return Ok(());
    }
    let Some(opts) = options()? else {
        return Ok(());
    };
    let worlds = experiment(&opts)?;
    let second = worlds
        .values()
        .next()
        .and_then(|w| w.scenario().flights.get(1))
        .map_or("2nd", |f| f.id.as_str());
    if !opts.summary {
        fs::create_dir_all(&opts.out)?;
    }
    writeln!(
        io::stdout(),
        "branch    end_s people mean_s  p95_s backlog ferries pad_% pairs windows {second}_arr_s"
    )?;
    let mut reports = BTreeMap::new();
    for label in ["baseline", "defer", "closure"] {
        let world = worlds.get(label).ok_or(Error::Replay)?;
        let report = world.report()?;
        let count = if opts.summary {
            None
        } else {
            Some(export(&opts, label, world)?)
        };
        display(&report, label, count)?;
        reports.insert(label, report);
    }
    if !opts.summary {
        fs::write(
            opts.out.join("comparison.json"),
            serde_json::to_vec_pretty(&reports)?,
        )?;
        writeln!(
            io::stdout(),
            "Verified replay and wrote reports, streams and windows in {}",
            opts.out.display()
        )?;
    }
    Ok(())
}
