//! Draw the same articulated mesh and surface finish from both sides of a water plane.

use super::{Attachments, PipelineKind, UsdPassGpu};

impl UsdPassGpu {
    /// The mirrored eye has a tight perspective volume and its own depth target.
    pub(crate) fn reflection_pipeline(
        &self,
        device: &wgpu::Device,
        view: &wgpu::BindGroupLayout,
        color: wgpu::TextureFormat,
        depth: wgpu::TextureFormat,
    ) -> wgpu::RenderPipeline {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("reflected aircraft"),
            bind_group_layouts: &[
                Some(&self.layout),
                Some(&self.shadow.receiver_layout),
                Some(&self.textures.layout),
                Some(view),
            ],
            immediate_size: 0,
        });
        build(
            device,
            &layout,
            &self.module,
            PipelineKind::OpaqueDoubleSided,
            Attachments {
                color,
                depth,
                samples: 1,
            },
            true,
        )
    }
}

pub(super) fn build(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    kind: PipelineKind,
    targets: Attachments,
    reflected: bool,
) -> wgpu::RenderPipeline {
    let translucent = kind == PipelineKind::Translucent;
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("usd aircraft"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(if reflected { "vs_reflected" } else { "vs" }),
            compilation_options: Default::default(),
            buffers: &[Some(crate::usd_pass::vertex::vertex_layout())],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(if reflected {
                "fs_reflected"
            } else if translucent {
                "fs_translucent"
            } else {
                "fs_opaque"
            }),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: targets.color,
                blend: translucent.then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: (kind == PipelineKind::Opaque).then_some(wgpu::Face::Back),
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: targets.depth,
            depth_write_enabled: Some(!translucent),
            depth_compare: Some(if reflected {
                wgpu::CompareFunction::Less
            } else {
                wgpu::CompareFunction::GreaterEqual
            }),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: targets.samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}
