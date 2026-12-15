//! GPU 3-cascade directional JONSWAP ocean wave spectrum baker (`256m`, `64m`, `8m` cascades).

use std::{cell::Cell, num::NonZeroU64};

use super::WaterWeatherParams;

use bytemuck::{Pod, Zeroable};

const SPECTRUM_SHADER: &str = include_str!("spectrum.wgsl");
const SPECTRUM_TEX_SIZE: u32 = 128;
pub(super) const CASCADE_SIZES_M: [f32; 3] = [256.0, 64.0, 8.0];
const CASCADE_AMP_SCALES: [f32; 3] = [0.42, 0.24, 0.11];

/// The uploaded uniforms can be newer than the images when a view is skipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SpectrumKey {
    inputs: [u32; 4],
    config_gen: u64,
}

impl SpectrumKey {
    fn new(weather: WaterWeatherParams, elapsed_s: f32, config_gen: u64) -> Self {
        let weather = weather.sanitized();
        let time = if elapsed_s.is_finite() {
            elapsed_s
        } else {
            0.0
        };
        Self {
            inputs: [
                time,
                weather.wind_speed_m_s,
                weather.wind_from_deg.to_radians(),
                weather.chop_scale,
            ]
            .map(f32::to_bits),
            config_gen,
        }
    }
}

#[derive(Default)]
struct Residency {
    desired: Option<SpectrumKey>,
    resident: Cell<Option<SpectrumKey>>,
}

impl Residency {
    fn stage(&mut self, key: SpectrumKey) -> bool {
        self.desired.replace(key) != Some(key)
    }

    fn record(&self, bake: impl FnOnce()) {
        if self.desired != self.resident.get() {
            bake();
            self.resident.set(self.desired);
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SpectrumUniformGpu {
    params: [f32; 4],
    flags: [f32; 4],
}

/// Seamless periodic `128×128 Rgba16Float` 3-cascade JONSWAP wave height/slope/Jacobian maps.
pub(crate) struct WaterSpectrumGpu {
    pub(crate) cascade_textures: [wgpu::Texture; 3],
    pub(crate) cascade_views: [wgpu::TextureView; 3],
    pub(crate) dummy_tex: wgpu::Texture,
    pub(crate) dummy_view: wgpu::TextureView,
    pub(crate) dummy_depth_tex: wgpu::Texture,
    pub(crate) dummy_depth_view: wgpu::TextureView,
    uniform_bufs: [wgpu::Buffer; 3],
    bind_groups: [wgpu::BindGroup; 3],
    pipe: wgpu::RenderPipeline,
    residency: Residency,
}

impl Drop for WaterSpectrumGpu {
    fn drop(&mut self) {
        for tex in &self.cascade_textures {
            tex.destroy();
        }
        self.dummy_tex.destroy();
        self.dummy_depth_tex.destroy();
        for buf in &self.uniform_bufs {
            buf.destroy();
        }
    }
}

impl WaterSpectrumGpu {
    /// Allocates the 3 cascade `Rgba16Float` targets, dummy fallback textures, and baking pipeline.
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let make_cascade = |label: &str| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: SPECTRUM_TEX_SIZE,
                    height: SPECTRUM_TEX_SIZE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let cascade_textures =
            ["water jonswap c0", "water jonswap c1", "water jonswap c2"].map(make_cascade);
        let cascade_views = cascade_textures
            .each_ref()
            .map(|tex| tex.create_view(&Default::default()));

        let dummy_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("water dummy env"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let dummy_view = dummy_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let dummy_depth_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("water dummy depth"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let dummy_depth_view = dummy_depth_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let (layout, pipe) = build_spectrum_pipeline(device);
        let uniform_bufs = ["water spec u0", "water spec u1", "water spec u2"]
            .map(|label| make_spectrum_uniform_buf(device, label));
        let bind_groups = uniform_bufs
            .each_ref()
            .map(|buf| make_spectrum_bg(device, &layout, buf));

        Self {
            cascade_textures,
            cascade_views,
            dummy_tex,
            dummy_view,
            dummy_depth_tex,
            dummy_depth_view,
            uniform_bufs,
            bind_groups,
            pipe,
            residency: Residency::default(),
        }
    }

    /// Stage the desired uniforms without claiming that a pass has run.
    pub(super) fn prepare(
        &mut self,
        queue: &wgpu::Queue,
        weather: WaterWeatherParams,
        elapsed_s: f32,
        config_gen: u64,
    ) {
        let key = SpectrumKey::new(weather, elapsed_s, config_gen);
        if !self.residency.stage(key) {
            return;
        }
        let [elapsed_s, wind_speed_m_s, w_rad, chop_scale] = key.inputs.map(f32::from_bits);
        for (idx, ((buf, &size_m), &amp_scale)) in self
            .uniform_bufs
            .iter()
            .zip(CASCADE_SIZES_M.iter())
            .zip(CASCADE_AMP_SCALES.iter())
            .enumerate()
        {
            let u = SpectrumUniformGpu {
                params: [wind_speed_m_s, w_rad, elapsed_s, size_m],
                flags: [chop_scale, amp_scale, idx as f32, 0.0],
            };
            queue.write_buffer(buf, 0, bytemuck::bytes_of(&u));
        }
    }

    /// Renders all 3 seamless JONSWAP wave cascades (`128×128 Rgba16Float`).
    pub(super) fn record_passes(&self, encoder: &mut wgpu::CommandEncoder) {
        self.residency.record(|| self.bake(encoder));
    }

    fn bake(&self, encoder: &mut wgpu::CommandEncoder) {
        for (view, bg) in self.cascade_views.iter().zip(self.bind_groups.iter()) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("water_jonswap_cascade"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipe);
            pass.set_bind_group(0, bg, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

fn build_spectrum_pipeline(device: &wgpu::Device) -> (wgpu::BindGroupLayout, wgpu::RenderPipeline) {
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("water spectrum"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: NonZeroU64::new(32),
            },
            count: None,
        }],
    });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("water spectrum"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("water spectrum"),
        source: wgpu::ShaderSource::Wgsl(SPECTRUM_SHADER.into()),
    });
    let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("water spectrum"),
        layout: Some(&pl),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba16Float,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });
    (layout, pipe)
}

