//! Exercise the flight shader's actual interval and terrain-shadow code on a GPU.

use std::{error::Error, sync::mpsc};

use bytemuck::Zeroable;
use wgpu::util::{DeviceExt, DownloadBuffer, TextureDataOrder};

use super::{CellGpu, CloudFieldGpu, MarchMode};
use crate::atmosphere::{
    clouds::march_shader,
    cumulus::{CumulusMap, CumulusTable, CumulusVolume, Lookout},
    gpu::AtmosphereUniformGpu,
};

type Measurements = [[f32; 4]; 36];

mod coverage;
mod storm;

const PROBE: &str = include_str!("probe/optics.wgsl");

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
            extinction: [0.05, 0.0, 0.0, 0.0],
            cyclone: [0.0, 0.0, 28_000.0, 200_000.0],
            vortex: [14_500.0, 1.0, 1.0, 450.0],
            eye_cloud: [0.75, 450.0, 1_850.0, 0.054],
            cells: [cloud, CellGpu::default()],
            ..CloudFieldGpu::default()
        },
        ..AtmosphereUniformGpu::zeroed()
    }
}

// Repeatable clouds around a viewer at the axes of the test field.
fn grown(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    field: &mut CloudFieldGpu,
) -> (CumulusVolume, CumulusTable) {
    let volume = CumulusVolume::new(device, queue);
    let mut table = CumulusTable::new(device, &volume);
    let axis = |[x, y, z, _]: [f32; 4]| glam::DVec3::new(x.into(), y.into(), z.into());
    let basis = [field.east, field.north, field.up].map(axis);
    let planet_m = 6_371_000.0;
    let [_, _, up] = basis;
    let lookout = Lookout {
        centre: up * planet_m,
        basis,
        planet_m,
    };
    field.cumulus = table.follow(queue, &volume, &lookout, &field.decks);
    (volume, table)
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
    let none = CumulusMap::empty(device);
    let entries: Vec<_> = entries.into_iter().chain(none.entries(13)).collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("storm probe"),
        layout,
        entries: &entries,
    })
}

#[test]
fn exiting_anvil_clear_eye_and_elevated_receivers() -> Result<(), Box<dyn Error>> {
    let source = format!("{}\n{PROBE}", march_shader(MarchMode::General));
    crate::tests::validate_shader(&source)?;
    let Some(gpu) = crate::tests::gpu::try_host_gpu() else {
        return Ok(());
    };
    let (device, queue) = (&gpu.device, &gpu.queue);
    let size = std::mem::size_of::<Measurements>() as u64;
    let bytes = dispatch(device, queue, source, size, 1, |layout, out| {
        inputs(device, queue, layout, out)
    })?;
    check_measurements(bytemuck::pod_read_unaligned(&bytes));
    Ok(())
}

// Both the deterministic ray tests and the statistical coverage check
// run the production shader with a different compute entry point appended.
fn dispatch(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    source: String,
    size: u64,
    groups: u32,
    bind: impl FnOnce(&wgpu::BindGroupLayout, &wgpu::Buffer) -> wgpu::BindGroup,
) -> Result<DownloadBuffer, Box<dyn Error>> {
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
        size,
        mapped_at_creation: false,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
    });
    let group = bind(&pipeline.get_bind_group_layout(0), &out);
    let mut commands = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = commands.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(groups, groups, 1);
    }
    queue.submit([commands.finish()]);
    let (tx, rx) = mpsc::channel();
    DownloadBuffer::read_buffer(device, queue, &out.slice(..), move |result| {
        drop(tx.send(result));
    });
    device.poll(wgpu::PollType::wait_indefinitely())?;
    Ok(rx.recv()??)
}

fn check_optics(
    [fine, medium, coarse, far]: [f32; 4],
    [sample, expected, thin, high]: [f32; 4],
    boundary: [f32; 4],
    [near, tail, end, spread]: [f32; 4],
) {
    assert!(fine > medium && medium > coarse && coarse > far);
    assert_eq!(far, 0.0);
    assert!(high > expected && expected > thin && thin > 0.0);
    assert!((sample - expected).abs() < 1e-6);
    assert!((2.0 * thin - expected).abs() < 1e-6);
    assert_eq!(boundary, [0.0; 4]);
    assert_eq!((near, end), (0.5, 1.0));
    assert!(tail >= 52.0 / 52.1 && tail < end);
    assert!((spread * 52.1 - 1.0).abs() < 1e-5);
}

