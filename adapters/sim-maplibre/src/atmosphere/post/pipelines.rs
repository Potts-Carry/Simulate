//! Pipeline and bind-group-layout builders for unified HDR post-processing and bloom.

use std::num::NonZeroU64;

use super::super::{
    gpu::UNIFORM_BYTES,
    sky_pass::{build_fullscreen_pipe, fullscreen_entry},
};

const POST_COMBINE_SHADER: &str = concat!(
    include_str!("../uniform.wgsl"),
    include_str!("../post_combine.wgsl"),
    include_str!("../cloud_field.wgsl")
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

fn combine_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let tex_2d = |binding, filterable| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("atmo combine"),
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
    let tex_2d = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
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
            tex_2d(1),
            tex_2d(2),
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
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