fn make_spectrum_uniform_buf(device: &wgpu::Device, label: &str) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: 32,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn make_spectrum_bg(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buf: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("water spec bg"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: buf,
                offset: 0,
                size: NonZeroU64::new(32),
            }),
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skipped_eye_does_not_publish_a_bake() {
        let weather = WaterWeatherParams::default();
        let a = SpectrumKey::new(weather, 2.0, 3);
        let b = SpectrumKey::new(weather, 2.0_f32.next_up(), 3);
        let mut cache = Residency::default();
        let count = Cell::new(0_u32);
        let bake = || count.set(count.get().wrapping_add(1));
        cache.record(bake);
        assert!(cache.stage(a));
        assert!(!cache.stage(a));
        assert_eq!(cache.resident.get(), None);
        cache.record(bake);
        cache.record(bake);
        assert_eq!(count.get(), 1);
        assert!(cache.stage(b));
        assert!(cache.stage(a));
        cache.record(bake);
        assert_eq!(count.get(), 1);
        for key in [b, a, SpectrumKey::new(weather, 2.0, 4)] {
            assert!(cache.stage(key));
            cache.record(bake);
        }
        assert_eq!(count.get(), 4);
    }

    #[test]
    fn only_sanitized_spectral_inputs_affect_the_key() {
        let base = WaterWeatherParams::from_metar_surface(9.0, 40.0, 0.1);
        let key = |w| SpectrumKey::new(w, 5.0, 1);
        assert_eq!(
            key(base),
            key(WaterWeatherParams {
                cloud_cover: 0.9,
                turbidity: 0.6,
                wind_from_deg: 400.0,
                ..base
            })
        );
        for w in [
            WaterWeatherParams {
                wind_speed_m_s: 9.0_f32.next_up(),
                ..base
            },
            WaterWeatherParams {
                wind_from_deg: 41.0,
                ..base
            },
            WaterWeatherParams {
                chop_scale: base.chop_scale.next_up(),
                ..base
            },
        ] {
            assert_ne!(key(base), key(w));
        }
    }
}
