//! The display atlas on the GPU: one mipmapped sRGB texture per asset that
//! prints faces, sampled anisotropically so a dial seen edge-on stays sharp.

use maplibre::render::upload_queue::UploadQueue;

use crate::DisplayAtlas;

/// Anisotropic taps for a dial seen at a glancing angle.
const ANISOTROPY: u16 = 8;

/// The atlas bind-group layout, its sampler, and the blank atlas of assets
/// that print nothing.
pub(super) struct DisplayGpu {
    pub(super) layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    pub(super) blank: wgpu::BindGroup,
}

impl DisplayGpu {
    pub(super) fn new(device: &wgpu::Device, queue: &UploadQueue) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("usd display atlas"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("usd display atlas"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: ANISOTROPY,
            ..Default::default()
        });
        let blank_texture = texture(device, queue, 1, 1, &[vec![0, 0, 0, 0]]);
        let blank = group(device, &layout, &sampler, &blank_texture);
        Self {
            layout,
            sampler,
            blank,
        }
    }

    /// Uploads `atlas` with its mip chain and binds it.
    pub(super) fn upload(
        &self,
        device: &wgpu::Device,
        queue: &UploadQueue,
        atlas: &DisplayAtlas,
    ) -> wgpu::BindGroup {
        let (width, height) = atlas.size();
        let texture = texture(device, queue, width, height, atlas.levels());
        group(device, &self.layout, &self.sampler, &texture)
    }
}

fn texture(
    device: &wgpu::Device,
    queue: &UploadQueue,
    width: u32,
    height: u32,
    levels: &[Vec<u8>],
) -> wgpu::Texture {
    let bytes: Vec<u8> = levels.iter().flatten().copied().collect();
    queue.create_texture_with_data(
        device,
        &wgpu::TextureDescriptor {
            label: Some("usd display atlas"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: u32::try_from(levels.len()).unwrap_or(1).max(1),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &bytes,
    )
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    texture: &wgpu::Texture,
) -> wgpu::BindGroup {
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("usd display atlas"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}
