//! Pipeline and bind-group-layout builders for unified HDR post-processing and bloom.

use std::num::NonZeroU64;

use super::super::{
    gpu::UNIFORM_BYTES,
    sky_pass::{build_fullscreen_pipe, fullscreen_entry},
};

const POST_COMBINE_SHADER: &str = concat!(
    include_str!("../uniform.wgsl"),
    include_str!("../post_combine.wgsl"),
    include_str!("../lightning.wgsl"),
    include_str!("../cloud_field.wgsl"),
    include_str!("../cumulus.wgsl")
);
const BLOOM_SHADER: &str = include_str!("../bloom.wgsl");
const TONEMAP_SHADER: &str = concat!(
    include_str!("../uniform.wgsl"),
    include_str!("../tonemap.wgsl")
);

pub(crate) struct PostPassPipelines {
    pub(crate) combine_layout: wgpu::BindGroupLayout,
    pub(crate) combine_pipe: wgpu::RenderPipeline,
    pub(super) dial_combine: wgpu::RenderPipeline,
    pub(super) dial_tonemap: wgpu::RenderPipeline,
    pub(crate) bloom_layout: wgpu::BindGroupLayout,
    pub(crate) bloom_prefilter_pipe: wgpu::RenderPipeline,
    pub(crate) bloom_down_pipe: wgpu::RenderPipeline,
    pub(crate) bloom_up_pipe: wgpu::RenderPipeline,
    pub(crate) tonemap_layout: wgpu::BindGroupLayout,
    pub(crate) tonemap_pipe: wgpu::RenderPipeline,
    pub(super) meter: super::meter::MeterPipeline,
}

impl PostPassPipelines {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) -> Self {
        let (combine_layout, combine_pipe, dial_combine) = build_combine(device, format);
        let (bloom_layout, bloom_prefilter_pipe, bloom_down_pipe, bloom_up_pipe) =
            build_bloom(device);
        let (tonemap_layout, tonemap_pipe, dial_tonemap) = build_tonemap(device, format, samples);
        Self {
            combine_layout,
            dial_combine,
            dial_tonemap,
            combine_pipe,
            bloom_layout,
            bloom_prefilter_pipe,
            bloom_down_pipe,
            bloom_up_pipe,
            tonemap_layout,
            tonemap_pipe,
            meter: super::meter::MeterPipeline::new(device),
        }
    }
}

fn build_combine(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
) -> (
    wgpu::BindGroupLayout,
    wgpu::RenderPipeline,
    wgpu::RenderPipeline,
) {
    let layout = combine_bind_group_layout(device);
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("atmo post combine"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let src = format!(
        "const TARGET_ENCODES: bool = {};\n{POST_COMBINE_SHADER}",
        format.is_srgb()
    );
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("atmo post combine"),
        source: wgpu::ShaderSource::Wgsl(src.into()),
    });
    let pipe = build_fullscreen_pipe(
        device,
        "atmo post combine",
        &pl,
        &module,
        wgpu::TextureFormat::Rgba16Float,
        1,
    );
    let dials = fullscreen_entry(
        device,
        "dial combine",
        &pl,
        &module,
        [wgpu::TextureFormat::Rgba16Float],
        1,
        "fs_dials",
    );
    (layout, pipe, dials)
}

fn build_bloom(
    device: &wgpu::Device,
) -> (
    wgpu::BindGroupLayout,
    wgpu::RenderPipeline,
    wgpu::RenderPipeline,
    wgpu::RenderPipeline,
) {
    let layout = bloom_bind_group_layout(device);
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("atmo bloom"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("atmo bloom"),
        source: wgpu::ShaderSource::Wgsl(BLOOM_SHADER.into()),
    });
    (
        layout,
        build_bloom_pipe(device, &pl, &module, "fs_prefilter", false),
        build_bloom_pipe(device, &pl, &module, "fs_downsample", false),
        build_bloom_pipe(device, &pl, &module, "fs_upsample", true),
    )
}

