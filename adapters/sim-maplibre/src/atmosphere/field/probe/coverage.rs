//! Check the cover response against the real noise volumes and density shader.

use std::error::Error;

use bytemuck::Zeroable;
use wgpu::util::DeviceExt;

use super::{AtmosphereUniformGpu, CloudFieldGpu, MarchMode, dispatch, march_shader};
use crate::atmosphere::noise_gen::CloudNoiseTextures;

const COVERAGE: &str = include_str!("coverage.wgsl");

fn field(cover: f32, eye: bool) -> AtmosphereUniformGpu {
    // Put the regional weather texture outside its active window so the
    // check only measures the transfer from deck cover to visible cloud.
    let mut field = CloudFieldGpu {
        sampling: [960, 540, 0, 0],
        east: [0.967, 0.255, 0.0, 1.0],
        north: [-0.161, 0.609, 0.777, 0.0],
        up: [0.198, -0.751, 0.630, 1.0],
        decks: [[cover, 1_350.0, 2_450.0, 1.0], [0.0; 4], [0.0; 4], [0.0; 4]],
        extinction: [0.0715, 0.0, 0.0, 0.0],
        ..CloudFieldGpu::default()
    };
    if eye {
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

fn inputs(
    device: &wgpu::Device,
    noise: &CloudNoiseTextures,
    layout: &wgpu::BindGroupLayout,
    out: &wgpu::Buffer,
    data: &AtmosphereUniformGpu,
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
            5,
            wgpu::BindingResource::TextureView(&noise.weather_2d_view),
        ),
        (6, wgpu::BindingResource::TextureView(&noise.base_3d_view)),
        (7, wgpu::BindingResource::TextureView(&noise.detail_3d_view)),
        (9, wgpu::BindingResource::Sampler(&sampler)),
        (12, out.as_entire_binding()),
    ]
    .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("cloud coverage"),
        layout,
        entries: &entries,
    })
}

#[test]
fn cumulus_sky_and_eye_column_cover_follow_weather() -> Result<(), Box<dyn Error>> {
    let source = format!("{}\n{COVERAGE}", march_shader(MarchMode::General));
    crate::tests::validate_shader(&source)?;
    let Some(gpu) = crate::tests::gpu::try_host_gpu() else {
        return Ok(());
    };
    let (device, queue) = (&gpu.device, &gpu.queue);
    let noise = CloudNoiseTextures::new(device, queue);
    for (eye, cover) in [
        (false, 0.15),
        (false, 0.35),
        (false, 0.65),
        (false, 0.85),
        (true, 0.20),
        (true, 0.58),
        (true, 0.75),
    ] {
        let data = field(cover, eye);
        let bytes = dispatch(
            device,
            queue,
            source.clone(),
            256 * 256 * 4,
            32,
            |layout, out| inputs(device, &noise, layout, out, &data),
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
        tracing::debug!(view, cover, opacity = mean, rays = count, "cloud coverage");
        // Tolerate filtering and rounding differences across GPU backends.
        assert!(
            (mean - f64::from(cover)).abs() < 0.05,
            "{view} {cover} vs {mean}"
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
        (0.0, MarchMode::Stratiform),
        (1.0, MarchMode::Cumuliform),
        (0.0, MarchMode::Cyclone),
    ] {
        let mut data = field(0.52, mode == MarchMode::Cyclone);
        let [[_, _, _, layer_kind], ..] = &mut data.field.decks;
        *layer_kind = kind;
        let trace = |variant| {
            dispatch(
                device,
                queue,
                format!("{}\n{COVERAGE}", march_shader(variant)),
                256 * 256 * 4,
                32,
                |layout, out| inputs(device, &noise, layout, out, &data),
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
