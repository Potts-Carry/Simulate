//! Pipeline and shader-module builders for `gpu.rs`.

mod layouts;

pub(super) use self::layouts::{
    create_backdrop_layout, create_cloud_noise_layout, create_common_layout, create_depth_layout,
    create_dummy_binds, create_rain_map_texture,
};
use self::layouts::{
    create_cockpit_mesh_pipe_layout, create_cockpit_pipe_layout, create_pipe_layout,
};

pub(crate) fn cockpit_shader_source(format: wgpu::TextureFormat, mode: WorldDepthMode) -> String {
    let (use_depth, decl, depth_fn) = depth_preamble(mode, 2);
    format!(
        "const TARGET_ENCODES: bool = {};\nconst USE_DEPTH_TEXTURE: bool = {use_depth};\n{decl}\n{depth_fn}\n\
         {WORLD_COMMON_WGSL}\n{COCKPIT_PRECIP_WGSL}\n{COCKPIT_WINDSHIELD_WGSL}",
        format.is_srgb() || format == wgpu::TextureFormat::Rgba16Float
    )
}

pub(crate) fn cockpit_mesh_shader_source(
    format: wgpu::TextureFormat,
    mode: WorldDepthMode,
) -> String {
    let (use_depth, decl, depth_fn) = depth_preamble(mode, 2);
    format!(
        "const TARGET_ENCODES: bool = {};\nconst USE_DEPTH_TEXTURE: bool = {use_depth};\n{decl}\n{depth_fn}\n\
         {WORLD_COMMON_WGSL}\n{COCKPIT_WINDSHIELD_WGSL}\n{COCKPIT_WINDSHIELD_MESH_WGSL}",
        format.is_srgb() || format == wgpu::TextureFormat::Rgba16Float
    )
}

fn depth_preamble(mode: WorldDepthMode, group: u32) -> (bool, String, &'static str) {
    match mode {
        WorldDepthMode::None => (
            false,
            format!("@group({group}) @binding(0) var depth_tex: texture_depth_2d;"),
            "fn load_scene_depth(pix: vec2<i32>) -> f32 {\n    return 0.0;\n}",
        ),
        WorldDepthMode::SingleSample => (
            true,
            format!("@group({group}) @binding(0) var depth_tex: texture_depth_2d;"),
            "fn load_scene_depth(pix: vec2<i32>) -> f32 {\n    return textureLoad(depth_tex, pix, 0);\n}",
        ),
        WorldDepthMode::MultiSample => (
            true,
            format!("@group({group}) @binding(0) var depth_tex: texture_depth_multisampled_2d;"),
            "fn load_scene_depth(pix: vec2<i32>) -> f32 {\n    let samples = textureNumSamples(depth_tex);\n    var d = 0.0;\n    for (var s = 0u; s < samples; s++) {\n        d = max(d, textureLoad(depth_tex, pix, i32(s)));\n    }\n    return d;\n}",
        ),
    }
}

use super::super::runway_lights::GpuRunwayLight;
use super::{
    COCKPIT_PRECIP_WGSL, COCKPIT_WINDSHIELD_MESH_WGSL, COCKPIT_WINDSHIELD_WGSL, WORLD_CLOUDS_WGSL,
    WORLD_COMMON_WGSL, WORLD_FOG_LIGHTS_WGSL, WORLD_STORMS_WGSL, WorldDepthMode,
};

pub(crate) fn world_shader_source(format: wgpu::TextureFormat, mode: WorldDepthMode) -> String {
    let (use_depth, decl, depth_fn) = depth_preamble(mode, 1);
    let noise_decl = "@group(2) @binding(0) var cloud_shape_tex: texture_3d<f32>;\n\
                      @group(2) @binding(1) var cloud_detail_tex: texture_3d<f32>;\n\
                      @group(2) @binding(2) var cloud_noise_sampler: sampler;";
    format!(
        "const TARGET_ENCODES: bool = {};\nconst USE_DEPTH_TEXTURE: bool = {use_depth};\n\
         {decl}\n{depth_fn}\n{noise_decl}\n\
         {WORLD_COMMON_WGSL}\n{WORLD_CLOUDS_WGSL}\n{WORLD_STORMS_WGSL}\n{WORLD_FOG_LIGHTS_WGSL}",
        format.is_srgb() || format == wgpu::TextureFormat::Rgba16Float
    )
}