fn build_tonemap(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    samples: u32,
) -> (
    wgpu::BindGroupLayout,
    wgpu::RenderPipeline,
    wgpu::RenderPipeline,
) {
    let layout = tonemap_bind_group_layout(device);
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("atmo tonemap"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let src = format!(
        "const TARGET_ENCODES: bool = {};\n{TONEMAP_SHADER}",
        format.is_srgb()
    );
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("atmo tonemap"),
        source: wgpu::ShaderSource::Wgsl(src.into()),
    });
    let pipe = build_fullscreen_pipe(device, "atmo tonemap", &pl, &module, format, samples);
    let dials = fullscreen_entry(
        device,
        "dial tonemap",
        &pl,
        &module,
        [format],
        1,
        "fs_dials",
    );
    (layout, pipe, dials)
}

fn build_bloom_pipe(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    fs_entry: &str,
    additive: bool,
) -> wgpu::RenderPipeline {
    let blend = additive.then_some(wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent::OVER,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fs_entry),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fs_entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba16Float,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// One 2D float texture read by a fragment shader.
pub(super) fn texture_layout(binding: u32, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn combine_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let tex_2d = texture_layout;
    let [cumulus, places] = super::super::cumulus::layout(13, wgpu::ShaderStages::FRAGMENT);
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("atmo combine"),
        entries: &[
            cumulus,
            places,
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(UNIFORM_BYTES as u64),
                },
                count: None,
            },
            tex_2d(1, true),
            tex_2d(2, true),
            tex_2d(3, false),
            tex_2d(4, false),
            tex_2d(5, true),
            wgpu::BindGroupLayoutEntry {
                binding: 6,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 7,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                count: None,
            },
            tex_2d(8, true),
            tex_2d(9, true),
            wgpu::BindGroupLayoutEntry {
                binding: 10,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D3,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 11,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            tex_2d(12, true),
        ],
    })
}

fn bloom_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("atmo bloom"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

fn tonemap_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("atmo tonemap"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(UNIFORM_BYTES as u64),
                },
                count: None,
            },
            texture_layout(1, true),
            texture_layout(2, true),
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            // Full floats, which not every device can filter.
            texture_layout(4, false),
        ],
    })
}

#[test]
fn combine_validates_for_both_surface_encodings() -> Result<(), String> {
    for encoded in [false, true] {
        let source = format!("const TARGET_ENCODES: bool = {encoded};\n{POST_COMBINE_SHADER}");
        crate::tests::validate_shader(&source)?;
    }
    Ok(())
}

#[test]
fn hidden_horizon_cannot_split_opaque_clouds() -> Result<(), Box<dyn std::error::Error>> {
    crate::tests::shader_math::check(
        POST_COMBINE_SHADER,
        r"
        let shadow = vec4<f32>(0.2, 0.2, 0.2, 0.0);
        let sunlit = vec4<f32>(0.8, 0.8, 0.8, 0.0);
        // The lower two taps acquire ground depth as a tile arrives.
        var sky: CloudFootprint;
        var horizon: CloudFootprint;
        for (var i = 0; i < 2; i++) {
            add_cloud_tap(&sky, sunlit, 0.25, 0.0);
            add_cloud_tap(&sky, shadow, 0.25, 0.0);
            add_cloud_tap(&horizon, sunlit, 0.25, 0.0);
            add_cloud_tap(&horizon, shadow, 0.25, 1.0);
        }
        let reference = resolve_cloud_taps(sky);
        if (abs(reference.r - 0.5) > 1e-5) { return 0u; }
        if (any(abs(resolve_cloud_taps(horizon) - reference) > vec4<f32>(1e-5))) { return 1u; }
        // A narrow foreground occluder has unit transmittance even
        // with a tiny bilinear contribution. Reject it across the edge.
        var wing: CloudFootprint;
        add_cloud_tap(&wing, vec4<f32>(0.0, 0.0, 0.0, 1.0), 0.01, 1.0);
        add_cloud_tap(&wing, sunlit, 0.99, 0.0);
        if (any(abs(resolve_cloud_taps(wing) - sunlit) > vec4<f32>(1e-5))) { return 2u; }
        var mist: CloudFootprint;
        add_cloud_tap(&mist, sunlit, 0.5, 0.0);
        add_cloud_tap(&mist, vec4<f32>(shadow.rgb, 0.09), 0.5, 1.0);
        if (abs(resolve_cloud_taps(mist).r - 0.65) > 1e-5) { return 3u; }
        ",
    )
}

