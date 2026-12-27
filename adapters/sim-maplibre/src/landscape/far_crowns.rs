//! Draws the blocks of distant forest. The crowns of a block stay on the graphics card, and
//! each eye only writes where the block lies.

use super::{gpu::Pipelines, scatter::Drawn};
use glam::DMat3;
use maplibre::render::Renderer;

/// Room for one block's place. Every adapter accepts offsets of this size.
const STRIDE: u64 = 256;
type Place = [[f32; 4]; 4];

/// The blocks that one eye sees.
#[derive(Default)]
pub(super) struct Crowns {
    blocks: Vec<(wgpu::Buffer, u32)>,
    places: Vec<u8>,
    uniform: Option<(wgpu::Buffer, wgpu::BindGroup)>,
}

impl Crowns {
    pub(super) fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    pub(super) fn clear(&mut self) {
        self.blocks.clear();
        self.places.clear();
    }

    pub(super) fn upload<'a>(
        &mut self,
        renderer: &Renderer,
        layout: &wgpu::BindGroupLayout,
        basis: DMat3,
        drawn: impl Iterator<Item = Drawn<'a>>,
    ) {
        self.clear();
        let [x, y, z] = [basis.x_axis, basis.y_axis, basis.z_axis].map(|v| v.as_vec3().extend(0.0));
        for block in drawn {
            let place: Place = [x, y, z, block.offset.extend(1.0)].map(|v| v.to_array());
            self.places.extend_from_slice(bytemuck::bytes_of(&place));
            self.blocks.push((block.crowns.clone(), block.count));
            self.places.resize(self.blocks.len() * STRIDE as usize, 0);
        }
        if self.is_empty() {
            return;
        }
        let len = self.places.len() as u64;
        if self.uniform.as_ref().is_none_or(|(b, _)| b.size() < len) {
            let buffer = renderer.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("places of distant forest"),
                size: len.next_power_of_two(),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = bind(&renderer.device, layout, &buffer);
            self.uniform = Some((buffer, group));
        }
        if let Some((buffer, _)) = &self.uniform {
            renderer.queue.write_buffer(buffer, 0, &self.places);
        }
    }

    /// Expects the illumination in group 0.
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, pipelines: &Pipelines) {
        let Some((_, group)) = self.uniform.as_ref().filter(|_| !self.is_empty()) else {
            return;
        };
        pass.set_pipeline(&pipelines.crowns);
        let mesh = pipelines.distant_mesh();
        for (place, (crowns, count)) in (0_u32..).zip(&self.blocks) {
            pass.set_bind_group(1, group, &[place * STRIDE as u32]);
            pass.set_vertex_buffer(1, crowns.slice(..));
            mesh.draw(pass, 0, *count);
        }
    }
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("place of distant forest"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer,
                offset: 0,
                size: std::num::NonZeroU64::new(size_of::<Place>() as u64),
            }),
        }],
    })
}

pub(super) fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("place of distant forest"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: std::num::NonZeroU64::new(size_of::<Place>() as u64),
            },
            count: None,
        }],
    })
}

/// The pipeline of the single distant trees, with a place for each block. Crowns blend into
/// the photograph of the forest below them, more so with distance.
pub(super) fn pipeline(
    device: &wgpu::Device,
    template: wgpu::RenderPipelineDescriptor<'_>,
    groups: [&wgpu::BindGroupLayout; 2],
    module: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("distant forest"),
        bind_group_layouts: &groups.map(Some),
        immediate_size: 0,
    });
    let targets = [Some(wgpu::ColorTargetState {
        format,
        blend: Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            // The atmosphere reads zero here as ground that trees cover.
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::Zero,
                operation: wgpu::BlendOperation::Add,
            },
        }),
        write_mask: wgpu::ColorWrites::ALL,
    })];
    let mut descriptor = template;
    descriptor.label = Some("distant forest");
    descriptor.layout = Some(&layout);
    descriptor.vertex.entry_point = Some("vs_woods");
    descriptor.fragment = Some(wgpu::FragmentState {
        module,
        entry_point: Some("fs_woods"),
        compilation_options: Default::default(),
        targets: &targets,
    });
    device.create_render_pipeline(&descriptor)
}
