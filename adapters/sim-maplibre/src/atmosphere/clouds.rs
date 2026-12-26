//! Volumetric cloud raymarching and temporal reprojection draw-graph node.

use std::num::NonZeroU64;

use maplibre::{
    render::{
        RenderResources,
        eventually::Eventually::Initialized,
        eye_covering::CurrentViewSlot,
        graph::{Node, RenderContext},
    },
    tcs::world::World,
};

use super::{
    VOLUMETRIC_CLOUDS_PASS,
    field::MarchMode,
    gpu::{AtmosphereGpu, AtmosphereState, SlotAtmosphereTargets, UNIFORM_BYTES},
    sky_pass::{SkyPassState, build_fullscreen_pipe},
};

const CLOUDS_RAYMARCH_SHADER: &str = concat!(
    include_str!("uniform.wgsl"),
    include_str!("clouds_sampling.wgsl"),
    include_str!("clouds_lighting.wgsl"),
    include_str!("clouds_raymarch.wgsl"),
    include_str!("lightning.wgsl"),
    include_str!("cloud_field.wgsl"),
    include_str!("cumulus.wgsl"),
    include_str!("cumulus_detail.wgsl"),
    include_str!("surface.wgsl")
);
const CLOUDS_TEMPORAL_SHADER: &str = concat!(
    include_str!("uniform.wgsl"),
    include_str!("clouds_temporal.wgsl")
);

// Compile this switch as a WGSL constant, like the tone mapper. The
// Metal backend can reject pipeline overrides during constant folding.
pub(super) fn march_shader(mode: MarchMode) -> String {
    let kind = match mode {
        MarchMode::General | MarchMode::Cyclone => -1,
        MarchMode::Stratiform => 0,
        MarchMode::Cumuliform => 1,
    };
    let cyclone = mode == MarchMode::Cyclone;
    format!(
        "const SINGLE_KIND: f32 = {kind}.0;\nconst CYCLONE_ONLY: bool = {cyclone};\n{CLOUDS_RAYMARCH_SHADER}"
    )
}

#[cfg(test)]
mod tests;

pub(crate) struct CloudsPipelines {
    march_layout: wgpu::BindGroupLayout,
    march_pipe: wgpu::RenderPipeline,
    stratus_pipe: wgpu::RenderPipeline,
    cumulus_pipe: wgpu::RenderPipeline,
    cyclone_pipe: wgpu::RenderPipeline,
    temporal_layout: wgpu::BindGroupLayout,
    temporal_pipe: wgpu::RenderPipeline,
}

#[derive(Default)]
pub(crate) struct CloudsPassState {
    pub(crate) pipelines: Option<CloudsPipelines>,
    /// The driver can't compile the shaders. Asking again would only cost time.
    pub(super) refused: bool,
}

pub(crate) fn ensure_pipelines(world: &mut World, device: &wgpu::Device) {
    let Some(state) = world.resources.get_mut::<CloudsPassState>() else {
        return;
    };
    if state.pipelines.is_some() || state.refused {
        return;
    }
    match super::compile::checked(device, || CloudsPipelines::new(device)) {
        Ok(pipelines) => state.pipelines = Some(pipelines),
        Err(error) => {
            tracing::warn!(%error, "the graphics driver refuses the cloud shaders: no clouds");
            state.refused = true;
        }
    }
}

