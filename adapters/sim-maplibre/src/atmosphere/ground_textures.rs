//! Tileable grass, turf and soil, drawn once on the graphics card with Matsynth's shader
//! code and laid over the photograph near the aircraft by `ground_detail.wgsl`.

use super::ConformalFrameStamp;

const BAKE_SHADER: &str = concat!(
    include_str!("ground_textures/matsynth/tools.wgsl"),
    include_str!("ground_textures/matsynth/earth.wgsl"),
    include_str!("ground_textures/bake.wgsl")
);
const SIDE: u32 = 1024;
const MIPS: u32 = SIDE.ilog2() + 1;
/// Closed sward, thin turf and loose soil.
const LAYERS: u32 = 3;
const RAW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const PACKED_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Width of a tile, as in both shaders.
const TILE_M: f64 = 4.0;
/// The larger, turned copy of the pattern repeats after this many tiles as well.
const WRAP_TILES: f64 = 64.0;

/// The finished textures and the sampler for looking along the ground.
pub(crate) struct GroundTextures {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    sampler: wgpu::Sampler,
}

impl Drop for GroundTextures {
    fn drop(&mut self) {
        self.texture.destroy();
    }
}

impl GroundTextures {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let texture = bake(device, queue, wgpu::TextureUsages::empty());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ground tiles"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        Self {
            view: array_view(&texture),
            texture,
            sampler,
        }
    }

    pub(super) fn layout(binding: u32) -> [wgpu::BindGroupLayoutEntry; 2] {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        [
            entry(
                binding,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
            ),
            entry(
                binding.saturating_add(1),
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            ),
        ]
    }

    pub(super) fn entries(&self, binding: u32) -> [wgpu::BindGroupEntry<'_>; 2] {
        [
            wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(&self.view),
            },
            wgpu::BindGroupEntry {
                binding: binding.saturating_add(1),
                resource: wgpu::BindingResource::Sampler(&self.sampler),
            },
        ]
    }
}

/// Draw the textures. The checks add a use, to read them back.
fn bake(device: &wgpu::Device, queue: &wgpu::Queue, more: wgpu::TextureUsages) -> wgpu::Texture {
    let texture = tiles(device, "ground tiles", PACKED_FORMAT, more);
    let raw = tiles(
        device,
        "ground tiles raw",
        RAW_FORMAT,
        wgpu::TextureUsages::empty(),
    );
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("ground tiles"),
    });
    Baker::new(device).record(device, &mut encoder, &raw, &texture);
    queue.submit([encoder.finish()]);
    texture
}

/// Tile coordinate at the eye and tiles per metre east and north. Mercator keeps the pattern
/// square everywhere. Its size is right to a fifth, in steps, so that it lies still.
pub(super) fn grid(stamp: &ConformalFrameStamp) -> [f32; 4] {
    let anchor = stamp.anchor;
    grid_at(
        anchor.lat_deg,
        anchor.lon_deg,
        stamp.render_body.radius_meters,
    )
}

fn grid_at(lat_deg: f64, lon_deg: f64, radius_m: f64) -> [f32; 4] {
    let lat = lat_deg.clamp(-85.0, 85.0).to_radians();
    let shrink = lat.cos();
    let step = ((shrink.log2() * 2.0).round() * 0.5).exp2();
    let tiles_per_unit = radius_m * step / TILE_M;
    let at = |v: f64| (v * tiles_per_unit).rem_euclid(WRAP_TILES) as f32;
    [
        at(lon_deg.to_radians()),
        at(lat.tan().asinh()),
        (step / (shrink * TILE_M)) as f32,
        0.0,
    ]
}

fn tiles(
    device: &wgpu::Device,
    label: &str,
    format: wgpu::TextureFormat,
    more: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: SIDE,
            height: SIDE,
            depth_or_array_layers: LAYERS,
        },
        mip_level_count: MIPS,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | more,
        view_formats: &[],
    })
}

fn array_view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

fn level_view(texture: &wgpu::Texture, layer: u32, mip: u32) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2),
        base_mip_level: mip,
        mip_level_count: Some(1),
        base_array_layer: layer,
        array_layer_count: Some(1),
        ..Default::default()
    })
}

/// The three steps from the procedural ground to the packed textures.
struct Baker {
    raw: wgpu::RenderPipeline,
    half: wgpu::RenderPipeline,
    pack: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
}

impl Baker {
    fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ground tiles"),
            source: wgpu::ShaderSource::Wgsl(BAKE_SHADER.into()),
        });
        let pipeline = |entry, format| bake_pipeline(device, &module, entry, format);
        Self {
            raw: pipeline("fs_raw", RAW_FORMAT),
            half: pipeline("fs_half", RAW_FORMAT),
            pack: pipeline("fs_pack", PACKED_FORMAT),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("ground tiles bake"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
        }
    }

    fn record(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        raw: &wgpu::Texture,
        packed: &wgpu::Texture,
    ) {
        for layer in 0..LAYERS {
            draw(encoder, &self.raw, None, raw, [layer, 0]);
            for mip in 1..MIPS {
                let larger = level_view(raw, layer, mip.saturating_sub(1));
                let inputs = self.bind(device, &self.half, 0, &larger);
                draw(encoder, &self.half, Some(&inputs), raw, [layer, mip]);
            }
        }
        let inputs = self.bind(device, &self.pack, 1, &array_view(raw));
        for layer in 0..LAYERS {
            for mip in 0..MIPS {
                draw(encoder, &self.pack, Some(&inputs), packed, [layer, mip]);
            }
        }
    }

    fn bind(
        &self,
        device: &wgpu::Device,
        pipeline: &wgpu::RenderPipeline,
        binding: u32,
        view: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ground tiles bake"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }
}

fn bake_pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    entry: &str,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ground tiles bake"),
        layout: None,
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn draw(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    inputs: Option<&wgpu::BindGroup>,
    target: &wgpu::Texture,
    [layer, mip]: [u32; 2],
) {
    let view = level_view(target, layer, mip);
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("ground tiles bake"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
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
    pass.set_pipeline(pipeline);
    if let Some(inputs) = inputs {
        pass.set_bind_group(0, inputs, &[]);
    }
    let instance = layer * 16 + mip;
    pass.draw(0..3, instance..instance.saturating_add(1));
}

#[cfg(test)]
mod tests;
