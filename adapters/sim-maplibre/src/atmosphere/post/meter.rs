//! Eye adaptation: one texel per view holding the exposure its scenery calls for.

use std::num::NonZeroU64;

use super::super::gpu::{SlotAtmosphereTargets, UNIFORM_BYTES};

const METER_SHADER: &str = concat!(
    include_str!("../uniform.wgsl"),
    include_str!("../meter.wgsl")
);

/// Longest gap in simulated time the eye adapts across, seconds. A longer one is a cut.
const CUT_S: f32 = 1.0;
/// Step assumed while the simulated clock stands still, so a paused view still settles.
const PAUSED_S: f32 = 1.0 / 60.0;
/// Time the eye takes to close all but a third of a change in brightness, seconds.
const ADAPT_S: f32 = 1.1;

/// The adapted exposure of one view. It follows simulated time, so a replay repeats it.
pub(crate) struct ExposureMeter {
    texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
    clock: AdaptClock,
}

impl Drop for ExposureMeter {
    fn drop(&mut self) {
        self.texture.destroy();
    }
}

impl ExposureMeter {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atmo exposure"),
            size: wgpu::Extent3d::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        Self {
            texture,
            view,
            clock: AdaptClock::default(),
        }
    }

    /// Share of the way to the metered exposure this frame goes, `1` after a cut.
    pub(crate) fn rate(&mut self, elapsed_s: f32, cut: bool) -> f32 {
        self.clock.rate(elapsed_s, cut)
    }
}

/// Simulated time of the last metered frame.
#[derive(Default)]
struct AdaptClock {
    last_s: Option<f32>,
}

impl AdaptClock {
    fn rate(&mut self, elapsed_s: f32, cut: bool) -> f32 {
        let step_s = self.last_s.map(|last| elapsed_s - last);
        self.last_s = Some(elapsed_s);
        match step_s {
            Some(step_s) if !cut && (0.0..=CUT_S).contains(&step_s) => {
                let step_s = if step_s > 0.0 { step_s } else { PAUSED_S };
                1.0 - (-step_s / ADAPT_S).exp()
            }
            _ => 1.0,
        }
    }
}

/// Pipeline metering a view's HDR scene into its [`ExposureMeter`].
pub(crate) struct MeterPipeline {
    layout: wgpu::BindGroupLayout,
    pipe: wgpu::RenderPipeline,
}

impl MeterPipeline {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("atmo meter"),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("atmo meter"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("atmo meter"),
            source: wgpu::ShaderSource::Wgsl(METER_SHADER.into()),
        });
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("atmo meter"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                // The shader's alpha is the share of the way to go this frame.
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba16Float,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self { layout, pipe }
    }

    fn bind(
        &self,
        device: &wgpu::Device,
        uniform: &wgpu::Buffer,
        hdr_scene: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("atmo meter bg"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: uniform,
                        offset: 0,
                        size: NonZeroU64::new(UNIFORM_BYTES as u64),
                    }),
                },
                super::texture_entry(1, hdr_scene),
            ],
        })
    }

    /// Moves the view's exposure towards the one its scenery calls for.
    pub(super) fn meter(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        target: &SlotAtmosphereTargets,
    ) {
        let bindings = target
            .bindings
            .meter
            .get_or_init(|| self.bind(device, &target.uniform_buffer, &target.hdr_scene_view));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("atmo meter"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.meter.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(0, bindings, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The clock logic alone, without a device.
    fn rates(times: &[(f32, bool)]) -> Vec<f32> {
        let mut clock = AdaptClock::default();
        times
            .iter()
            .map(|&(elapsed_s, cut)| clock.rate(elapsed_s, cut))
            .collect()
    }

    #[test]
    fn a_new_view_and_a_cut_expose_at_once() {
        let r = rates(&[
            (10.0, false),
            (10.1, false),
            (10.2, true),
            (40.0, false),
            (39.0, false),
        ]);
        assert!(matches!(r.as_slice(), [first, second, cut, jump, back]
            if *first == 1.0 && *second < 0.2 && *cut == 1.0 && *jump == 1.0 && *back == 1.0));
    }

    #[test]
    fn adaptation_does_not_depend_on_the_frame_rate() {
        let left = |fps: u16| {
            let mut clock = AdaptClock::default();
            clock.rate(0.0, false);
            (1..=fps).fold(1.0_f32, |left, i| {
                left * (1.0 - clock.rate(f32::from(i) / f32::from(fps), false))
            })
        };
        assert!((left(30) - left(120)).abs() < 1.0e-3);
    }

    #[test]
    fn a_paused_view_still_settles() {
        let mut clock = AdaptClock::default();
        clock.rate(5.0, false);
        let left = (0..480).fold(1.0_f32, |left, _| left * (1.0 - clock.rate(5.0, false)));
        assert!(left < 0.01);
    }

    #[test]
    fn the_meter_shader_validates() -> Result<(), String> {
        crate::tests::validate_shader(METER_SHADER)?;
        Ok(())
    }
}
