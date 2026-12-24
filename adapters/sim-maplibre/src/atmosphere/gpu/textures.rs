//! Attachments of one view and the chain of smaller copies for bloom.

pub(super) const BLOOM_LEVELS: usize = 5;

pub(super) fn make_tex_view(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 2],
    format: wgpu::TextureFormat,
) -> (wgpu::Texture, wgpu::TextureView) {
    let tex = make_2d_tex(device, label, size, format);
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    (tex, view)
}

pub(super) fn make_bloom_chain(
    device: &wgpu::Device,
    half_px: [u32; 2],
) -> (
    [wgpu::Texture; BLOOM_LEVELS],
    [wgpu::TextureView; BLOOM_LEVELS],
) {
    let [mut bw, mut bh] = half_px;
    let mut sizes = [[1_u32; 2]; BLOOM_LEVELS];
    for dst in &mut sizes {
        *dst = [bw, bh];
        bw = (bw / 2).max(1);
        bh = (bh / 2).max(1);
    }
    let mips = sizes.map(|sz| {
        make_2d_tex(
            device,
            "atmo bloom mip",
            sz,
            wgpu::TextureFormat::Rgba16Float,
        )
    });
    let views = mips
        .each_ref()
        .map(|tex| tex.create_view(&Default::default()));
    (mips, views)
}

fn make_2d_tex(
    device: &wgpu::Device,
    label: &str,
    [w, h]: [u32; 2],
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: w.max(1),
            height: h.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}
