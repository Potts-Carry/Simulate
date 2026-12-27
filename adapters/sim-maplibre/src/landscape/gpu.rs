//! One reusable mesh library per device and one instance stream per eye.

use maplibre::render::Renderer;

use super::{
    geometry::{Mesh, Vertex},
    scatter::{Instance, Instances, VISIBLE_GROUPS, View},
};
use crate::atmosphere::gpu::{AtmosphereGpu, UNIFORM_BYTES};

const SOURCE: &str = concat!(
    include_str!("../atmosphere/uniform.wgsl"),
    include_str!("../atmosphere/sunlight.wgsl"),
    include_str!("objects.wgsl")
);

#[derive(Default)]
pub(super) struct Batch {
    pub(super) ground: super::relief::Buffer,
    pub(super) surface: crate::landcover::atlas::Atlas,
    pub(super) crowns: super::far_crowns::Crowns,
    pub(super) quarter: super::streets::Quarter,
    instances: Option<wgpu::Buffer>,
    counts: [u32; VISIBLE_GROUPS],
    shadows: [u32; 4],
    pub(super) active: bool,
}

impl Batch {
    /// Draw nothing until the next frame is prepared.
    pub(super) fn rest(&mut self) {
        self.active = false;
        self.surface.active = false;
    }

    pub(super) fn has_instances(&self) -> bool {
        self.counts.iter().any(|&count| count != 0)
            || !self.crowns.is_empty()
            || !self.quarter.is_empty()
    }

    /// Take up the blocks of distant forest that this eye sees.
    pub(super) fn plant(
        &mut self,
        renderer: &Renderer,
        pipelines: &Pipelines,
        stand: &mut Instances,
        view: Option<&View>,
    ) {
        let Some(view) = view else {
            self.crowns.clear();
            return;
        };
        let upload = |crowns: &[Instance]| {
            renderer.queue.create_buffer_init(
                &renderer.device,
                &wgpu::util::BufferInitDescriptor {
                    label: Some("crowns of distant forest"),
                    contents: bytemuck::cast_slice(crowns),
                    usage: wgpu::BufferUsages::VERTEX,
                },
            )
        };
        self.crowns.upload(
            renderer,
            &pipelines.places,
            view.local,
            stand.woods(view, upload),
        );
    }

    pub(super) fn upload(&mut self, renderer: &Renderer, stand: &Instances) {
        self.counts = stand.visible.each_ref().map(|v| v.len() as u32);
        self.shadows = stand.casters.each_ref().map(|v| v.len() as u32);
        let total: u64 = self
            .counts
            .into_iter()
            .chain(self.shadows)
            .map(u64::from)
            .sum();
        self.active = total > 0
            || !self.ground.is_empty()
            || !self.crowns.is_empty()
            || !self.quarter.is_empty();
        if total == 0 {
            return;
        }
        let len = total * std::mem::size_of::<Instance>() as u64;
        if self.instances.as_ref().is_none_or(|b| b.size() < len) {
            self.instances = Some(renderer.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("visible landscape instances"),
                size: len.next_power_of_two().max(4096),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        let Some(buf) = &self.instances else {
            return;
        };
        let mut offset = 0;
        for list in stand
            .visible
            .iter()
            .chain(&stand.casters)
            .filter(|v| !v.is_empty())
        {
            let bytes = bytemuck::cast_slice(list);
            renderer.queue.write_buffer(buf, offset, bytes);
            offset += bytes.len() as u64;
        }
    }
}

pub(super) struct Model {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

impl Model {
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, first: u32, count: u32) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..self.count, 0, first..first + count);
    }

