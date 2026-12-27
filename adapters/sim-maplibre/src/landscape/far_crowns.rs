//! Draws the blocks of distant forest. The crowns of a block stay on the graphics card, and
//! each eye only writes where the block lies.

use super::{gpu::Pipelines, places::Places, scatter::Drawn};
use glam::DMat3;
use maplibre::render::Renderer;

/// The blocks that one eye sees.
#[derive(Default)]
pub(super) struct Crowns {
    blocks: Vec<(wgpu::Buffer, u32)>,
    places: Places,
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
        for block in drawn {
            self.places.push(basis, block.offset);
            self.blocks.push((block.crowns.clone(), block.count));
        }
        self.places.upload(renderer, layout);
    }

    /// Expects the illumination in group 0.
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, pipelines: &Pipelines) {
        if self.is_empty() {
            return;
        }
        pass.set_pipeline(&pipelines.crowns);
        let mesh = pipelines.distant_mesh();
        for (place, (crowns, count)) in (0_u32..).zip(&self.blocks) {
            self.places.select(pass, place);
            pass.set_vertex_buffer(1, crowns.slice(..));
            mesh.draw(pass, 0, *count);
        }
    }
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