pub(super) fn compile_world_modules(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
) -> (wgpu::ShaderModule, wgpu::ShaderModule, wgpu::ShaderModule) {
    (
        compile_wgsl(
            device,
            "weather world no-depth",
            &world_shader_source(format, WorldDepthMode::None),
        ),
        compile_wgsl(
            device,
            "weather world single-depth",
            &world_shader_source(format, WorldDepthMode::SingleSample),
        ),
        compile_wgsl(
            device,
            "weather world msaa-depth",
            &world_shader_source(format, WorldDepthMode::MultiSample),
        ),
    )
}

pub(super) fn compile_cockpit_modules(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
) -> (wgpu::ShaderModule, wgpu::ShaderModule, wgpu::ShaderModule) {
    (
        compile_wgsl(
            device,
            "weather cockpit no-depth",
            &cockpit_shader_source(format, WorldDepthMode::None),
        ),
        compile_wgsl(
            device,
            "weather cockpit single-depth",
            &cockpit_shader_source(format, WorldDepthMode::SingleSample),
        ),
        compile_wgsl(
            device,
            "weather cockpit msaa-depth",
            &cockpit_shader_source(format, WorldDepthMode::MultiSample),
        ),
    )
}

pub(super) fn compile_cockpit_mesh_modules(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
) -> (wgpu::ShaderModule, wgpu::ShaderModule, wgpu::ShaderModule) {
    (
        compile_wgsl(
            device,
            "weather cockpit mesh no-depth",
            &cockpit_mesh_shader_source(format, WorldDepthMode::None),
        ),
        compile_wgsl(
            device,
            "weather cockpit mesh single-depth",
            &cockpit_mesh_shader_source(format, WorldDepthMode::SingleSample),
        ),
        compile_wgsl(
            device,
            "weather cockpit mesh msaa-depth",
            &cockpit_mesh_shader_source(format, WorldDepthMode::MultiSample),
        ),
    )
}

pub(super) fn compile_wgsl(device: &wgpu::Device, label: &str, src: &str) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(src.into()),
    })
}

pub(super) fn bind_texture(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(view),
        }],
    })
}

pub(super) fn bind_texture_pair(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    first: &wgpu::TextureView,
    second: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(first),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(second),
            },
        ],
    })
}

fn alpha_target(format: wgpu::TextureFormat) -> wgpu::ColorTargetState {
    wgpu::ColorTargetState {
        format,
        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    }
}

fn emission_target() -> wgpu::ColorTargetState {
    wgpu::ColorTargetState {
        format: wgpu::TextureFormat::Rgba16Float,
        blend: Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::REPLACE,
        }),
        write_mask: wgpu::ColorWrites::COLOR,
    }
}

pub(super) fn build_pipe(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    (vs_entry, fs_entry): (&str, &str),
    target: wgpu::ColorTargetState,
    buffers: &[Option<wgpu::VertexBufferLayout<'static>>],
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fs_entry),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vs_entry),
            compilation_options: Default::default(),
            buffers,
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fs_entry),
            compilation_options: Default::default(),
            targets: &[Some(target)],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState {
            count: 1,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}

// Only the standalone volume shader uses the three noise bindings in
// group 2. Ground lights sample the already integrated column instead.
fn light_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("runway light transmittance"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 3,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        }],
    })
}

pub(super) fn bind_transmittance(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
    view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("runway light transmittance"),
        layout: &pipeline.get_bind_group_layout(2),
        entries: &[wgpu::BindGroupEntry {
            binding: 3,
            resource: wgpu::BindingResource::TextureView(view),
        }],
    })
}

pub(super) fn clear_transmittance(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
) -> wgpu::BindGroup {
    // R8 has an implicit alpha of one. No upload or shader flag needed.
    let clear = layouts::create_dummy_backdrop(device, wgpu::TextureFormat::R8Unorm);
    bind_transmittance(device, pipeline, &clear.create_view(&Default::default()))
}

