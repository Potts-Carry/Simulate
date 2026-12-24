//! Draw the same articulated mesh and surface finish from both sides of a water plane.

use super::{Attachments, PipelineKind, UsdPassGpu, shader_source};
use crate::usd_pass::PackedDraw;

/// Parts whose origin lies further from the eye than this are seen from outside.
const OUTSIDE_M: f32 = 7.0;

impl PipelineKind {
    /// The variant that `draw` needs.
    pub(super) fn of(draw: &PackedDraw) -> Self {
        let outside = draw.uniform.enu_from_part.w_axis.truncate().length() > OUTSIDE_M;
        match (draw.translucent, draw.double_sided, outside) {
            (true, _, _) => Self::Translucent,
            (false, false, false) => Self::Opaque,
            (false, true, false) => Self::OpaqueDoubleSided,
            (false, false, true) => Self::Fine,
            (false, true, true) => Self::FineDoubleSided,
        }
    }
}

/// Pipelines that shade every sample of a pixel. From a chase plane the stamped ribs and
/// panel steps of a skin are smaller than a pixel. One shade per pixel picks one of them at
/// random, which sprinkles the wing with dots that flicker as it moves.
pub(super) struct Fine {
    pub(super) single: wgpu::RenderPipeline,
    pub(super) double: wgpu::RenderPipeline,
}

impl Fine {
    /// `None` where a pixel has one sample, or in a browser, which may not support this.
    pub(super) fn new(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        targets: Attachments,
    ) -> Option<Self> {
        if targets.samples < 2 || cfg!(target_arch = "wasm32") {
            return None;
        }
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("usd aircraft per sample"),
            source: wgpu::ShaderSource::Wgsl(per_sample(&shader_source(targets.color)).into()),
        });
        let kind = |kind| build(device, layout, &module, kind, targets, false);
        Some(Self {
            single: kind(PipelineKind::Opaque),
            double: kind(PipelineKind::OpaqueDoubleSided),
        })
    }
}

/// The same shader with its varyings taken at each sample, which makes it run once for each.
fn per_sample(source: &str) -> String {
    let mut varyings = false;
    let mut out = String::with_capacity(source.len());
    for line in source.lines() {
        varyings = (varyings && !line.starts_with('}')) || line.starts_with("struct VertexOut");
        let at = line
            .find(')')
            .filter(|_| varyings && line.trim_start().starts_with("@location("));
        match at.and_then(|end| line.split_at_checked(end.saturating_add(1))) {
            Some((place, rest)) => {
                out.push_str(place);
                out.push_str(" @interpolate(perspective, sample)");
                out.push_str(rest);
            }
            None => out.push_str(line),
        }
        out.push('\n');
    }
    out
}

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

#[cfg(test)]
mod tests;