impl CloudsPipelines {
    fn new(device: &wgpu::Device) -> Self {
        let march_layout = march_bind_group_layout(device);
        let march_pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("atmo clouds march"),
            bind_group_layouts: &[Some(&march_layout)],
            immediate_size: 0,
        });
        // Build all variants up front with the same attachments and bindings.
        // A live weather change only switches pipelines on the next draw.
        let march = |label: &str, mode| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(march_shader(mode).into()),
            });
            super::sky_pass::build_fullscreen_targets(
                device,
                label,
                &march_pipe_layout,
                &module,
                [
                    wgpu::TextureFormat::Rgba16Float,
                    super::gpu::CLOUD_DEPTH_FLASH_FORMAT,
                ],
                1,
            )
        };
        let march_pipe = march("atmo clouds march", MarchMode::General);
        let stratus_pipe = march("atmo stratiform deck", MarchMode::Stratiform);
        let cumulus_pipe = march("atmo cumuliform deck", MarchMode::Cumuliform);
        let cyclone_pipe = march("atmo isolated cyclone", MarchMode::Cyclone);

        let temporal_layout = temporal_bind_group_layout(device);
        let temporal_pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("atmo clouds temporal"),
            bind_group_layouts: &[Some(&temporal_layout)],
            immediate_size: 0,
        });
        let temporal_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("atmo clouds temporal"),
            source: wgpu::ShaderSource::Wgsl(CLOUDS_TEMPORAL_SHADER.into()),
        });
        let temporal_pipe = build_fullscreen_pipe(
            device,
            "atmo clouds temporal",
            &temporal_pipe_layout,
            &temporal_mod,
            wgpu::TextureFormat::Rgba16Float,
            1,
        );
        Self {
            march_layout,
            march_pipe,
            stratus_pipe,
            cumulus_pipe,
            cyclone_pipe,
            temporal_layout,
            temporal_pipe,
        }
    }
}

pub(crate) struct VolumetricCloudsNode;

impl Node for VolumetricCloudsNode {
    fn writes_custom_scene_depth(&self) -> bool {
        false
    }

    fn has_active_work(&self, _resources: &RenderResources, world: &World) -> bool {
        let Some(slot) = world.resources.get::<CurrentViewSlot>().and_then(|c| c.0) else {
            return false;
        };
        world
            .resources
            .get::<AtmosphereState>()
            .and_then(|s| s.gpu.as_ref())
            .and_then(|g| g.slots.get(&slot))
            .is_some_and(|t| t.active && t.has_clouds())
    }

    fn run(&self, render_context: &mut RenderContext, state: &RenderResources, world: &World) {
        let Some(slot) = world.resources.get::<CurrentViewSlot>().and_then(|c| c.0) else {
            return;
        };
        let Some(gpu) = world
            .resources
            .get::<AtmosphereState>()
            .and_then(|s| s.gpu.as_ref())
        else {
            return;
        };
        let Some(sky_pipes) = world
            .resources
            .get::<SkyPassState>()
            .and_then(|s| s.pipelines.as_ref())
        else {
            return;
        };
        let Some(pipes) = world
            .resources
            .get::<CloudsPassState>()
            .and_then(|s| s.pipelines.as_ref())
        else {
            return;
        };
        let Some(target) = gpu.slots.get(&slot).filter(|t| t.active) else {
            return;
        };
        if !target.has_clouds() {
            return;
        }
        let Initialized(depth_texture) = &state.depth_texture else {
            return;
        };

        let device = render_context.device;
        let encoder = &mut render_context.command_encoder;
        encode_clouds_passes(
            device,
            encoder,
            depth_texture.texture(),
            sky_pipes,
            pipes,
            gpu,
            target,
        );
    }
}

fn encode_clouds_passes(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    depth_tex: &wgpu::Texture,
    sky_pipes: &super::sky_pass::SkyPassPipelines,
    pipes: &CloudsPipelines,
    gpu: &AtmosphereGpu,
    target: &SlotAtmosphereTargets,
) {
    sky_pipes.resolve_depth(device, encoder, depth_tex, &target.scene_depth_view);

    let march_bg = target
        .bindings
        .march
        .get_or_init(|| create_march_bg(&pipes.march_layout, device, gpu, target));
    run_cloud_pass(
        encoder,
        "atmo_clouds_march",
        match target.march_mode() {
            MarchMode::General => &pipes.march_pipe,
            MarchMode::Stratiform => &pipes.stratus_pipe,
            MarchMode::Cumuliform => &pipes.cumulus_pipe,
            MarchMode::Cyclone => &pipes.cyclone_pipe,
        },
        march_bg,
        [&target.clouds_raw_view, &target.cloud_depth_flash_view],
    );

    let [prev_view, dst_view] = target.cloud_history();
    let temporal_bg = target
        .temporal_binding()
        .get_or_init(|| create_temporal_bg(&pipes.temporal_layout, device, gpu, target, prev_view));
    run_cloud_pass(
        encoder,
        VOLUMETRIC_CLOUDS_PASS,
        &pipes.temporal_pipe,
        temporal_bg,
        [dst_view],
    );
}