pub(super) fn build_world_triplets(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    common_layout: &wgpu::BindGroupLayout,
    depth_single_layout: &wgpu::BindGroupLayout,
    depth_msaa_layout: &wgpu::BindGroupLayout,
    cloud_noise_layout: &wgpu::BindGroupLayout,
) -> ([wgpu::RenderPipeline; 3], [wgpu::RenderPipeline; 3]) {
    let single_pl = create_pipe_layout(
        device,
        "world_single",
        common_layout,
        depth_single_layout,
        cloud_noise_layout,
    );
    let msaa_pl = create_pipe_layout(
        device,
        "world_msaa",
        common_layout,
        depth_msaa_layout,
        cloud_noise_layout,
    );
    let light_tex = light_layout(device);
    let light_layout =
        |depth| create_pipe_layout(device, "ground lights", common_layout, depth, &light_tex);
    let (w0, w1, w2) = compile_world_modules(device, format);
    let mods = [&w0, &w1, &w2];
    let light_bufs = [Some(GpuRunwayLight::vertex_layout())];
    (
        build_pipe_triplet(
            device,
            &single_pl,
            &msaa_pl,
            &mods,
            ("vs_world", "fs_world"),
            alpha_target(format),
            &[],
        ),
        build_pipe_triplet(
            device,
            &light_layout(depth_single_layout),
            &light_layout(depth_msaa_layout),
            &mods,
            ("vs_lights", "fs_lights"),
            emission_target(),
            &light_bufs,
        ),
    )
}

pub(super) fn build_cockpit_triplets(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    common_layout: &wgpu::BindGroupLayout,
    backdrop_layout: &wgpu::BindGroupLayout,
    depth_single_layout: &wgpu::BindGroupLayout,
    depth_msaa_layout: &wgpu::BindGroupLayout,
) -> ([wgpu::RenderPipeline; 3], [wgpu::RenderPipeline; 3]) {
    let single_pl = create_cockpit_pipe_layout(
        device,
        "cockpit_single",
        common_layout,
        backdrop_layout,
        depth_single_layout,
    );
    let msaa_pl = create_cockpit_pipe_layout(
        device,
        "cockpit_msaa",
        common_layout,
        backdrop_layout,
        depth_msaa_layout,
    );
    let (c0, c1, c2) = compile_cockpit_modules(device, format);
    let mods = [&c0, &c1, &c2];
    (
        build_pipe_triplet(
            device,
            &single_pl,
            &msaa_pl,
            &mods,
            ("vs_precip", "fs_precip"),
            alpha_target(format),
            &[],
        ),
        build_pipe_triplet(
            device,
            &single_pl,
            &msaa_pl,
            &mods,
            ("vs_windshield", "fs_windshield"),
            alpha_target(format),
            &[],
        ),
    )
}

pub(super) fn build_cockpit_mesh_triplet(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    common_layout: &wgpu::BindGroupLayout,
    backdrop_layout: &wgpu::BindGroupLayout,
    depth_single_layout: &wgpu::BindGroupLayout,
    depth_msaa_layout: &wgpu::BindGroupLayout,
    usd_draw_layout: &wgpu::BindGroupLayout,
) -> [wgpu::RenderPipeline; 3] {
    let single_pl = create_cockpit_mesh_pipe_layout(
        device,
        "cockpit_mesh_single",
        common_layout,
        backdrop_layout,
        depth_single_layout,
        usd_draw_layout,
    );
    let msaa_pl = create_cockpit_mesh_pipe_layout(
        device,
        "cockpit_mesh_msaa",
        common_layout,
        backdrop_layout,
        depth_msaa_layout,
        usd_draw_layout,
    );
    let (m0, m1, m2) = compile_cockpit_mesh_modules(device, format);
    let entry = ("vs_windshield_mesh", "fs_windshield_mesh");
    let bufs = [Some(crate::usd_pass::vertex::vertex_layout())];
    [
        build_pipe(device, &single_pl, &m0, entry, alpha_target(format), &bufs),
        build_pipe(device, &single_pl, &m1, entry, alpha_target(format), &bufs),
        build_pipe(device, &msaa_pl, &m2, entry, alpha_target(format), &bufs),
    ]
}

fn build_pipe_triplet(
    device: &wgpu::Device,
    single_pl: &wgpu::PipelineLayout,
    msaa_pl: &wgpu::PipelineLayout,
    [none, single, msaa]: &[&wgpu::ShaderModule; 3],
    entry: (&str, &str),
    target: wgpu::ColorTargetState,
    buffers: &[Option<wgpu::VertexBufferLayout<'static>>],
) -> [wgpu::RenderPipeline; 3] {
    [
        build_pipe(device, single_pl, none, entry, target.clone(), buffers),
        build_pipe(device, single_pl, single, entry, target.clone(), buffers),
        build_pipe(device, msaa_pl, msaa, entry, target, buffers),
    ]
}
