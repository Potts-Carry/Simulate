//! Check the cover response against the real noise volumes and density shader.

use std::error::Error;

use bytemuck::Zeroable;
use wgpu::util::DeviceExt;

use super::{AtmosphereUniformGpu, CloudFieldGpu, MarchMode, dispatch, grown, march_shader};
use crate::atmosphere::{cumulus::CumulusMap, noise_gen::CloudNoiseTextures};

const COVERAGE: &str = include_str!("coverage.wgsl");
const DETAIL: &str = include_str!("detail.wgsl");

/// The regional weather map, which the edge detail does not read.
const REGION: u32 = 5;

/// A deck of cloud `kind`, or low cloud in a cyclone eye when there is none.
fn field(cover: f32, kind: Option<f32>) -> AtmosphereUniformGpu {
    // Put the regional weather texture outside its active window so the
    // check only measures the transfer from deck cover to visible cloud.
    let mut field = CloudFieldGpu {
        sampling: [960, 540, 0, 0],
        east: [0.967, 0.255, 0.0, 1.0],
        north: [-0.161, 0.609, 0.777, 0.0],
        up: [0.198, -0.751, 0.630, 1.0],
        decks: [
            [cover, 1_350.0, 2_450.0, kind.unwrap_or_default()],
            [0.0; 4],
            [0.0; 4],
            [0.0; 4],
        ],
        extinction: [0.0715, 0.0, 0.0, 0.0],
        ..CloudFieldGpu::default()
    };
    if kind.is_none() {
        field.east = [0.967, 0.255, 0.0, 0.0];
        field.cyclone = [0.0, 0.0, 22_000.0, 110_000.0];
        field.vortex = [14_500.0, 1.0, 1.0, 450.0];
        field.eye_cloud = [cover, 450.0, 1_850.0, 0.054];
    }
    AtmosphereUniformGpu {
        observer_and_time: [0.0, 6_371_000.0, 4.5, 1.0],
        cam_vel_and_quality: [1_000_000.0, 0.0, 32_768.0, 1.0],
        cloud_params: [cover, 1_350.0, 2_450.0, 0.0],
        field,
        ..AtmosphereUniformGpu::zeroed()
    }
}

pub(super) fn inputs(
    device: &wgpu::Device,
    (noise, clouds): (&CloudNoiseTextures, &CumulusMap),
    layout: &wgpu::BindGroupLayout,
    out: &wgpu::Buffer,
    data: &AtmosphereUniformGpu,
    regional: bool,
) -> wgpu::BindGroup {
    let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("cloud coverage"),
        contents: bytemuck::bytes_of(data),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        address_mode_w: wgpu::AddressMode::Repeat,
        min_filter: wgpu::FilterMode::Linear,
        mag_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let entries = [
        (0, uniform.as_entire_binding()),
        (
            REGION,
            wgpu::BindingResource::TextureView(&noise.weather_2d_view),
        ),
        (6, wgpu::BindingResource::TextureView(&noise.base_3d_view)),
        (7, wgpu::BindingResource::TextureView(&noise.detail_3d_view)),
        (9, wgpu::BindingResource::Sampler(&sampler)),
        (12, out.as_entire_binding()),
    ]
    .into_iter()
    .filter(|(binding, _)| regional || *binding != REGION)
    .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
    .chain(clouds.entries(13).into_iter().filter(|_| regional))
    .collect::<Vec<_>>();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("cloud coverage"),
        layout,
        entries: &entries,
    })
}

