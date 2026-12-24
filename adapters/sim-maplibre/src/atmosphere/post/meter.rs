//! Eye adaptation: one texel per view holding the exposure its scenery calls for.

use std::num::NonZeroU64;

use super::super::{
    gpu::{SlotAtmosphereTargets, UNIFORM_BYTES},
    sky_pass::fullscreen_entry,
};

const METER_SHADER: &str = concat!(
    include_str!("../uniform.wgsl"),
    include_str!("../meter.wgsl")
);

const EXPOSURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
/// Longest gap in simulated time the eye adapts across, seconds. A longer one is a cut.
const CUT_S: f32 = 1.0;
/// Step assumed while the simulated clock stands still, so a paused view still settles.
const PAUSED_S: f32 = 1.0 / 60.0;
/// Time the eye takes to close all but a third of a change in brightness, seconds.
const ADAPT_S: f32 = 1.1;

/// The adapted exposure of one view. It follows simulated time, so a replay repeats it.
///
/// Full floats, because a half float is too coarse for the small steps of a fast display.
pub(crate) struct ExposureMeter {
    texture: wgpu::Texture,
    held: wgpu::Texture,
    held_view: wgpu::TextureView,
    pub(crate) view: wgpu::TextureView,
    clock: AdaptClock,
}

impl Drop for ExposureMeter {
    fn drop(&mut self) {
        self.texture.destroy();
        self.held.destroy();
    }
}

impl ExposureMeter {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let texel = |label| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d::default(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: EXPOSURE_FORMAT,
                // Drawn and sampled only, so neither texel can leave the GPU.
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let texture = texel("atmo exposure");
        let held = texel("atmo exposure held");
        let view = texture.create_view(&Default::default());
        let held_view = held.create_view(&Default::default());
        Self {
            texture,
            held,
            held_view,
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
    hold_pipe: wgpu::RenderPipeline,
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
                super::pipelines::texture_layout(1, true),
                super::pipelines::texture_layout(2, false),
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
        let pipe = |label, entry| {
            let formats = [EXPOSURE_FORMAT];
            fullscreen_entry(device, label, &pipeline_layout, &module, formats, 1, entry)
        };
        Self {
            pipe: pipe("atmo meter", "fs_main"),
            hold_pipe: pipe("atmo exposure hold", "fs_hold"),
            layout,
        }
    }

    fn bind(
        &self,
        device: &wgpu::Device,
        uniform: &wgpu::Buffer,
        hdr_scene: &wgpu::TextureView,
        last: &wgpu::TextureView,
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
                super::texture_entry(2, last),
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
        let (meter, scene) = (&target.meter, &target.hdr_scene_view);
        let bind = |last| self.bind(device, &target.uniform_buffer, scene, last);
        let hold = target.bindings.meter_hold.get_or_init(|| bind(&meter.view));
        let main = target.bindings.meter.get_or_init(|| bind(&meter.held_view));
        // Keep the last exposure aside, since a pass cannot read the texel it draws.
        for (pipe, bindings, view) in [
            (&self.hold_pipe, hold, &meter.held_view),
            (&self.pipe, main, &meter.view),
        ] {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("atmo meter"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, bindings, &[]);
            pass.draw(0..3, 0..1);
        }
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
    fn sunlit_cloud_over_a_dark_sea_keeps_its_shape() -> Result<(), Box<dyn std::error::Error>> {
        crate::tests::validate_shader(METER_SHADER)?;
        crate::tests::shader_math::check(
            METER_SHADER,
            r"
            // A dark sea opens the eye until a cloud in the sun stands in the view.
            let sea = -4.0;
            let open = wanted_ev(sea, 0.1, 1.0);
            let cloud = wanted_ev(sea, 1.2, 1.0);
            if (open < 0.5) { return 1u; }
            if (abs(1.2 * exp2(cloud) - HIGHLIGHT) > 0.001) { return 2u; }
            // A sunlit landscape without anything white is exposed as it was.
            if (abs(wanted_ev(DAY_KEY_EV, 0.35, 1.0)) > 0.001) { return 3u; }
            // City lamps do not black out the night around them.
            if (abs(wanted_ev(-8.0, 1.6, 0.0) - 0.45) > 0.001) { return 4u; }
            ",
        )
    }
}
