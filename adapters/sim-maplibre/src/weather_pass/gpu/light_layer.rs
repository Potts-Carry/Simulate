//! Linear lamp accumulation and transfer to the resolved scene. Only the
//! rectangle around visible lamps needs an HDR attachment or a scene copy.

use super::{
    WORLD_COMMON_WGSL,
    pipelines::{bind_texture_pair, build_pipe, compile_wgsl},
};

const RESOLVE: &str = include_str!("../light_resolve.wgsl");

/// Transfer function specialized for the actual resolved scene attachment.
pub(in crate::weather_pass) fn shader_source(format: wgpu::TextureFormat) -> String {
    let hdr = format == wgpu::TextureFormat::Rgba16Float;
    format!(
        "const TARGET_ENCODES: bool = {};\nconst LIGHT_HDR: bool = {hdr};\n{WORLD_COMMON_WGSL}\n{RESOLVE}",
        format.is_srgb()
    )
}

/// Compose a linear lamp layer with the original scene, preserving alpha.
pub(super) fn resolve_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    common: &wgpu::BindGroupLayout,
    textures: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let shader = compile_wgsl(device, "resolve runway lights", &shader_source(format));
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("resolve runway lights"),
        bind_group_layouts: &[Some(common), Some(textures)],
        immediate_size: 0,
    });
    build_pipe(
        device,
        &layout,
        &shader,
        ("vs_resolve", "fs_resolve"),
        wgpu::ColorTargetState {
            format,
            blend: None,
            write_mask: wgpu::ColorWrites::COLOR,
        },
        &[],
    )
}

/// Reusable attachments for the visible fixture bounds in a single slot.
pub(in crate::weather_pass) struct LightLayer {
    /// Unmodified scene pixels for this rectangle.
    pub(in crate::weather_pass) scene: wgpu::Texture,
    /// Floating-point attachment for additive irradiance.
    pub(in crate::weather_pass) emission: wgpu::TextureView,
    /// Scene and irradiance views used by the transfer shader.
    pub(in crate::weather_pass) bind: wgpu::BindGroup,
    /// Active viewport origin and extent in full-size pixels.
    pub(in crate::weather_pass) rect: [u32; 4],
}

impl LightLayer {
    /// Reuse the previous allocation while the rectangle still fits.
    pub(super) fn prepare(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        cached: &mut Option<Self>,
        format: wgpu::TextureFormat,
        rect: [u32; 4],
    ) {
        let [_, _, width, height] = rect;
        if let Some(layer) = cached
            && layer.scene.width() >= width
            && layer.scene.height() >= height
            && layer.scene.format() == format
        {
            layer.rect = rect;
            return;
        }
        let make = |label, format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: width.next_multiple_of(64),
                    height: height.next_multiple_of(64),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | usage,
                view_formats: &[],
            })
        };
        let scene = make("lights scene", format, wgpu::TextureUsages::COPY_DST);
        let emission = make(
            "linear lamp energy",
            wgpu::TextureFormat::Rgba16Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        )
        .create_view(&Default::default());
        let bind = bind_texture_pair(
            device,
            "lights scene and emission",
            layout,
            &scene.create_view(&Default::default()),
            &emission,
        );
        *cached = Some(Self {
            scene,
            emission,
            bind,
            rect,
        });
    }
}

impl Drop for LightLayer {
    fn drop(&mut self) {
        self.scene.destroy();
        self.emission.texture().destroy();
    }
}