#[test]
fn sky_and_eye_column_cover_follow_weather() -> Result<(), Box<dyn Error>> {
    let source = format!("{}\n{COVERAGE}", march_shader(MarchMode::General));
    crate::tests::validate_shader(&source)?;
    let Some(gpu) = crate::tests::gpu::try_host_gpu() else {
        return Ok(());
    };
    let (device, queue) = (&gpu.device, &gpu.queue);
    let noise = CloudNoiseTextures::new(device, queue);
    let decks = [0.0, 1.0, 2.0]
        .into_iter()
        .flat_map(|kind| [0.15, 0.35, 0.65, 0.85].map(|cover| (Some(kind), cover)));
    for (kind, cover) in decks.chain([0.20, 0.58, 0.75].map(|cover| (None, cover))) {
        let eye = kind.is_none();
        let mut data = field(cover, kind);
        let (_volume, clouds) = grown(device, queue, &mut data.field);
        let bytes = dispatch(
            device,
            queue,
            source.clone(),
            256 * 256 * 4,
            32,
            |layout, out| inputs(device, (&noise, &clouds.map), layout, out, &data, true),
        )?;
        let mut count = 0u32;
        let mut sum = 0.0;
        let (samples, remainder) = bytes.as_chunks::<4>();
        assert!(remainder.is_empty());
        for value in samples.iter().copied().map(f32::from_ne_bytes) {
            if eye && value == -1.0 {
                continue;
            }
            assert!((0.0..=1.0).contains(&value));
            sum += f64::from(value);
            count = count.wrapping_add(1);
        }
        assert!(count >= 50_000);
        let mean = sum / f64::from(count);
        let view = if eye { "eye columns" } else { "sky dome" };
        tracing::debug!(
            view,
            ?kind,
            cover,
            opacity = mean,
            rays = count,
            "cloud coverage"
        );
        // Tolerate filtering and rounding differences across GPU backends.
        assert!(
            (mean - f64::from(cover)).abs() < 0.05,
            "{view} {kind:?} {cover} vs {mean}"
        );
    }
    Ok(())
}

// Compare the same individual rays. Checking just the mean opacity would
// allow shifted openings on the frame that a new cell enters the scene.
#[test]
fn specialized_marches_preserve_deck_and_eye_opacity_per_ray() -> Result<(), Box<dyn Error>> {
    let Some(gpu) = crate::tests::gpu::try_host_gpu() else {
        return Ok(());
    };
    let (device, queue) = (&gpu.device, &gpu.queue);
    let noise = CloudNoiseTextures::new(device, queue);
    for (kind, mode) in [
        (Some(0.0), MarchMode::Stratiform),
        (Some(1.0), MarchMode::Cumuliform),
        (None, MarchMode::Cyclone),
    ] {
        let mut data = field(0.52, kind);
        let (_volume, clouds) = grown(device, queue, &mut data.field);
        let trace = |variant| {
            dispatch(
                device,
                queue,
                format!("{}\n{COVERAGE}", march_shader(variant)),
                256 * 256 * 4,
                32,
                |layout, out| inputs(device, (&noise, &clouds.map), layout, out, &data, true),
            )
        };
        let general = trace(MarchMode::General)?;
        let single = trace(mode)?;
        let (values, _) = single.as_chunks::<4>();
        let (reference, _) = general.as_chunks::<4>();
        let mut error = 0.0;
        for (&a, &b) in values.iter().zip(reference) {
            error += f64::from((f32::from_ne_bytes(a) - f32::from_ne_bytes(b)).abs());
        }
        let mean = error / values.len() as f64;
        assert!(
            mean < 0.001,
            "{mode:?}, mean absolute opacity change {mean}"
        );
    }
    Ok(())
}

#[test]
fn a_cloud_keeps_its_ragged_edge_at_every_height_above_the_base() -> Result<(), Box<dyn Error>> {
    let source = format!("{}\n{DETAIL}", march_shader(MarchMode::General));
    crate::tests::validate_shader(&source)?;
    let Some(gpu) = crate::tests::gpu::try_host_gpu() else {
        return Ok(());
    };
    let (device, queue) = (&gpu.device, &gpu.queue);
    let noise = CloudNoiseTextures::new(device, queue);
    let data = field(0.35, Some(1.0));
    let bytes = dispatch(device, queue, source, 256 * 256 * 4, 32, |layout, out| {
        let clouds = CumulusMap::empty(device);
        inputs(device, (&noise, &clouds), layout, out, &data, false)
    })?;
    let (samples, _) = bytes.as_chunks::<4>();
    let samples: Vec<f64> = samples
        .iter()
        .map(|value| f64::from(f32::from_ne_bytes(*value)))
        .collect();
    let spread: Vec<f64> = samples
        .chunks(8 * 256)
        .map(|level| {
            let count = level.len() as f64;
            let mean = level.iter().sum::<f64>() / count;
            (level.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / count).sqrt()
        })
        .collect();
    assert_eq!(spread.len(), 32);
    let widest = spread.iter().copied().fold(0.0, f64::max);
    let barest = spread.iter().copied().fold(f64::MAX, f64::min);
    tracing::debug!(barest, widest, "edge detail by height");
    assert!(widest > 0.02, "no detail at all: {spread:.4?}");
    // Hanging shreds give way to bulging turrets a little above the base. A smooth
    // ribbon there shows up as a flat blade on the side of a nearby cloud.
    assert!(barest > 0.35 * widest, "bare level: {spread:.4?}");
    Ok(())
}
