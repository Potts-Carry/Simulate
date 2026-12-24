//! Check the build of a thunderstorm against the real cloud volume and density shader.

use std::error::Error;

use bytemuck::Zeroable;

use super::{
    AtmosphereUniformGpu, CellGpu, CloudFieldGpu, MarchMode, coverage, dispatch, grown,
    march_shader,
};
use crate::atmosphere::noise_gen::CloudNoiseTextures;

const STORM: &str = include_str!("storm.wgsl");
const POINTS: usize = 2_048;
/// Extinction per metre that hides whatever is a few hundred metres behind it.
const CLOUDY: f32 = 0.002;

/// One storm over the viewer whose anvil streams towards positive `x`.
fn storm() -> AtmosphereUniformGpu {
    AtmosphereUniformGpu {
        observer_and_time: [0.0, 6_371_000.0, 4.5, 1.0],
        cam_vel_and_quality: [1_000_000.0, 0.0, 32_768.0, 1.0],
        field: CloudFieldGpu {
            sampling: [960, 540, 0, 0],
            east: [1.0, 0.0, 0.0, 0.0],
            north: [0.0, 1.0, 0.0, 1.0],
            up: [0.0, 0.0, 1.0, 1.0],
            cells: [
                CellGpu {
                    position: [0.0, 0.0, 750.0, 13_200.0],
                    radii: [6_500.0, 15_275.0, 1.0, 0.0],
                    flow: [1.0, 0.0, 0.0, 0.0],
                },
                CellGpu::default(),
            ],
            ..CloudFieldGpu::default()
        },
        ..AtmosphereUniformGpu::zeroed()
    }
}

/// Place of point `i` in a slice, in core radii along and across the outflow.
fn spot(i: usize) -> [f32; 2] {
    [0.754_877_67_f64, 0.569_840_29]
        .map(|step| (3.0 * (2.0 * (0.5 + i as f64 * step).fract() - 1.0)) as f32)
}

/// Share of the places chosen by `within` that are in cloud.
fn cloudy(slice: &[f32], within: impl Fn(f32, f32) -> bool) -> f32 {
    let inside: Vec<bool> = slice
        .iter()
        .enumerate()
        .filter(|(i, _)| {
            let [along, across] = spot(*i);
            within(along, across)
        })
        .map(|(_, density)| *density > CLOUDY)
        .collect();
    assert!(inside.len() > 20, "{} places", inside.len());
    inside.iter().filter(|cloud| **cloud).count() as f32 / inside.len() as f32
}

#[test]
fn a_storm_is_a_heap_of_towers_under_a_streaming_anvil() -> Result<(), Box<dyn Error>> {
    let source = format!("{}\n{STORM}", march_shader(MarchMode::General));
    crate::tests::validate_shader(&source)?;
    let Some(gpu) = crate::tests::gpu::try_host_gpu() else {
        return Ok(());
    };
    let (device, queue) = (&gpu.device, &gpu.queue);
    let noise = CloudNoiseTextures::new(device, queue);
    let mut data = storm();
    let (_volume, clouds) = grown(device, queue, &mut data.field);
    let size = (32 * POINTS * 4) as u64;
    let bytes = dispatch(device, queue, source, size, 32, |layout, out| {
        coverage::inputs(device, (&noise, &clouds.map), layout, out, &data, true)
    })?;
    let (values, _) = bytes.as_chunks::<4>();
    let values: Vec<f32> = values.iter().copied().map(f32::from_ne_bytes).collect();
    assert!(values.iter().all(|density| density.is_finite()));
    let slice = |h: f32| {
        let level = ((h * 32.0) as usize).min(31);
        &values[level * POINTS..(level + 1) * POINTS]
    };
    let core = |along: f32, across: f32| along.hypot(across) < 0.8;
    let around = |along: f32, across: f32| along.hypot(across) > 2.1;
    let shares: Vec<f32> = (0..32)
        .map(|level| cloudy(slice((level as f32 + 0.5) / 32.0), core))
        .collect();
    // The weather model counts most of the core as cloud.
    assert!(cloudy(slice(0.1), core) > 0.75, "{shares:.2?}");
    assert!(cloudy(slice(0.3), core) > 0.6, "{shares:.2?}");
    // Fewer towers reach every greater height, yet the updraft feeds the anvil.
    assert!(cloudy(slice(0.55), core) < cloudy(slice(0.1), core));
    assert!(cloudy(slice(0.55), core) > 0.3, "{shares:.2?}");
    assert_eq!(cloudy(slice(0.3), around), 0.0);
    // The anvil covers the downwind side and leaves the other one open.
    let ice = slice(0.84);
    let downwind = cloudy(ice, |along, across| along > 1.2 && across.abs() < 0.8);
    let upwind = cloudy(ice, |along, _| along < -1.8);
    assert!(downwind > 0.6 && upwind < 0.1, "{downwind} {upwind}");
    // The weather model ends the cloud at 0.845 of the depth, and higher in the middle.
    let ring = |along: f32, across: f32| (0.8..1.6).contains(&along.hypot(across));
    let ring_ice = cloudy(slice(0.80), |along, across| {
        along > 0.0 && ring(along, across)
    });
    let above = cloudy(slice(0.89), ring);
    assert!(ring_ice > 0.6 && above < 0.05, "{ring_ice} {above}");
    let dome = |along: f32, across: f32| along.hypot(across) < 0.4;
    assert!(cloudy(slice(0.86), dome) > cloudy(slice(0.86), ring));
    assert_eq!(cloudy(slice(0.99), |_, _| true), 0.0);
    Ok(())
}