fn run_cloud_pass<const N: usize>(
    encoder: &mut wgpu::CommandEncoder,
    label: &str,
    pipe: &wgpu::RenderPipeline,
    bg: &wgpu::BindGroup,
    views: [&wgpu::TextureView; N],
) {
    let attachments = views.map(|view| {
        Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
        })
    });
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &attachments,
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipe);
    pass.set_bind_group(0, bg, &[]);
    pass.draw(0..3, 0..1);
}

fn create_march_bg(
    layout: &wgpu::BindGroupLayout,
    device: &wgpu::Device,
    gpu: &AtmosphereGpu,
    target: &SlotAtmosphereTargets,
) -> wgpu::BindGroup {
    let [cumulus, places] = target.cumulus.map.entries(13);
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("atmo clouds march bg"),
        layout,
        entries: &[
            cumulus,
            places,
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &target.uniform_buffer,
                    offset: 0,
                    size: NonZeroU64::new(UNIFORM_BYTES as u64),
                }),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&target.terrain_depth_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&target.scene_depth_view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(&gpu.luts.transmittance_view),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(&gpu.luts.skyview_view),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::TextureView(&gpu.noise.weather_2d_view),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::TextureView(&gpu.noise.base_3d_view),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::TextureView(&gpu.noise.detail_3d_view),
            },
            wgpu::BindGroupEntry {
                binding: 8,
                resource: wgpu::BindingResource::Sampler(&gpu.clamp_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 9,
                resource: wgpu::BindingResource::Sampler(&gpu.repeat_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 10,
                resource: wgpu::BindingResource::Sampler(&gpu.skyview_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 11,
                resource: wgpu::BindingResource::Sampler(&gpu.depth_sampler),
            },
        ],
    })
}

fn create_temporal_bg(
    layout: &wgpu::BindGroupLayout,
    device: &wgpu::Device,
    gpu: &AtmosphereGpu,
    target: &SlotAtmosphereTargets,
    prev_view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("atmo clouds temporal bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &target.uniform_buffer,
                    offset: 0,
                    size: NonZeroU64::new(UNIFORM_BYTES as u64),
                }),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&target.clouds_raw_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(prev_view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(&target.cloud_depth_flash_view),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(&target.scene_depth_view),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::Sampler(&gpu.clamp_sampler),
            },
        ],
    })
}

fn tex_2d(binding: u32, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn march_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let tex_3d = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D3,
            multisampled: false,
        },
        count: None,
    };
    let samp = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(ty),
        count: None,
    };
    let [cumulus, places] = super::cumulus::layout(13, wgpu::ShaderStages::FRAGMENT);
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("atmo clouds march"),
        entries: &[
            cumulus,
            places,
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
            tex_2d(1, false),
            tex_2d(2, false),
            tex_2d(3, true),
            tex_2d(4, true),
            tex_2d(5, true),
            tex_3d(6),
            tex_3d(7),
            samp(8, wgpu::SamplerBindingType::Filtering),
            samp(9, wgpu::SamplerBindingType::Filtering),
            samp(10, wgpu::SamplerBindingType::Filtering),
            samp(11, wgpu::SamplerBindingType::NonFiltering),
        ],
    })
}

fn temporal_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("atmo clouds temporal"),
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
            wgpu::BindGroupLayoutEntry {
                binding: 5,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}
