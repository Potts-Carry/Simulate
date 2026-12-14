//! A moving flight profile. The timed path includes simulation and compositing,
//! and excludes cold tile loading, screenshot readback and image encoding.

use super::{
    AppSimError, Instant, Path, SHOT_SIZE, SkyRig, VerifyHarness, View, poll_gpu, transit,
};
use std::fmt::Write as _;

const FRAMES: &str = "SIMULATE_PROFILE_FRAMES";

pub(super) fn size_px() -> Result<[u32; 2], AppSimError> {
    std::env::var("SIMULATE_VERIFY_SIZE")
        .ok()
        .map_or(Ok(SHOT_SIZE), |v| {
            parse_size(&v).ok_or_else(|| AppSimError::Screenshot {
                detail: "SIMULATE_VERIFY_SIZE must be WIDTHxHEIGHT, 320x180 to 4096x4096"
                    .to_owned(),
            })
        })
}

fn parse_size(v: &str) -> Option<[u32; 2]> {
    let (width, height) = v.split_once('x')?;
    let w = width.parse().ok()?;
    let h = height.parse().ok()?;
    ((320..=4096).contains(&w) && (180..=4096).contains(&h)).then_some([w, h])
}

#[test]
fn target_size_accepts_odd_width_and_rejects_invalid_extents() {
    assert_eq!(parse_size("1920x1080"), Some([1920, 1080]));
    assert_eq!(parse_size("1365x767"), Some([1365, 767]));
    for invalid in ["", "0x0", "1080", "3840x4097", "1920x", "-1x1080"] {
        assert_eq!(parse_size(invalid), None);
    }
}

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
