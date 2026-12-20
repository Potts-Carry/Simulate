//! Pure-Rust fixed wargaming conformance, hardware-fabric benchmark, and rollout harness.

mod bench_runner;
mod cli;
mod monte_carlo_runner;
mod monte_carlo_setup;
mod rollout_runner;
mod vcrm_runner;

use std::io::{self, Write};
use std::process::ExitCode;

use cli::{Command, parse_args};
use thiserror::Error;

#[derive(Debug, Error)]
enum HarnessError {
    #[error("CLI error: {0}")]
    Cli(String),
    #[error("VCRM compliance audit failed")]
    VcrmFailed,
    #[error("hardware benchmark check failed: {0}")]
    BenchFailed(String),
    #[error("rollout determinism check failed: {0}")]
    RolloutFailed(String),
    #[error("monte-carlo check failed: {0}")]
    MonteCarloFailed(String),
    #[error(transparent)]
    Oms(#[from] sim_oms::OmsError),
    #[error(transparent)]
    Emso(#[from] sim_emso::EmsoError),
    #[error(transparent)]
    Effects(#[from] sim_effects::EffectsError),
    #[error(transparent)]
    Logistics(#[from] sim_logistics::LogisticsError),
    #[error(transparent)]
    Bridge(#[from] sim_core::BridgeError),
    #[error(transparent)]
    Airspace(#[from] sim_airspace::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Io(#[from] io::Error),
}

fn run() -> Result<bool, HarnessError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_args(&args).map_err(HarnessError::Cli)? {
        Command::Help => {
            writeln!(io::stdout(), "{}", cli::usage_text())?;
            Ok(true)
        }
        Command::VcrmCheck => {
            let report = vcrm_runner::run_default_vcrm_check();
            writeln!(io::stdout(), "{}", serde_json::to_string_pretty(&report)?)?;
            if report.passed {
                Ok(true)
            } else {
                Err(HarnessError::VcrmFailed)
            }
        }
        Command::BenchHardware { sync, steps } => {
            let summary = bench_runner::run_bench(sync, steps)?;
            writeln!(io::stdout(), "{}", serde_json::to_string_pretty(&summary)?)?;
            Ok(true)
        }
        Command::Rollout { branches, seed } => {
            let summary = rollout_runner::run_rollout(branches, seed)?;
            writeln!(io::stdout(), "{}", serde_json::to_string_pretty(&summary)?)?;
            Ok(true)
        }
        Command::MonteCarlo {
            branches,
            turns,
            seed,
        } => {
            let summary = monte_carlo_runner::run_monte_carlo(branches, turns, seed)?;
            writeln!(io::stdout(), "{}", serde_json::to_string_pretty(&summary)?)?;
            Ok(true)
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(err) => {
            if writeln!(io::stderr(), "wargame-harness error: {err}").is_err() {
                return ExitCode::FAILURE;
            }
            ExitCode::FAILURE
        }
    }
}