fn check_sampling(proximity: [f32; 4], diagonals: [f32; 4], quarters: [f32; 4]) {
    let [short, long, short_end, long_end] = proximity;
    assert!((short - long).abs() < 0.05 && (17.0..17.3).contains(&short));
    assert!((short_end - 1.0).abs() < 1e-6 && (long_end - 1.0).abs() < 1e-6);
    // The paired sub-step probes oppose each other on either diagonal.
    // The ray lattice places the second pair a quarter step apart.
    for (phase, expected) in diagonals.into_iter().zip([0.5, 0.5, 0.5, 0.75]) {
        assert!((phase - expected).abs() < 1e-6);
    }
    // Four axial neighbours occupy four different quarters of the
    // same phase circle, even across PCG blocks.
    for (phase, start) in quarters.into_iter().zip([0.125, 0.375, 0.625, 0.875]) {
        assert!((start..start + 0.125).contains(&phase), "{phase:?}");
    }
}

fn check_visibility_and_steps(
    [surface, above, rain, deep]: [f32; 4],
    [slope, difference, start, close]: [f32; 4],
) {
    assert!((surface - 3.912 / 400.0).abs() < 1e-6);
    assert!((0.00005..0.00012).contains(&above));
    assert_eq!((rain, deep), (surface, surface));
    assert!((slope - difference).abs() < 0.001);
    assert!(start > 0.0);
    // The first twelve steps remain anchored near 16i + 1.15i² metres
    // even when a grazing ray reaches the far marching limit.
    assert!((close - (16.0 * 12.0 + 1.15 * 144.0)).abs() < 1.0);
}

fn check_integration(
    [opacity, centroid, clear, error]: [f32; 4],
    [thin, mid, refined, near_centroid]: [f32; 4],
    [resolved, front, full_opacity, blended_opacity]: [f32; 4],
) {
    // The centroid shifts towards the eye before finer structure is resolved.
    assert_eq!((thin, mid), (10.0, 40.0));
    assert!((2785.0..2850.0).contains(&near_centroid));
    // Once all sub-steps contribute, a 130 m interval resolves a
    // narrower footprint than the long grazing step above it.
    assert!((10.0..12.0).contains(&resolved) && (16.0..18.0).contains(&refined));
    assert!((2785.0..near_centroid).contains(&front));
    assert!(full_opacity > 0.95 && blended_opacity > 0.95);
    // The front of an opaque column carries most of the visible radiance.
    assert!(opacity > 0.95 && opacity <= 1.0);
    assert!((2620.0..2830.0).contains(&centroid));
    // The padded coarse hit above the deck has no actual condensate.
    assert_eq!(clear, 0.0);
    assert!(error.abs() < 1e-6);
}

fn check_flash(lightning: [f32; 4]) {
    let [red, green, blue, flash] = lightning;
    // Only short-lived emission changes during a flash. Atmospheric
    // extinction attenuates it along the five-kilometre sightline.
    // Metal can fuse one of the two HDR blends. Allow one float rounding
    // at unit radiance, well below the precision of the history texture.
    assert!(
        [red, green, blue]
            .into_iter()
            .all(|d| d.abs() <= f32::EPSILON)
    );
    let height = (6_400.0_f32 - 2_400.0) / (7_800.0 - 2_400.0);
    let column = 1.0 - 0.38 * height * height * (3.0 - 2.0 * height);
    let clear = 0.8 * (-0.00005 * 5_000.0 * column).exp();
    // The thin cloud in front of the channel takes a little more.
    assert!(
        flash < clear && flash > 0.95 * clear,
        "emission {flash} vs {clear}"
    );
}

fn check_intervals(grazing: [f32; 4], far_wall: [f32; 4], sub_metre: [f32; 4], at_base: [f32; 4]) {
    let [entry, depart, reenter, end] = grazing;
    assert_eq!(entry, 0.0);
    assert!((500.0..530.0).contains(&depart) && (24_000.0..26_000.0).contains(&reenter));
    assert!(reenter < end);
    assert_eq!(far_wall, [0.0, 1.0, reenter, 45_000.0]);
    let [down, up, tangent_in, tangent_out] = sub_metre;
    assert!((down - 0.125).abs() < 1e-5 && (up - 0.125).abs() < 1e-5);
    assert_eq!((tangent_in, tangent_out), (0.0, 0.0));
    let [outward, exit, inward, top_m] = at_base;
    assert!(
        outward >= exit,
        "a downward ray must leave the base immediately"
    );
    assert_eq!(inward, 0.0);
    assert!((top_m - 800.0).abs() < 0.001);
}

