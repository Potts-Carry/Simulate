//! Count brightness peaks in actual PAPI rows, including subpixel phases.

use sim_scenery::VgsiSide;

use super::{Bench, HEIGHT, Photo, TestResult, View, WIDTH};
use crate::weather_pass::runway_lights::tests::on_path_papi;

fn peaks(photo: &Photo, view: &View) -> TestResult<Vec<(u32, u8, u8)>> {
    let y = (HEIGHT as f32 * 0.5 + view.focal() * 3_f32.to_radians().tan()) as u32;
    let mut peaks = Vec::new();
    for x in 1..WIDTH - 1 {
        let [r, g, ..] = photo.pixel(x, y)?;
        let [left, ..] = photo.pixel(x - 1, y)?;
        let [right, ..] = photo.pixel(x + 1, y)?;
        if r > 110 && r > left && r >= right {
            peaks.push((x, r, g));
        }
    }
    Ok(peaks)
}

fn check_row(view: &View, photo: &Photo, side: VgsiSide) -> TestResult {
    let y = (HEIGHT as f32 * 0.5 + view.focal() * 3_f32.to_radians().tan()) as u32;
    let points = peaks(photo, view)?;
    assert_eq!(points.len(), 4, "peaks {points:?}");
    let mut previous = None::<(u32, u8)>;
    for (i, &(x, r, g)) in points.iter().enumerate() {
        let white = (i < 2) == (side == VgsiSide::Left);
        assert_eq!(g > 110, white, "wrong cue in {points:?}");
        if let Some((last, level)) = previous {
            assert!(x - last >= 3, "merged centres {points:?}");
            let mut minimum = u8::MAX;
            for gap in last + 1..x {
                let [red, ..] = photo.pixel(gap, y)?;
                minimum = minimum.min(red);
            }
            // At least half the weaker peak's contrast must disappear in the gap.
            assert!(
                minimum < 51 + (level.min(r) - 51) / 2,
                "shallow gap {minimum}: {points:?}"
            );
        }
        previous = Some((x, r));
    }
    Ok(())
}

#[test]
fn four_papi_peaks_on_final_with_six_and_nine_metre_spacing() -> TestResult {
    let Some(host) = crate::tests::gpu::try_host_gpu() else {
        return Ok(());
    };
    let mut bench = Bench::new(&host, wgpu::TextureFormat::Rgba8Unorm);
    for lines in [720, 1080] {
        for (width, side) in [(18.0, VgsiSide::Left), (45.0, VgsiSide::Right)] {
            for nm in [0.3, 0.5, 0.6, 1.0, 1.5, 2.0, 3.0] {
                for (night, step) in [(0.0, 1.0), (1.0, 0.72)] {
                    let view = View {
                        lines,
                        night,
                        ..View::default()
                    };
                    let mut row = on_path_papi(nm, width, side);
                    for lamp in &mut row {
                        let [.., intensity] = &mut lamp.color_intensity;
                        *intensity *= step;
                    }
                    let photo = bench.render(&view.frame(row), None)?;
                    check_row(&view, &photo, side)?;
                }
            }
        }
    }
    Ok(())
}

#[test]
fn calibrated_camera_preserves_true_angular_positions() -> TestResult {
    let Some(host) = crate::tests::gpu::try_host_gpu() else {
        return Ok(());
    };
    let mut bench = Bench::new(&host, wgpu::TextureFormat::Rgba8Unorm);
    let view = View {
        pilot: false,
        ..View::default()
    };
    let row = on_path_papi(3.0, 18.0, VgsiSide::Left);
    let physical = bench.render(&view.frame(row.clone()), None)?;
    let pilot = View::default();
    let enhanced = bench.render(&pilot.frame(row.clone()), None)?;
    assert_ne!(physical.0, enhanced.0);
    let mut left = f32::INFINITY;
    let mut right = f32::NEG_INFINITY;
    for light in row {
        let [x, d, ..] = light.pos_radius;
        let projected = WIDTH as f32 * 0.5 + view.focal() * x / d;
        left = left.min(projected);
        right = right.max(projected);
    }
    let recorded = peaks(&physical, &view)?;
    assert!(!recorded.is_empty());
    for (x, ..) in recorded {
        let center = x as f32 + 0.5;
        assert!((left - 1.0..=right + 1.0).contains(&center));
    }
    // A physically resolved row needs no cue adjustment in either view.
    let near = on_path_papi(0.5, 45.0, VgsiSide::Left);
    assert_eq!(
        bench.render(&view.frame(near.clone()), None)?.0,
        bench.render(&pilot.frame(near), None)?.0
    );
    Ok(())
}
