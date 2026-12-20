//! Shader pipelines, uniform layout, and bind group builders for [`FlockPass`].

use bytemuck::{Pod, Zeroable};

use super::geometry::FlockVertex;
use super::{FlockInstance, FlockTrailVertex};
use crate::RenderError;
use crate::gpu::DEPTH_FORMAT;

/// Shared 16-byte-aligned uniform block consumed by backdrop, body, and trail shaders.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(super) struct FlockUniforms {
    pub view_proj: [[f32; 4]; 4],
    /// `[right.x, right.y, right.z, tan_half_fov_y]`
    pub cam_right: [f32; 4],
    /// `[up.x, up.y, up.z, aspect]`
    pub cam_up: [f32; 4],
    /// `[fwd.x, fwd.y, fwd.z, time_s]`
    pub cam_forward: [f32; 4],
    /// `[sun.x, sun.y, sun.z, fog_density]`
    pub sun_dir: [f32; 4],
    /// `[fog_r, fog_g, fog_b, backdrop_mode]`
    pub fog_color: [f32; 4],
    /// `[body_kind, flap_amp, rim_strength, exposure]`
    pub style_params: [f32; 4],
    /// `[amb_r, amb_g, amb_b, sun_intensity]`
    pub ambient_color: [f32; 4],
}

pub(super) const BODY_VERTEX_ATTRS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
    0 => Float32x3,
    1 => Float32x3,
    2 => Float32x3,
];

pub(super) const INSTANCE_ATTRS: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    3 => Float32x4,
    4 => Float32x4,
    5 => Float32x4,
    6 => Float32x4,
];

pub(super) const TRAIL_VERTEX_ATTRS: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![
    0 => Float32x3,
    1 => Float32x4,
];

pub(super) fn create_uniform_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("flock uniforms"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

pub(super) struct FlockPipelines {
    pub backdrop: wgpu::RenderPipeline,
    pub body: wgpu::RenderPipeline,
    pub trail: wgpu::RenderPipeline,
}

impl FlockPipelines {
    pub(super) async fn build(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        color_format: wgpu::TextureFormat,
        sample_count: u32,
    ) -> Result<Self, RenderError> {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("flock pipeline layout"),
            bind_group_layouts: &[Some(layout)],
            ..Default::default()
        });
        let backdrop = create_backdrop_pipeline(device, &pipe_layout, color_format, sample_count);
        let body = create_body_pipeline(device, &pipe_layout, color_format, sample_count);
        let trail = create_trail_pipeline(device, &pipe_layout, color_format, sample_count);
        if let Some(err) = scope.pop().await {
            return Err(RenderError::PipelineValidation(err));
        }
        Ok(Self {
            backdrop,
            body,
            trail,
        })
    }
}

fn create_backdrop_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    color_format: wgpu::TextureFormat,
    sample_count: u32,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::include_wgsl!("../shaders/flock_backdrop.wgsl"));
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("flock backdrop"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_backdrop"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_backdrop"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: color_format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: msaa_state(sample_count),
        multiview_mask: None,
        cache: None,
    })
}

fn create_body_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    color_format: wgpu::TextureFormat,
    sample_count: u32,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::include_wgsl!("../shaders/flock_body.wgsl"));
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("flock instanced body"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_flock"),
            compilation_options: Default::default(),
            buffers: &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<FlockVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &BODY_VERTEX_ATTRS,
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<FlockInstance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &INSTANCE_ATTRS,
                }),
            ],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_flock"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: color_format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        // Two-sided wings never disappear edge-on during banking shimmer waves.
        primitive: wgpu::PrimitiveState {
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: msaa_state(sample_count),
        multiview_mask: None,
        cache: None,
    })
}

fn create_trail_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    color_format: wgpu::TextureFormat,
    sample_count: u32,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::include_wgsl!("../shaders/flock_trail.wgsl"));
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("flock predator trail"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_trail"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<FlockTrailVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &TRAIL_VERTEX_ATTRS,
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_trail"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: color_format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: msaa_state(sample_count),
        multiview_mask: None,
        cache: None,
    })
}

const fn msaa_state(sample_count: u32) -> wgpu::MultisampleState {
    wgpu::MultisampleState {
        count: sample_count,
        mask: !0,
        alpha_to_coverage_enabled: false,
    }
}

pub(super) fn build_uniforms(
    params: &super::FlockFrameParams,
    aspect: f32,
    body_kind: super::FlockBodyKind,
    flap_amp: f32,
) -> FlockUniforms {
    let basis = super::build_camera_basis(params, aspect);
    let sun = if params.sun_dir.length_squared() > 1e-8 {
        params.sun_dir.normalize()
    } else {
        glam::Vec3::new(0.4, 0.25, -0.88).normalize()
    };
    let (default_fog, default_amb) = match params.backdrop {
        super::FlockBackdropMode::AvianDuskSky => ([0.26, 0.15, 0.23], [0.16, 0.11, 0.20]),
        super::FlockBackdropMode::PelagicOcean => ([0.015, 0.13, 0.22], [0.05, 0.24, 0.34]),
        super::FlockBackdropMode::CleanLab => ([0.018, 0.028, 0.052], [0.10, 0.14, 0.22]),
    };
    let [fr, fg, fb] = params.fog_color.unwrap_or(default_fog);
    let [ar, ag, ab] = params.ambient_color.unwrap_or(default_amb);
    FlockUniforms {
        view_proj: basis.view_proj.to_cols_array_2d(),
        cam_right: [
            basis.right.x,
            basis.right.y,
            basis.right.z,
            basis.tan_half_fov_y,
        ],
        cam_up: [basis.up.x, basis.up.y, basis.up.z, basis.aspect],
        cam_forward: [
            basis.forward.x,
            basis.forward.y,
            basis.forward.z,
            params.time_s,
        ],
        sun_dir: [sun.x, sun.y, sun.z, params.fog_density.max(0.0)],
        fog_color: [fr, fg, fb, params.backdrop.shader_id()],
        style_params: [
            body_kind.shader_id(),
            flap_amp,
            params.rim_strength,
            params.exposure.max(0.05),
        ],
        ambient_color: [ar, ag, ab, params.sun_intensity.max(0.0)],
    }
}
