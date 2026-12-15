//! GPU pipelines for OSM water depth/stencil cutout and PBR ocean surface passes.

use super::super::triangulate::WaterVertex;

pub(in super::super) struct WaterPipelines {
    pub(in super::super) bridge_stencil: Option<wgpu::RenderPipeline>,
    pub(in super::super) cutout: Option<wgpu::RenderPipeline>,
    pub(in super::super) surface_cutout: Option<wgpu::RenderPipeline>,
    pub(in super::super) surface_esri: wgpu::RenderPipeline,
    pub(in super::super) spray: wgpu::RenderPipeline,
}

fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<WaterVertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 0,
                shader_location: 0,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32,
                offset: 12,
                shader_location: 1,
            },
        ],
    }
}

pub(super) fn build_pipelines(
    device: &wgpu::Device,
    cutout_layout: &wgpu::PipelineLayout,
    surface_layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    depth_format: wgpu::TextureFormat,
    samples: u32,
) -> WaterPipelines {
    let has_stencil = depth_format.has_stencil_aspect();
    let bridge_stencil = has_stencil.then(|| {
        build_bridge_stencil_pipeline(device, cutout_layout, module, depth_format, samples)
    });
    let cutout = has_stencil
        .then(|| build_cutout_pipeline(device, cutout_layout, module, depth_format, samples));
    let surface = |kind| {
        build_surface_pipeline(
            device,
            surface_layout,
            module,
            format,
            depth_format,
            samples,
            kind,
        )
    };
    WaterPipelines {
        bridge_stencil,
        cutout,
        surface_cutout: has_stencil.then(|| surface(Surface::Cutout)),
        surface_esri: surface(Surface::Drape),
        spray: surface(Surface::Spray),
    }
}

fn keep_equal_stencil(read_mask: u32) -> wgpu::StencilState {
    let face = wgpu::StencilFaceState {
        compare: wgpu::CompareFunction::Equal,
        fail_op: wgpu::StencilOperation::Keep,
        depth_fail_op: wgpu::StencilOperation::Keep,
        pass_op: wgpu::StencilOperation::Keep,
    };
    wgpu::StencilState {
        front: face,
        back: face,
        read_mask,
        write_mask: 0x00,
    }
}

fn build_bridge_stencil_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    depth_format: wgpu::TextureFormat,
    samples: u32,
) -> wgpu::RenderPipeline {
    let face = wgpu::StencilFaceState {
        compare: wgpu::CompareFunction::Always,
        fail_op: wgpu::StencilOperation::Keep,
        depth_fail_op: wgpu::StencilOperation::Keep,
        pass_op: wgpu::StencilOperation::Replace,
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("osm water bridge stencil"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_cutout"),
            compilation_options: Default::default(),
            buffers: &[Some(vertex_layout())],
        },
        fragment: None,
        primitive: wgpu::PrimitiveState {
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: Some(wgpu::Face::Back),
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth_format,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState {
                front: face,
                back: face,
                read_mask: 0x00,
                write_mask: 0x02,
            },
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}

fn build_cutout_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    depth_format: wgpu::TextureFormat,
    samples: u32,
) -> wgpu::RenderPipeline {
    let face = wgpu::StencilFaceState {
        compare: wgpu::CompareFunction::Equal,
        fail_op: wgpu::StencilOperation::Keep,
        depth_fail_op: wgpu::StencilOperation::Keep,
        pass_op: wgpu::StencilOperation::Replace,
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("osm water cutout"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_cutout"),
            compilation_options: Default::default(),
            buffers: &[Some(vertex_layout())],
        },
        fragment: None,
        primitive: wgpu::PrimitiveState {
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: Some(wgpu::Face::Back),
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth_format,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState {
                front: face,
                back: face,
                read_mask: 0x02,
                write_mask: 0x01,
            },
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Surface {
    Cutout,
    Drape,
    Spray,
}

fn build_surface_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    depth_format: wgpu::TextureFormat,
    samples: u32,
    kind: Surface,
) -> wgpu::RenderPipeline {
    let spray = kind == Surface::Spray;
    let cutout = kind == Surface::Cutout;
    let label = match kind {
        Surface::Cutout => "osm water surface cutout",
        Surface::Drape => "osm water surface esri",
        Surface::Spray => "coastal spray",
    };
    let vertices = if spray {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<[f32; 4]>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4],
        }
    } else {
        vertex_layout()
    };
    let stencil = if depth_format.has_stencil_aspect() {
        keep_equal_stencil(if cutout { 0x03 } else { 0x02 })
    } else {
        wgpu::StencilState::default()
    };
    let compare = if cutout {
        wgpu::CompareFunction::Always
    } else {
        wgpu::CompareFunction::GreaterEqual
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(if spray { "vs_spray" } else { "vs_water" }),
            compilation_options: Default::default(),
            buffers: &[Some(vertices)],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(match kind {
                Surface::Spray => "fs_spray",
                Surface::Cutout => "fs_water_cutout",
                Surface::Drape => "fs_water",
            }),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: (!cutout).then_some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: (!spray).then_some(wgpu::Face::Back),
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth_format,
            depth_write_enabled: Some(!spray),
            depth_compare: Some(compare),
            stencil,
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}
