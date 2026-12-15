//! Light-space depth for nearby geometry. One comparison texture feeds
//! land and water. Untouched slots bind a single texel and skip the taps.

pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth16Unorm;

pub(crate) struct SunMap {
    pub(crate) view: wgpu::TextureView,
    sampler: wgpu::Sampler,
}

impl SunMap {
    pub(crate) fn empty(device: &wgpu::Device) -> Self {
        Self::new(device, 1)
    }

    pub(crate) fn local(device: &wgpu::Device) -> Self {
        Self::new(device, 1536)
    }

    fn new(device: &wgpu::Device, side: u32) -> Self {
        let depth = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("local sun visibility"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        Self {
            view: depth.create_view(&wgpu::TextureViewDescriptor::default()),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("filtered solar visibility"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                compare: Some(wgpu::CompareFunction::GreaterEqual),
                ..Default::default()
            }),
        }
    }

    pub(crate) fn entries(&self, binding: u32) -> [wgpu::BindGroupEntry<'_>; 2] {
        [
            wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(&self.view),
            },
            wgpu::BindGroupEntry {
                binding: binding + 1,
                resource: wgpu::BindingResource::Sampler(&self.sampler),
            },
        ]
    }
}

pub(crate) fn layout(
    binding: u32,
    visibility: wgpu::ShaderStages,
) -> [wgpu::BindGroupLayoutEntry; 2] {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        ty,
        visibility,
        count: None,
    };
    [
        entry(
            binding,
            wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
        ),
        entry(
            binding + 1,
            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
        ),
    ]
}
