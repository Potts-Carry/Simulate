//! The pipelines that draw buildings into the picture and into the map of the sun.

use super::{gpu::Target, streets};

const SOURCE: &str = concat!(
    include_str!("../atmosphere/uniform.wgsl"),
    include_str!("../atmosphere/sunlight.wgsl"),
    include_str!("towns.wgsl")
);

pub(super) struct Houses {
    pub(super) eye: wgpu::RenderPipeline,
    pub(super) shadow: wgpu::RenderPipeline,
}

fn source(encoded: bool) -> String {
    format!("const TARGET_ENCODES: bool = {encoded};\n{SOURCE}")
}

impl Houses {
    pub(super) fn new(
        device: &wgpu::Device,
        groups: [&wgpu::BindGroupLayout; 2],
        target: Target,
    ) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("buildings"),
            source: wgpu::ShaderSource::Wgsl(source(target.color.is_srgb()).into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("buildings"),
            bind_group_layouts: &groups.map(Some),
            immediate_size: 0,
        });
        let make = |label, entry, fragment, depth, samples| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    buffers: &[Some(streets::LAYOUT)],
                },
                fragment,
                // The map does not promise which way round an outline runs.
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: depth,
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
            })
        };
        let targets = [Some(target.color.into())];
        let paint = wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_house"),
            compilation_options: Default::default(),
            targets: &targets,
        };
        let sun = crate::atmosphere::sunlight::FORMAT;
        Self {
            eye: make(
                "buildings",
                "vs_house",
                Some(paint),
                target.depth,
                target.samples,
            ),
            shadow: make("building shadows", "vs_house_shadow", None, sun, 1),
        }
    }
}

#[test]
fn building_shader_validates() -> Result<(), String> {
    for encoded in [false, true] {
        crate::tests::validate_shader(&source(encoded))?;
    }
    Ok(())
}
