//! Command-line modes that render, serve, or demonstrate something instead of flying the app.

use std::path::PathBuf;
use std::process::ExitCode;

use tracing::{error, info};

use crate::weather_rig::StartupVehicle;
use crate::{
    flock_bridge, flock_demo, flock_mission_clips, flock_showcase, flock_videos, gallery,
    hurricane_mission, weather_showcase,
};

/// Runs the mode the command line asks for, or returns `None` to fly the app.
pub(super) fn run_special_mode() -> Option<ExitCode> {
    if let Some(dir) = parse_flag_path("--render-gallery") {
        return Some(match gallery::render_gallery(&dir) {
            Ok(count) => {
                info!(count, dir = %dir.display(), "rendered headless screenshot gallery");
                ExitCode::SUCCESS
            }
            Err(err) => {
                error!(error = %err, source = ?std::error::Error::source(&err), "gallery render failed");
                ExitCode::FAILURE
            }
        });
    }
    if let Some(dir) = parse_flag_path("--render-weather-showcase") {
        return Some(match weather_showcase::render_weather_showcase(&dir) {
            Ok(count) => {
                info!(count, dir = %dir.display(), "rendered headless weather showcase");
                ExitCode::SUCCESS
            }
            Err(err) => {
                error!(error = %err, source = ?std::error::Error::source(&err), "weather showcase render failed");
                ExitCode::FAILURE
            }
        });
    }
    if let Some(dir) = parse_flag_path("--render-hurricane-mission") {
        let slug = parse_optional_flag_value("--vehicle").flatten();
        let vehicle = slug.as_deref().map(StartupVehicle::parse);
        if vehicle == Some(None) {
            error!(slug, "unknown aircraft for the hurricane mission");
            return Some(ExitCode::FAILURE);
        }
        return Some(report_count(
            hurricane_mission::render_hurricane_mission(&dir, vehicle.flatten()),
            "hurricane mission scenes",
            &dir,
        ));
    }
    run_flock_special_mode()
}

fn run_flock_special_mode() -> Option<ExitCode> {
    if let Some(dir) = parse_flag_path("--render-flock-showcase") {
        return Some(report_count(
            flock_showcase::render_flock_showcase(&dir),
            "flock showcase",
            &dir,
        ));
    }
    if let Some(dir) = parse_flag_path("--render-flock-videos") {
        return Some(report_count(
            flock_videos::render_flock_videos(&dir),
            "flock videos",
            &dir,
        ));
    }
    if let Some(dir) = parse_flag_path("--flock-mission-clips") {
        return Some(report_count(
            flock_mission_clips::render_mission_clips(&dir),
            "flock mission key clips",
            &dir,
        ));
    }
    if let Some(addr_opt) = parse_optional_flag_value("--flock-bridge") {
        return Some(report_unit(
            flock_bridge::run_http_bridge(addr_opt.as_deref()),
            "flock HTTP bridge",
        ));
    }
    if std::env::args()
        .skip(1)
        .any(|a| a == "--flock-bridge-stdio")
    {
        return Some(report_unit(
            flock_bridge::run_stdio_bridge(),
            "flock stdio bridge",
        ));
    }
    parse_flock_demo_flag().map(|p| report_unit(flock_demo::run_flock_demo(p), "flock demo"))
}

fn report_count(
    res: Result<usize, crate::error::AppSimError>,
    label: &str,
    dir: &std::path::Path,
) -> ExitCode {
    match res {
        Ok(count) => {
            info!(count, dir = %dir.display(), "rendered headless {label}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            error!(error = %err, source = ?std::error::Error::source(&err), "{label} failed");
            ExitCode::FAILURE
        }
    }
}

fn report_unit(res: Result<(), crate::error::AppSimError>, label: &str) -> ExitCode {
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            error!(error = %err, source = ?std::error::Error::source(&err), "{label} failed");
            ExitCode::FAILURE
        }
    }
}

fn parse_flag_path(flag: &str) -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == flag {
            return args.next().map(PathBuf::from);
        }
    }
    None
}

fn parse_optional_flag_value(flag: &str) -> Option<Option<String>> {
    let prefix = format!("{flag}=");
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if let Some(val) = arg.strip_prefix(&prefix) {
            return Some(Some(val.to_owned()));
        }
        if arg == flag {
            let next = args.next().filter(|s| !s.starts_with("--"));
            return Some(next);
        }
    }
    None
}

fn parse_flock_demo_flag() -> Option<sim_flock::FlockPreset> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if let Some(raw) = arg.strip_prefix("--flock-demo=") {
            return Some(
                sim_flock::FlockPreset::from_id(raw)
                    .unwrap_or(sim_flock::FlockPreset::StarlingMurmurationRibbon),
            );
        }
        if arg == "--flock-demo" {
            let next = args.next();
            let preset = next
                .as_deref()
                .filter(|s| !s.starts_with("--"))
                .and_then(sim_flock::FlockPreset::from_id)
                .unwrap_or(sim_flock::FlockPreset::StarlingMurmurationRibbon);
            return Some(preset);
        }
    }
    None
}