    fn new(renderer: &Renderer, mesh: Mesh) -> Self {
        let upload = |label, contents: &[u8], usage| {
            renderer.queue.create_buffer_init(
                &renderer.device,
                &wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents,
                    usage,
                },
            )
        };
        Self {
            vertices: upload(
                "landscape vertices",
                bytemuck::cast_slice(&mesh.vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: upload(
                "landscape indices",
                bytemuck::cast_slice(&mesh.indices),
                wgpu::BufferUsages::INDEX,
            ),
            count: mesh.indices.len() as u32,
        }
    }
}

pub(super) struct Pipelines {
    pipeline: wgpu::RenderPipeline,
    distant: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    terrain: wgpu::RenderPipeline,
    pub(super) crowns: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    pub(super) places: wgpu::BindGroupLayout,
    houses: super::houses::Houses,
    models: [Model; VISIBLE_GROUPS],
}

impl Pipelines {
    pub(super) fn new(renderer: &Renderer) -> Self {
        let layout = layout(&renderer.device);
        let places = super::places::layout(&renderer.device);
        let target = Target::of(renderer);
        let houses = super::houses::Houses::new(&renderer.device, [&layout, &places], target);
        let models = [
            Mesh::broadleaf(false),
            Mesh::fir(false),
            Mesh::palm(false),
            Mesh::outcrop(),
            Mesh::broadleaf(true),
            Mesh::fir(true),
            Mesh::palm(true),
            Mesh::distant(),
        ]
        .map(|mesh| Model::new(renderer, mesh));
        let [pipeline, distant, crowns, shadow, terrain] = pipelines(renderer, [&layout, &places]);
        Self {
            pipeline,
            distant,
            shadow,
            terrain,
            crowns,
            layout,
            houses,
            places,
            models,
        }
    }

    pub(super) const fn distant_mesh(&self) -> &Model {
        let [.., model] = &self.models;
        model
    }

    pub(super) fn bind(
        &self,
        device: &wgpu::Device,
        sky: &AtmosphereGpu,
        uniform: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("landscape illumination"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&sky.noise.base_3d_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sky.repeat_sampler),
                },
            ],
        })
    }

    pub(super) fn cast(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        depth: &wgpu::TextureView,
        group: &wgpu::BindGroup,
        batch: &Batch,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("landscape shadows"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            multiview_mask: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        batch.ground.draw(&mut pass, &self.terrain, group);
        if batch.quarter.casts_shadows() {
            pass.set_pipeline(&self.houses.shadow);
            pass.set_bind_group(0, group, &[]);
            batch.quarter.draw(&mut pass, true);
        }
        if let Some(instances) = &batch.instances {
            pass.set_pipeline(&self.shadow);
            pass.set_bind_group(0, group, &[]);
            pass.set_vertex_buffer(1, instances.slice(..));
            self.draw_groups(&mut pass, batch.counts.iter().sum(), &batch.shadows);
        }
    }

    pub(super) fn draw_eye(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        group: &wgpu::BindGroup,
        batch: &Batch,
    ) {
        pass.set_bind_group(0, group, &[]);
        self.draw_trees(pass, batch);
        batch.crowns.draw(pass, self);
        if !batch.quarter.is_empty() {
            pass.set_pipeline(&self.houses.eye);
            batch.quarter.draw(pass, false);
        }
    }

    fn draw_trees(&self, pass: &mut wgpu::RenderPass<'_>, batch: &Batch) {
        let Some(instances) = &batch.instances else {
            return;
        };
        pass.set_vertex_buffer(1, instances.slice(..));
        // Submit solid geometry before any alpha-tested leaves. The last
        // mesh shares the instance stream but has an independent fragment entry.
        let [counts @ .., distant] = &batch.counts;
        if *distant > 0 {
            pass.set_pipeline(&self.distant);
            self.distant_mesh()
                .draw(pass, counts.iter().sum(), *distant);
        }
        pass.set_pipeline(&self.pipeline);
        self.draw_groups(pass, 0, counts);
    }

    fn draw_groups(&self, pass: &mut wgpu::RenderPass<'_>, mut first: u32, counts: &[u32]) {
        for (model, &count) in self.models.iter().zip(counts) {
            if count == 0 {
                continue;
            }
            model.draw(pass, first, count);
            first += count;
        }
    }
}

