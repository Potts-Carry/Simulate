//! Exercise the flight shader's actual interval and terrain-shadow code on a GPU.

use std::{error::Error, sync::mpsc};

use bytemuck::Zeroable;
use wgpu::util::{DeviceExt, DownloadBuffer, TextureDataOrder};

use super::{CellGpu, CloudFieldGpu};
use crate::atmosphere::{clouds::CLOUDS_RAYMARCH_SHADER, gpu::AtmosphereUniformGpu};

const PROBE: &str = r"
@group(0) @binding(12) var<storage, read_write> measured: array<vec4<f32>, 8>;

@compute @workgroup_size(1)
fn probe() {
    let away = volume_range(vec3<f32>(1.0, 0.0, 0.0), 11000.0);
    let up = volume_range(normalize(vec3<f32>(0.0, 0.0001, 1.0)), 20000.0);
    measured[0] = vec4<f32>(f32(away.count), away.ranges[0], f32(up.count));
    measured[1] = vec4<f32>(up.ranges[0], up.ranges[1]);
    let sun = vec3<f32>(0.0, 0.0, 1.0);
    let tower = vec3<f32>(-12500.0, 0.0, -6400.0);
    let wall = vec3<f32>(28000.0, 0.0, -6400.0);
    measured[2] = vec4<f32>(field_shadow(tower, sun), field_shadow(wall, sun),
        field_shadow(tower + sun * 15000.0, sun), field_shadow(wall + sun * 15000.0, sun));
    let light = Illumination(sun, sun, vec3<f32>(0.2), sun, sun, 1.0, 1.0, 0.00005);
    let dark = cloud_radiance(light, 1.0, vec4<f32>(0.009, 0.34, 0.0, 1.0), tower, 5000.0);
    let lit = cloud_radiance(light, 1.0, vec4<f32>(0.009, 0.34, 0.8, 1.0), tower, 5000.0);
    measured[3] = vec4<f32>(abs(lit.rgb - dark.rgb), lit.a - dark.a);
    let dir = vec2<f32>(1.0, 0.0);
    let offset = vec2<f32>(-3.0, 4.0);
    let vertical = cylinder_range(vec2<f32>(0.0), offset, 4.0);
    let miss = cylinder_range(dir, offset, 3.0);
    measured[4] = vec4<f32>(cylinder_range(dir, offset, 5.0),
        select(0.0, 1.0, vertical.x < vertical.y), select(0.0, 1.0, miss.x < miss.y));
    let rd = vec3<f32>(1.0, 0.0, 0.0);
    let fog = airlight(rd, sun, 1.0);
    let ground = ground_scattering(rd, sun, 0.0, vec3<f32>(0.0));
    var rain = light;
    rain.air = fog;
    rain.haze = u_atmo.weather_params.z;
    let distant = cloud_radiance(rain, 1.0, vec4<f32>(0.009, 0.34, 0.0, 1.0), wall, 50000.0);
    measured[5] = vec4<f32>(abs(ground - fog), length(distant.rgb - fog));
    // Compare the last Compact segment at close entry and at the horizon,
    // and check both ends of the physical deck.
    let u = 52.0 / 53.0;
    measured[6] = vec4<f32>(1.0 - step_fraction(u, 0.91, 0.0),
        1.0 - step_fraction(u, 0.91, 1.0), column_height(0.0, 1.0), column_height(1.0, -1.0));
    measured[7] = vec4<f32>(light_detail(true, 11750.0), sample_phase(0.75, 1u, 0.75487767),
        cyclone_shape(vec3<f32>(0.0), 1000.0).x, column_height(0.93, 1.0));
}
";

fn column() -> AtmosphereUniformGpu {
    let cloud = CellGpu {
        position: [-12_500.0, 0.0, 700.0, 8_000.0],
        radii: [5_000.0, 10_000.0, 1.0, 0.0],
        ..CellGpu::default()
    };
    let mut decks = [[0.0; 4]; 4];
    if let Some(layer) = decks.first_mut() {
        *layer = [0.6, 9_000.0, 9_500.0, 0.0];
    }
    AtmosphereUniformGpu {
        observer_and_time: [6_400.0, 6_371_000.0, 0.0, 1.0],
        cam_vel_and_quality: [0.0, 0.0, 32_768.0, 1.0],
        weather_params: [0.0, 0.0, 3.912 / 5_135.0, 0.31],
        cloud_params: [0.8, 9_000.0, 9_500.0, 0.0],
        field: CloudFieldGpu {
            sampling: [853, 480, 0, 0],
            east: [1.0, 0.0, 0.0, 1.0],
            north: [0.0, 1.0, 0.0, 1.0],
            up: [0.0, 0.0, 1.0, 1.0],
            decks,
            cyclone: [0.0, 0.0, 28_000.0, 200_000.0],
            vortex: [14_500.0, 1.0, 1.0, 450.0],
            cells: [cloud, CellGpu::default()],
            ..CloudFieldGpu::default()
        },
        ..AtmosphereUniformGpu::zeroed()
    }
}