fn check_eye_deck(sample: [f32; 4], edge_response: [f32; 4], support: [f32; 4]) {
    let [low, above, outside, shadow] = sample;
    let [rim, sheet, edge, mist] = edge_response;
    let [empty, partial, filled, direct] = support;
    assert_eq!((empty, direct), (0.0, 0.0));
    assert!(filled > 0.95 && (2.0 * partial - filled).abs() < 1e-5);
    assert!(low > 0.0 && shadow > 0.0 && shadow < 0.2);
    assert_eq!((above, outside), (0.0, 0.0));
    assert!(rim > sheet && edge < mist);
}

fn check_eyewall(light: [f32; 4], peaks: [f32; 4], dilution: [f32; 4], bounce: [f32; 4]) {
    let [east, west, contrast, overhead] = light;
    assert!(east < 0.2 && west > 0.99 && contrast > 0.5);
    let [liquid, ice, near, far] = peaks;
    assert!(liquid > 2.0 * ice && ice > 0.0);
    // The low eye deck needs finer samples in flight. In orbit the
    // ordinary layer's peak still sets the lower bound on refinement.
    assert!(near > far && (far - 0.05).abs() < f32::EPSILON);
    // A wisp far from its cloud is thin. A bud on the face of it holds all of its water.
    let [wisp, bud, stratus, glow] = dilution;
    assert!(wisp > 0.0 && wisp < 0.1);
    assert_eq!((bud, stratus), (1.0, 1.0));
    // Looking down, a sunlit canopy has no extra ring of reflected light.
    assert_eq!((overhead, glow), (1.0, 0.0));
    // A change of solar azimuth exchanges the lit and shaded sides.
    let [left, right, flipped_left, flipped_right] = bounce;
    assert!(left > right && right > 0.0);
    assert!((left - flipped_right).abs() < 1e-5 && (right - flipped_left).abs() < 1e-5);
}

fn check_relief([bud, crease, lit_bud, near_edge]: [f32; 4]) {
    // Shaded cloud keeps its shape, because its buds see more of the sky than its creases.
    // Direct light already draws the sunlit side.
    assert!(bud > 1.08 && crease < 0.92, "{bud} {crease}");
    assert!((lit_bud - 1.0).abs() < 1e-4, "{lit_bud}");
    // An evaporating edge spreads less close to the eye, where its vapour is resolved.
    assert!((near_edge - 0.35).abs() < 1e-3, "{near_edge}");
}

fn check_measurements(measured: Measurements) {
    let [
        range,
        layers,
        shadows,
        lightning,
        cylinders,
        fog_error,
        steps,
        sampling,
        sub_metre,
        at_base,
        grazing,
        proximity,
        diagonals,
        far_wall,
        motion,
        erosion,
        extinction,
        boundary,
        grid,
        quarters,
        haze,
        slope,
        integration,
        full_frame,
        footprint,
        eye_deck,
        edge_response,
        resolved,
        phase_masks,
        support,
        sweeps,
        light,
        peaks,
        dilution,
        bounce,
        relief,
    ] = measured;
    check_relief(relief);
    check_eye_deck(eye_deck, edge_response, support);
    check_eyewall(light, peaks, dilution, bounce);
    assert_eq!(full_frame, [0.0, 0.25, 0.5, 0.75]);
    // All four even eighths, once each, on every odd phase.
    assert_eq!(phase_masks, [f32::from(0b0101_0101_u8); 4]);
    assert_eq!(sweeps, [f32::from(u8::MAX); 4]);
    check_integration(integration, footprint, resolved);
    check_visibility_and_steps(haze, slope);
    check_optics(erosion, extinction, boundary, grid);
    check_intervals(grazing, far_wall, sub_metre, at_base);
    let [mixed, wisp, clear, at_eye] = motion;
    assert!((mixed - 359.28).abs() < 0.01);
    assert!((wisp - 300.0).abs() < 0.01);
    assert_eq!((clear, at_eye), (0.0, 80.0));
    check_sampling(proximity, diagonals, quarters);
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
    check_flash(lightning);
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
