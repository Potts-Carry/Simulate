//! A moving flight profile. The timed path includes simulation and compositing,
//! and excludes cold tile loading, screenshot readback and image encoding.

use super::{AppSimError, Instant, Path, SkyRig, VerifyHarness, View, poll_gpu, transit};
use std::fmt::Write as _;

const FRAMES: &str = "SIMULATE_PROFILE_FRAMES";

/// Requested PNG sequence length, separate from the profiling frame count.
pub(super) fn sequence_length() -> Result<Option<u32>, AppSimError> {
    std::env::var_os("SIMULATE_VERIFY_SEQUENCE")
        .map(|n| {
            n.to_string_lossy()
                .parse::<u32>()
                .ok()
                .filter(|n| (1..=600).contains(n))
                .ok_or_else(|| AppSimError::Screenshot {
                    detail: "SIMULATE_VERIFY_SEQUENCE must be 1 to 600 frames".to_owned(),
                })
        })
        .transpose()
}

fn count() -> u32 {
    std::env::var(FRAMES)
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
        .min(3600)
}

pub(super) fn enabled() -> bool {
    count() > 0
}

pub(super) fn measure(
    view: &View,
    h: &mut VerifyHarness,
    sky: &mut SkyRig,
    dir: &Path,
) -> Result<(), AppSimError> {
    let frames = count();
    if frames == 0 {
        return Ok(());
    }
    let latency = std::env::var_os("SIMULATE_PROFILE_LATENCY").is_some();
    let info = h.gpu.adapter.get_info();
    let device = format!(
        "DEVICE,{},{:?},size={:?}",
        info.name, info.backend, h.size_px
    );
    let mut timings = Vec::with_capacity(frames as usize);
    let track = transit::find(view.name);
    if let Some(maps) = h.rig.maps_mut() {
        maps.truth_mut().record_frame_spans(frames as usize);
    }
    poll_gpu(&h.gpu)?;
    let start = Instant::now();
    for frame in 0..frames {
        let t0 = Instant::now();
        if track.is_none_or(|t| frame > 0 && !t.frozen()) {
            View::advance(h)?;
        }
        let t1 = Instant::now();
        if let Some(t) = track {
            t.prepare(h, sky, false, frame, frames)?;
        } else {
            view.prepare(h, sky, false, 0.0)?;
        }
        h.submit_flight_overlay()?;
        let t2 = Instant::now();
        if latency {
            poll_gpu(&h.gpu)?;
        }
        let t3 = Instant::now();
        timings.push([t1 - t0, t2 - t1, t3 - t2]);
    }
    poll_gpu(&h.gpu)?;
    let mean_ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(frames);
    h.gpu.check_device()?;
    let costs = save_samples(view.name, &timings, dir)?;
    save_spans(view.name, h, dir)?;
    let metric = if latency { "latency" } else { "submit" };
    let quantile = |f: f64| {
        costs
            .get((f64::from(frames - 1) * f).round() as usize)
            .copied()
            .unwrap_or_default()
    };
    let summary = format!(
        "PROFILE,{},frames={frames},sync={latency},mean_ms={mean_ms:.3},{metric}_p50_ms={:.3},{metric}_p95_ms={:.3}",
        view.name,
        quantile(0.5),
        quantile(0.95)
    );
    // Release builds compile out info spans. Keep the measurements available
    // without instrumenting the render thread or raising its log level.
    let result = format!("{device}\n{summary}\n");
    std::fs::write(dir.join(format!("{}-profile.txt", view.name)), result).map_err(|err| {
        AppSimError::Screenshot {
            detail: err.to_string(),
        }
    })?;
    h.draw_flight_overlay_to_png(&dir.join(format!("{}-end.png", view.name)))
}

/// Writes what the frames of the scene were spent on, one line for each stage of each frame.
fn save_spans(name: &str, h: &mut VerifyHarness, dir: &Path) -> Result<(), AppSimError> {
    let spans = h
        .rig
        .maps_mut()
        .map(|maps| maps.truth_mut().take_frame_spans())
        .unwrap_or_default();
    let mut table = String::from("frame,clock,stage,us\n");
    for span in spans {
        let clock = if span.on_gpu { "gpu" } else { "cpu" };
        let us = span.duration.as_secs_f64() * 1e6;
        writeln!(table, "{},{clock},{},{us:.1}", span.frame, span.name).map_err(|err| {
            AppSimError::Screenshot {
                detail: err.to_string(),
            }
        })?;
    }
    std::fs::write(dir.join(format!("{name}-stages.csv")), table).map_err(|err| {
        AppSimError::Screenshot {
            detail: err.to_string(),
        }
    })
}

fn save_samples(
    name: &str,
    timings: &[[std::time::Duration; 3]],
    dir: &Path,
) -> Result<Vec<f64>, AppSimError> {
    let mut costs = Vec::with_capacity(timings.len());
    let mut samples = String::from("frame,advance_us,encode_us,wait_us\n");
    for (frame, timing) in timings.iter().enumerate() {
        let [advance, encode, wait] = timing.map(|d| d.as_secs_f64() * 1e6);
        costs.push((advance + encode + wait) / 1000.0);
        writeln!(samples, "{frame},{advance:.1},{encode:.1},{wait:.1}").map_err(|err| {
            AppSimError::Screenshot {
                detail: err.to_string(),
            }
        })?;
    }
    std::fs::write(dir.join(format!("{name}-timings.csv")), samples).map_err(|err| {
        AppSimError::Screenshot {
            detail: err.to_string(),
        }
    })?;
    costs.sort_by(f64::total_cmp);
    Ok(costs)
}