fn inputs(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    out: &wgpu::Buffer,
) -> wgpu::BindGroup {
    let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("storm geometry"),
        contents: bytemuck::bytes_of(&column()),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let noise = |dimension| {
        let tex = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("uniformly dense test volume"),
                size: wgpu::Extent3d::default(),
                mip_level_count: 1,
                sample_count: 1,
                dimension,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            TextureDataOrder::LayerMajor,
            &[255; 4],
        );
        tex.create_view(&wgpu::TextureViewDescriptor::default())
    };
    let weather = noise(wgpu::TextureDimension::D2);
    let volume = noise(wgpu::TextureDimension::D3);
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
    let entries = [
        (0, uniform.as_entire_binding()),
        (4, wgpu::BindingResource::TextureView(&weather)),
        (5, wgpu::BindingResource::TextureView(&weather)),
        (6, wgpu::BindingResource::TextureView(&volume)),
        (7, wgpu::BindingResource::TextureView(&volume)),
        (9, wgpu::BindingResource::Sampler(&sampler)),
        (10, wgpu::BindingResource::Sampler(&sampler)),
        (12, out.as_entire_binding()),
    ]
    .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("storm probe"),
        layout,
        entries: &entries,
    })
}

#[test]
fn exiting_anvil_clear_eye_and_elevated_receivers() -> Result<(), Box<dyn Error>> {
    let source = format!("{CLOUDS_RAYMARCH_SHADER}\n{PROBE}");
    crate::tests::validate_shader(&source)?;
    let Some(gpu) = crate::tests::gpu::try_host_gpu() else {
        return Ok(());
    };
    let (device, queue) = (&gpu.device, &gpu.queue);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("storm probe"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("probe"),
        compilation_options: wgpu::PipelineCompilationOptions::default(),
        cache: None,
    });
    let out = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 128,
        mapped_at_creation: false,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
    });
    let group = inputs(device, queue, &pipeline.get_bind_group_layout(0), &out);
    let mut commands = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = commands.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(1, 1, 1);
    }
    queue.submit([commands.finish()]);
    let (tx, rx) = mpsc::channel();
    DownloadBuffer::read_buffer(device, queue, &out.slice(..), move |result| {
        drop(tx.send(result));
    });
    device.poll(wgpu::PollType::wait_indefinitely())?;
    let bytes = rx.recv()??;
    check_measurements(bytemuck::pod_read_unaligned(&bytes));
    Ok(())
}

fn check_measurements(measured: [[f32; 4]; 8]) {
    let [
        range,
        layers,
        shadows,
        lightning,
        cylinders,
        fog_error,
        steps,
        sampling,
    ] = measured;
    let [quadratic, cubic, foot, cap] = steps;
    assert!(cubic > 0.0 && cubic < 0.55 * quadratic);
    assert_eq!((foot, cap), (0.0, 1.0));
    let [detail, phase, eye_shape, crest] = sampling;
    assert_eq!(eye_shape, -1.0);
    assert!((0.87..0.93).contains(&crest));
    assert!((detail - 0.5).abs() < 1e-5);
    assert!((phase - 0.504_877_7).abs() < 1e-5);
    // Shadowed land and distant cloud must fade into the same horizon.
    assert!(fog_error.into_iter().all(|v| v < 0.0001), "{fog_error:?}");
    assert_eq!(cylinders, [-6.0, 0.0, 0.0, 0.0]);
    let [n, enter, leave, vertical] = range;
    let [start, end, base, top] = layers;
    let [cell, eye, high_cell, high_eye] = shadows;
    let [red, green, blue, flash] = lightning;
    // Only short-lived emission changes during a flash. Atmospheric
    // extinction attenuates it along the five-kilometre sightline.
    assert_eq!([red, green, blue], [0.0; 3]);
    let height = (6_400.0_f32 - 2_400.0) / (7_800.0 - 2_400.0);
    let column = 1.0 - 0.38 * height * height * (3.0 - 2.0 * height);
    let expected = 0.8 * (-0.00005 * 5_000.0 * column).exp();
    assert!(
        (flash - expected).abs() < 0.001,
        "emission {flash} vs {expected}"
    );
    // The cylinder's closest point is 12.5 km behind the camera.
    assert_eq!((n, enter), (1.0, 0.0));
    assert!((leave - 7_500.0).abs() < 1.0);
    // Looking up sees the anvil and one deck through the clear eye.
    assert_eq!((vertical, start), (2.0, 0.0));
    assert!((end - 1_600.0).abs() < 2.0);
    assert!((base - 2_600.0).abs() < 2.0 && (top - 3_100.0).abs() < 2.0);
    assert!(cell < 0.2 && eye < 0.2);
    assert_eq!((high_cell, high_eye), (1.0, 1.0));
}
