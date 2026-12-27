//! Bind the same water environment for live and sky-disabled views.
//! The 1×1 fallback tells the shader when an input has no valid history.

use crate::atmosphere::{cumulus, gpu::UNIFORM_BYTES, mountain_shade, sunlight};

pub(in crate::water) struct Samplers {
    repeat: wgpu::Sampler,
    clamp: wgpu::Sampler,
    depth: wgpu::Sampler,
}

impl Samplers {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let repeat = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("water repeat linear"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let clamp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("water clamp linear"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let depth = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("water depth nearest"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        Self {
            repeat,
            clamp,
            depth,
        }
    }
}

// Spray evaluates the bed, cloud, shore and sun fields at its launch site.
fn visibility(binding: u32) -> wgpu::ShaderStages {
    match binding {
        0 | 4 | 7..=9 | 11..=14 | 19..=20 => wgpu::ShaderStages::VERTEX_FRAGMENT,
        _ => wgpu::ShaderStages::FRAGMENT,
    }
}

pub(super) fn env_bind_group_layout(
    device: &wgpu::Device,
    atmo_uniform_bytes: u64,
) -> wgpu::BindGroupLayout {
    use std::num::NonZeroU64;
    let [depth, compare] = sunlight::layout(13, visibility(13));
    let [grown, places] = cumulus::layout(19, visibility(19));
    let tex = |binding, filterable| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: visibility(binding),
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: if binding == 11 {
                wgpu::TextureViewDimension::D3
            } else {
                wgpu::TextureViewDimension::D2
            },
            multisampled: false,
        },
        count: None,
    };
    let samp = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: visibility(binding),
        ty: wgpu::BindingType::Sampler(ty),
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("osm water env"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: visibility(0),
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(atmo_uniform_bytes),
                },
                count: None,
            },
            tex(1, true),
            tex(2, true),
            tex(3, true),
            tex(4, true),
            tex(5, false),
            tex(6, true),
            tex(7, true),
            samp(8, wgpu::SamplerBindingType::Filtering),
            samp(9, wgpu::SamplerBindingType::Filtering),
            samp(10, wgpu::SamplerBindingType::NonFiltering),
            tex(11, true),
            tex(12, true),
            depth,
            compare,
            grown,
            places,
            tex(15, true),
            tex(16, true),
            tex(18, false),
            mountain_shade::layout(21),
            super::super::mirror::uniform_entry(17, wgpu::ShaderStages::FRAGMENT),
        ],
    })
}

pub(in crate::water) struct Environment<'a> {
    pub(in crate::water) uniform: &'a wgpu::Buffer,
    pub(in crate::water) scene: &'a wgpu::TextureView,
    pub(in crate::water) terrain: &'a wgpu::TextureView,
    pub(in crate::water) cabin: &'a wgpu::TextureView,
    pub(in crate::water) sky: &'a wgpu::TextureView,
    pub(in crate::water) weather: &'a wgpu::TextureView,
    pub(in crate::water) noise: &'a wgpu::TextureView,
    pub(in crate::water) cumulus: &'a cumulus::CumulusMap,
    pub(in crate::water) shore: &'a wgpu::TextureView,
    pub(in crate::water) sun: &'a sunlight::SunMap,
    pub(in crate::water) mountains: &'a wgpu::TextureView,
    pub(in crate::water) clouds: &'a wgpu::TextureView,
    pub(in crate::water) mirror: (&'a wgpu::TextureView, &'a wgpu::Buffer),
}

// A slot's waves, shoreline and samplers share the WaterPassGpu lifetime.
// The atmosphere uniform identifies an entire attachment generation. Test
// the other independently replaceable resources by GPU handle identity.
struct Cached {
    uniform: wgpu::Buffer,
    sun: wgpu::TextureView,
    mountains: wgpu::TextureView,
    mirror: (wgpu::TextureView, wgpu::Buffer),
    clouds: wgpu::TextureView,
    cabin: wgpu::TextureView,
    group: wgpu::BindGroup,
}

impl Cached {
    fn matches(&self, env: &Environment<'_>) -> bool {
        &self.uniform == env.uniform
            && self.sun == env.sun.view
            && &self.mountains == env.mountains
            && &self.mirror.0 == env.mirror.0
            && &self.mirror.1 == env.mirror.1
            && &self.clouds == env.clouds
            && &self.cabin == env.cabin
    }
}

#[derive(Default)]
pub(in crate::water) struct Bindings {
    // Two ping-pong directions plus the history-reset texture.
    variants: [std::cell::Cell<Option<Cached>>; 3],
}

impl Bindings {
    pub(in crate::water) fn get(
        &self,
        device: &wgpu::Device,
        gpu: &super::WaterPassGpu,
        env: &Environment<'_>,
        history: Option<usize>,
    ) -> wgpu::BindGroup {
        let [a, b, reset] = &self.variants;
        let entry = match history {
            Some(0) => a,
            Some(_) => b,
            None => reset,
        };
        let saved = entry
            .take()
            .filter(|old| old.matches(env))
            .unwrap_or_else(|| Cached {
                uniform: env.uniform.clone(),
                sun: env.sun.view.clone(),
                mountains: env.mountains.clone(),
                mirror: (env.mirror.0.clone(), env.mirror.1.clone()),
                clouds: env.clouds.clone(),
                cabin: env.cabin.clone(),
                group: env.bind(
                    device,
                    &gpu.env_layout,
                    &gpu.spectrum.cascade_views,
                    &gpu.samplers,
                ),
            });
        let group = saved.group.clone();
        entry.set(Some(saved));
        group
    }
}

