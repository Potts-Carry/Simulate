//! A short, independent draw of the physical instruments in the retained eye.
//! Only the opaque panel, controls and dial stacks need a new depth test.
//! The previous aircraft shadow and sky still describe this frozen view.

use super::{Attachments, DRAW_STRIDE, PipelineKind, SlotGpu, UsdPassGpu};
use crate::{PartRole, UsdAircraftAsset, usd_pass::PackedDraw};

pub(crate) struct DialLayer {
    size: [u32; 2],
    color: wgpu::TextureView,
    msaa: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
    mask: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bindings: wgpu::BindGroup,
}

impl DialLayer {
    pub(crate) fn for_slot<'a>(
        layer: &'a mut Option<Self>,
        device: &wgpu::Device,
        gpu: &UsdPassGpu,
        size: [u32; 2],
        count: usize,
    ) -> &'a Self {
        let bytes = (count as u64).saturating_mul(DRAW_STRIDE);
        if layer
            .as_ref()
            .is_some_and(|s| s.size != size || s.uniforms.size() < bytes)
        {
            *layer = None;
        }
        layer.get_or_insert_with(|| {
            let Attachments {
                color,
                depth,
                samples,
            } = gpu.attachments;
            let view = |label, format, sample_count, sampled| {
                let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
                if sampled {
                    usage |= wgpu::TextureUsages::TEXTURE_BINDING;
                }
                let [width, height] = size;
                device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some(label),
                        size: wgpu::Extent3d {
                            width,
                            height,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage,
                        view_formats: &[],
                    })
                    .create_view(&Default::default())
            };
            let (uniforms, bindings) =
                gpu.uniform_binding(device, bytes.max(DRAW_STRIDE).next_power_of_two());
            Self {
                size,
                color: view("dial faces", color, 1, true),
                msaa: (samples > 1).then(|| view("dial MSAA", color, samples, false)),
                depth: view("dial depth", depth, samples, false),
                mask: mask_pipeline(device, gpu),
                uniforms,
                bindings,
            }
        })
    }

    pub(crate) fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        queue: &wgpu::Queue,
        gpu: &UsdPassGpu,
        slot: &SlotGpu,
        asset: &UsdAircraftAsset,
        draws: &[PackedDraw],
    ) -> Option<(&wgpu::TextureView, [u32; 4])> {
        let mut coverage = super::bounds::Coverage::empty();
        let mut bytes = Vec::with_capacity(draws.len());
        let mut commands = Vec::with_capacity(draws.len());
        for draw in draws {
            let part = asset.parts().get(draw.part_index)?;
            let pipeline = match part.role {
                PartRole::CabinGlass if !draw.exterior_windshield => &gpu.translucent,
                PartRole::CabinInterior | PartRole::CockpitControl if !draw.translucent => {
                    &self.mask
                }
                role if role.is_cabin() && !draw.translucent => {
                    gpu.pipeline(if draw.double_sided {
                        PipelineKind::OpaqueDoubleSided
                    } else {
                        PipelineKind::Opaque
                    })
                }
                _ => continue,
            };
            let mesh = gpu
                .meshes
                .get(&draw.asset)?
                .get(draw.part_index)?
                .as_ref()?;
            let offset = u32::try_from(bytes.len() as u64 * DRAW_STRIDE).ok()?;
            if pipeline != &self.mask && !draw.translucent {
                coverage.include(&mesh.bounds, draw.uniform.clip_from_part);
            }
            bytes.push(draw.uniform.to_le_bytes());
            commands.push((pipeline, mesh, offset));
        }
        let first = draws.first()?;
        let Some(rect @ [x, y, w, h]) = coverage.pixels(self.size) else {
            return Some((&self.color, [0; 4]));
        };
        queue.write_buffer(&self.uniforms, 0, bytes.as_flattened());
        let mut pass = self.begin(encoder);
        pass.set_scissor_rect(x, y, w, h);
        let mut bound = None;
        for (pipeline, mesh, offset) in commands {
            if bound != Some(pipeline) {
                pass.set_pipeline(pipeline);
                if pipeline != &self.mask {
                    pass.set_bind_group(1, &slot.shadow.receiver_group, &[]);
                    pass.set_bind_group(2, gpu.textures(first.asset), &[]);
                }
                bound = Some(pipeline);
            }
            pass.set_bind_group(0, &self.bindings, &[offset]);
            pass.set_vertex_buffer(0, mesh.vertices.slice(..));
            pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.count, 0, 0..1);
        }
        Some((&self.color, rect))
    }

    fn begin<'e>(&self, encoder: &'e mut wgpu::CommandEncoder) -> wgpu::RenderPass<'e> {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("refresh cockpit dials"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: self.msaa.as_ref().unwrap_or(&self.color),
                depth_slice: None,
                resolve_target: self.msaa.as_ref().map(|_| &self.color),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: if self.msaa.is_some() {
                        wgpu::StoreOp::Discard
                    } else {
                        wgpu::StoreOp::Store
                    },
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        })
    }
}

// The same vertices and depth convention keep the original bezels and
// yokes in front of the moving needles, including under head rotation.
fn mask_pipeline(device: &wgpu::Device, gpu: &UsdPassGpu) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("dial occluders"),
        bind_group_layouts: &[Some(&gpu.layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("dial occluders"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &gpu.module,
            entry_point: Some("vs_cabin"),
            buffers: &[Some(crate::usd_pass::vertex::vertex_layout())],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &gpu.module,
            entry_point: Some("fs_occlude_dials"),
            targets: &[Some(wgpu::ColorTargetState {
                format: gpu.attachments.color,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: gpu.attachments.depth,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: gpu.attachments.samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}