#[test]
fn an_outline_pixel_gives_back_the_colour_of_the_wing() -> Result<(), Box<dyn std::error::Error>> {
    crate::tests::shader_math::check(
        POST_COMBINE_SHADER,
        r"
        let wing = vec3<f32>(0.9, 0.8, 0.1);
        let sea = vec3<f32>(0.1, 0.2, 0.4);
        for (var hits = 1; hits < 4; hits++) {
            let share = f32(hits) / 4.0;
            let found = unmix(mix(sea, wing, share), sea, share);
            if (any(abs(found.near - wing) > vec3<f32>(1e-4))) { return 1u; }
            if (any(abs(found.rest - sea) > vec3<f32>(1e-4))) { return 2u; }
        }
        // A rotor disc darkens the pixel by more than a quarter of it can. None of that
        // may get lost, or the rotor would vanish wherever an arm crosses it.
        let tinted = vec3<f32>(0.4);
        let found = unmix(tinted, vec3<f32>(0.9), 0.25);
        if (any(found.near < vec3<f32>(0.0))) { return 3u; }
        if (any(abs(mix(found.rest, found.near, 0.25) - tinted) > vec3<f32>(1e-4))) { return 4u; }
        ",
    )
}

#[test]
fn aircraft_skin_has_no_line_where_the_cabin_ends() -> Result<(), Box<dyn std::error::Error>> {
    crate::tests::shader_math::check(
        POST_COMBINE_SHADER,
        r"
        if (cabin_share(1.0, 1.0) < 1.0 || cabin_share(20.0, 1.0) > 0.0) { return 1u; }
        // The ray march holds no cloud for a surface closer than this.
        if (cloud_share(6.0) > 0.0 || cloud_share(20.0) < 1.0) { return 2u; }
        for (var i = 0; i < 200; i++) {
            let near = 0.1 * f32(i);
            // No skin is part of a cabin that the camera looks at from outside.
            if (cabin_share(near, 0.0) > 0.0) { return 3u; }
            let cabin = cabin_share(near, 1.0) - cabin_share(near + 0.1, 1.0);
            let cloud = cloud_share(near + 0.1) - cloud_share(near);
            if (abs(cabin) > 0.03 || abs(cloud) > 0.03) { return 4u; }
        }
        ",
    )
}

#[test]
fn a_shadow_on_bright_ground_has_no_bright_rim() -> Result<(), Box<dyn std::error::Error>> {
    crate::tests::shader_math::check(
        POST_COMBINE_SHADER,
        r"
        var grounds = array<vec3<f32>, 3>(
            vec3<f32>(0.9, 0.88, 0.84), vec3<f32>(1.6, 1.5, 1.4), vec3<f32>(0.4, 0.35, 0.3),
        );
        for (var g = 0; g < 3; g++) {
            let ground = grounds[g];
            let blit = min(ground / (1.0 + max(ground - 0.85, vec3<f32>(0.0)) * 0.45), vec3<f32>(1.0));
            // From the open ground through the penumbra into the shadow.
            for (var i = 0; i <= 20; i++) {
                let shade = 1.0 - 0.035 * f32(i);
                let seen = ground_light(blit * shade, ground, false);
                if (any(abs(seen - ground * shade) > vec3<f32>(2e-3))) { return 1u; }
            }
        }
        // Paint of another colour is not a shadow, and neither is an aircraft in front.
        let red = vec3<f32>(0.5, 0.05, 0.05);
        if (any(abs(ground_light(red, grounds[1], false) - red) > vec3<f32>(1e-4))) { return 2u; }
        let grey = vec3<f32>(0.5);
        if (any(abs(ground_light(grey, vec3<f32>(1.6), true) - grey) > vec3<f32>(1e-4))) { return 3u; }
        ",
    )
}

#[test]
fn bloom_uses_only_the_source_and_sampler() -> Result<(), String> {
    let (shader, _) = crate::tests::validate_shader(BLOOM_SHADER)?;
    assert_eq!(
        shader
            .global_variables
            .iter()
            .filter(|(_, var)| var.binding.is_some())
            .count(),
        2
    );
    Ok(())
}