impl Environment<'_> {
    pub(in crate::water) fn bind(
        &self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        waves: &[wgpu::TextureView; 3],
        samplers: &Samplers,
    ) -> wgpu::BindGroup {
        let [depth, compare] = self.sun.entries(13);
        let [grown, places] = self.cumulus.entries(19);
        let [swell, waves, ripples] = waves;
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("osm water env bg"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: self.uniform,
                        offset: 0,
                        size: std::num::NonZeroU64::new(UNIFORM_BYTES as u64),
                    }),
                },
                texture(1, swell),
                texture(2, waves),
                texture(3, ripples),
                texture(4, self.scene),
                texture(5, self.terrain),
                texture(6, self.sky),
                texture(7, self.weather),
                sampler(8, &samplers.repeat),
                sampler(9, &samplers.clamp),
                sampler(10, &samplers.depth),
                texture(11, self.noise),
                texture(12, self.shore),
                depth,
                compare,
                grown,
                places,
                texture(15, self.clouds),
                texture(16, self.mirror.0),
                texture(18, self.cabin),
                texture(21, self.mountains),
                wgpu::BindGroupEntry {
                    binding: 17,
                    resource: self.mirror.1.as_entire_binding(),
                },
            ],
        })
    }
}

fn texture(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(view),
    }
}

fn sampler(binding: u32, s: &wgpu::Sampler) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::Sampler(s),
    }
}

/// Complete the fallback bind group on views without an active sky pass.
pub(super) fn empty_cloud_volume(device: &wgpu::Device) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("water fallback cloud volume"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_bindings_survive_ping_pong_and_refresh_changed_resources() -> Result<(), &'static str>
    {
        let host = crate::tests::gpu::validation_gpu()?;
        let device = &host.device;
        let pass = super::super::WaterPassGpu::new(
            device,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureFormat::Depth32Float,
            1,
        );
        let textures = &pass.spectrum;
        let view = &textures.dummy_view;
        let uniform = &pass.dummy_uniform_buf;
        let mut env = Environment {
            uniform,
            scene: view,
            terrain: &textures.dummy_depth_view,
            cabin: &textures.dummy_depth_view,
            sky: view,
            weather: view,
            noise: &empty_cloud_volume(device),
            cumulus: &cumulus::CumulusMap::empty(device),
            shore: &pass.shoreline.view,
            sun: &sunlight::SunMap::empty(device),
            mountains: &mountain_shade::empty(device),
            clouds: view,
            mirror: (view, uniform),
        };
        let cache = Bindings::default();
        let bind = |env: &Environment<'_>, history| cache.get(device, &pass, env, history);
        let empty = bind(&env, None);
        let [a, b, _] = &textures.cascade_views;
        env.clouds = a;
        let first = bind(&env, Some(0));
        env.clouds = b;
        let second = bind(&env, Some(1));
        assert_ne!(first, second);
        env.clouds = view;
        assert_eq!(empty, bind(&env, None));
        env.clouds = a;
        assert_eq!(first, bind(&env, Some(0)));
        env.mirror = (b, uniform);
        let reflected = bind(&env, Some(0));
        assert_ne!(first, reflected);
        let sun = sunlight::SunMap::empty(device);
        env.sun = &sun;
        let shadowed = bind(&env, Some(0));
        assert_ne!(reflected, shadowed);
        let fresh = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: UNIFORM_BYTES as u64,
            usage: wgpu::BufferUsages::UNIFORM,
            mapped_at_creation: false,
        });
        env.uniform = &fresh;
        assert_ne!(shadowed, bind(&env, Some(0)));
        Ok(())
    }

    #[test]
    fn spray_vertex_resources_are_visible_and_both_surface_entries_validate() -> Result<(), String>
    {
        for encoded in [false, true] {
            let source = format!(
                "const TARGET_ENCODES: bool = {encoded};\n{}",
                crate::water::SHADER
            );
            let (module, info) = crate::tests::validate_shader(&source)?;
            for name in ["fs_water", "fs_water_cutout", "fs_spray"] {
                assert!(module.entry_points.iter().any(|ep| ep.name == name));
            }
            let index = module
                .entry_points
                .iter()
                .position(|ep| ep.name == "vs_spray")
                .ok_or("missing spray vertex shader")?;
            let uses = &info.get_entry_point(index).global_uses;
            for ((_, var), usage) in module.global_variables.iter().zip(uses) {
                if let Some(binding) = &var.binding
                    && binding.group == 1
                {
                    assert_eq!(
                        visibility(binding.binding).contains(wgpu::ShaderStages::VERTEX),
                        !usage.is_empty(),
                        "spray binding {}",
                        binding.binding
                    );
                }
            }
        }
        Ok(())
    }
}
