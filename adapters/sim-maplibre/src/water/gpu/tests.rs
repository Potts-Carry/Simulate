//! Exercise distance reduction with a real draw and a single half-float texel readback.

use super::*;
use maplibre::render::host_gpu::HostGpu;
use wgpu::util::DeviceExt;

type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

fn fixture(device: &wgpu::Device, segments: &[[[f32; 4]; 2]]) -> GpuWaterTile {
    let segment_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("shore test segments"),
        contents: bytemuck::cast_slice(segments),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let stub = || {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 4,
            usage: wgpu::BufferUsages::VERTEX,
            mapped_at_creation: false,
        })
    };
    GpuWaterTile {
        generation: 1,
        shoreline: Some((segment_buffer, segments.len() as u32)),
        spray: None,
        vertices: stub(),
        indices: stub(),
        bridge_vertices: None,
        bridge_indices: None,
        bridge_count: 0,
    }
}

fn probe(gpu: &HostGpu, pass: &WaterPassGpu, slot: &SlotWaterGpu) -> TestResult<[u16; 4]> {
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    pass.shoreline.record(&mut encoder, slot, &pass.tiles);
    let texture = pass.shoreline.view.texture();
    let dst = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("shore texel"),
        size: 8,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            aspect: wgpu::TextureAspect::All,
            origin: wgpu::Origin3d {
                x: texture.width() / 2,
                y: texture.height() / 2,
                z: 0,
            },
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &dst,
            layout: Default::default(),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    dst.map_async(wgpu::MapMode::Read, .., move |res| {
        let _sent = tx.send(res);
    });
    gpu.device.poll(wgpu::PollType::wait_indefinitely())?;
    rx.recv()??;
    let mapped = dst.get_mapped_range(..)?;
    let pixel: [u16; 4] = bytemuck::pod_read_unaligned(&mapped);
    Ok(pixel)
}

#[test]
fn shore_reduction_keeps_the_nearest_in_each_channel_and_clears_between_views() -> TestResult<()> {
    let Some(gpu) = crate::tests::gpu::try_host_gpu() else {
        tracing::info!("Skipping shoreline texture readback, no GPU adapter available");
        return Ok(());
    };
    let mut pass = WaterPassGpu::new(
        &gpu.device,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        wgpu::TextureFormat::Depth24PlusStencil8,
        1,
    );
    // With a two-metre texel, the first centre after the origin is at (1,1).
    // Two adjacent tiles contribute different parts of the same waterline.
    let edge = |channel: f32, d: f32| [[-21., d + 1., 0., channel], [31., d + 1., 0., channel]];
    pass.tiles.insert(
        5,
        fixture(&gpu.device, &[edge(0., 0.), edge(1., 20.), edge(2., 60.)]),
    );
    pass.tiles.insert(
        8,
        fixture(&gpu.device, &[edge(0., 50.), edge(2., 40.), edge(3., 60.)]),
    );
    let draw = WaterDrawUniform {
        enu_from_tile: glam::Mat4::IDENTITY.to_cols_array_2d(),
        ..WaterDrawUniform::zeroed()
    };
    let mut slot = pass.new_slot(&gpu.device, DRAW_STRIDE);
    gpu.queue
        .write_buffer(&slot.uniforms, 0, bytemuck::bytes_of(&draw));
    for id in [5, 5, 8] {
        slot.commands.push(WaterDrawCmd {
            gpu_id: id,
            indices: 0..0,
            cutout_offset: None,
            surface_offset: 0,
            shore: Some(crate::water::shoreline::Transform::new(
                glam::Mat4::IDENTITY,
                0.0,
            )),
            spray: false,
        });
    }
    // Half-precision values for 0, 1/4, 1/2, 3/4 of the 80 m reach.
    let pixel = probe(&gpu, &pass, &slot)?;
    for (actual, target) in pixel.into_iter().zip([0, 0x3400, 0x3800, 0x3a00]) {
        assert!(actual.abs_diff(target) <= 1, "distance channels {pixel:x?}");
    }
    for cmd in &mut slot.commands {
        cmd.shore = None;
    }
    assert_eq!(probe(&gpu, &pass, &slot)?, [0x3c00; 4]);
    Ok(())
}