/// What the scene is drawn into.
#[derive(Clone, Copy)]
pub(super) struct Target {
    pub(super) color: wgpu::TextureFormat,
    pub(super) depth: wgpu::TextureFormat,
    pub(super) samples: u32,
}

impl Target {
    fn of(renderer: &Renderer) -> Self {
        let surface = &renderer.resources.surface;
        let msaa = renderer.settings.msaa;
        Self {
            color: surface.surface_format(),
            depth: renderer.settings.depth_texture_format,
            samples: if surface.is_multisampling_supported(msaa) {
                msaa.samples
            } else {
                1
            },
        }
    }
}

fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tree lighting and foliage"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(UNIFORM_BYTES as u64),
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D3,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

fn pipelines(
    renderer: &Renderer,
    groups: [&wgpu::BindGroupLayout; 2],
) -> [wgpu::RenderPipeline; 5] {
    let device = &renderer.device;
    let Target { color, samples, .. } = Target::of(renderer);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("foliage"),
        source: wgpu::ShaderSource::Wgsl(
            format!(
                "const TARGET_ENCODES: bool = {};\n{SOURCE}",
                color.is_srgb()
            )
            .into(),
        ),
    });
    build_pipelines(renderer, groups, &module, color, samples)
}

fn build_pipelines(
    renderer: &Renderer,
    groups: [&wgpu::BindGroupLayout; 2],
    module: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    samples: u32,
) -> [wgpu::RenderPipeline; 5] {
    let device = &renderer.device;
    let [layout, _] = groups;
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("landscape layouts"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    let mut descriptor = wgpu::RenderPipelineDescriptor {
        label: Some("detailed trees and outcrops"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_tree"),
            compilation_options: Default::default(),
            buffers: &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4,1 => Float32x4],
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![2 => Float32x4,3 => Float32x4],
                }),
            ],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_tree"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: renderer.settings.depth_texture_format,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    };
    let pipeline = device.create_render_pipeline(&descriptor);
    descriptor.label = Some("opaque distant crowns");
    if let Some(fragment) = &mut descriptor.fragment {
        fragment.entry_point = Some("fs_distant");
    }
    let distant = device.create_render_pipeline(&descriptor);
    let crowns = super::far_crowns::pipeline(device, descriptor.clone(), groups, module, format);
    let [shadow, terrain] = depth_pipelines(device, descriptor);
    [pipeline, distant, crowns, shadow, terrain]
}

fn depth_pipelines(
    device: &wgpu::Device,
    mut descriptor: wgpu::RenderPipelineDescriptor<'_>,
) -> [wgpu::RenderPipeline; 2] {
    descriptor.label = Some("tree depth along sun");
    descriptor.vertex.entry_point = Some("vs_shadow");
    descriptor.fragment = None;
    descriptor.multisample.count = 1;
    if let Some(depth) = &mut descriptor.depth_stencil {
        depth.format = crate::atmosphere::sunlight::FORMAT;
    }
    let shadow = device.create_render_pipeline(&descriptor);
    descriptor.label = Some("terrain depth along sun");
    descriptor.primitive.cull_mode = None;
    descriptor.vertex.entry_point = Some("vs_relief");
    descriptor.vertex.buffers = &super::relief::LAYOUT;
    [shadow, device.create_render_pipeline(&descriptor)]
}

#[test]
fn landscape_shader_validates() -> Result<(), String> {
    for encoded in [false, true] {
        let source = format!("const TARGET_ENCODES: bool = {encoded};\n{SOURCE}");
        let (module, info) = crate::tests::validate_shader(&source)?;
        for name in ["fs_distant", "fs_woods"] {
            let (index, far) = module
                .entry_points
                .iter()
                .enumerate()
                .find(|(_, entry)| entry.name == name)
                .ok_or("missing distant crown shader")?;
            assert!(!info.get_entry_point(index).may_kill);
            let samples = far
                .function
                .expressions
                .iter()
                .filter(|(_, expr)| matches!(expr, wgpu::naga::Expression::ImageSample { .. }));
            assert_eq!(samples.count(), 1);
        }
    }
    Ok(())
}
