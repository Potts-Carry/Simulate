use super::VectorVertex;
use super::scratch::{self, HeldScratch, ScratchPool};
use super::vertices::VertexStore;
use crate::RenderError;

/// Colour format of a [`VectorTarget`]; blending happens in linear light and
/// the resolve stores sRGB-encoded premultiplied colour.
pub const VECTOR_COLOUR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// Samples per pixel of the multisampled vector attachments.
pub const VECTOR_SAMPLE_COUNT: u32 = 4;

pub(super) const fn normalized_sample_count(sample_count: u32) -> u32 {
    if sample_count <= 1 {
        1
    } else {
        VECTOR_SAMPLE_COUNT
    }
}

/// The single-sample output texture a [`VectorScenePass`](crate::VectorScenePass) draws
/// into, and per-target GPU buffers.
///
/// Each target owns its own viewport uniform and vertex buffer so multiple
/// targets (such as a cockpit's PFD, HSI, and HUD, or independent standalone
/// displays) can record into one `wgpu::CommandEncoder` and submit together. The
/// multisampled colour and the depth belong to the pass; targets of one size share them.
///
/// The output view holds premultiplied colour and is meant for
/// [`OverlayQuad::vector_overlay`](crate::OverlayQuad::vector_overlay).
pub struct VectorTarget {
    label: &'static str,
    sample_count: u32,
    resolve: wgpu::Texture,
    resolve_view: wgpu::TextureView,
    /// Held from the first pass on, so that the next frame does not allocate again.
    scratch: Option<HeldScratch>,
    viewport: wgpu::Buffer,
    bind_group: Option<wgpu::BindGroup>,
    pub(super) vertices: VertexStore,
    size: [u32; 2],
}

impl VectorTarget {
    /// Allocates a `width × height` output on `device`, drawn with `4×` MSAA.
    pub fn new(
        device: &wgpu::Device,
        label: &'static str,
        width: u32,
        height: u32,
    ) -> Result<Self, RenderError> {
        Self::with_sample_count(device, label, width, height, VECTOR_SAMPLE_COUNT)
    }

    /// Allocates a `width × height` output on `device`, drawn with `1` (direct) or `4` (MSAA)
    /// samples.
    pub fn with_sample_count(
        device: &wgpu::Device,
        label: &'static str,
        width: u32,
        height: u32,
        sample_count: u32,
    ) -> Result<Self, RenderError> {
        let sample_count = normalized_sample_count(sample_count);
        let (resolve, resolve_view) = allocate_output(device, label, width, height)?;
        let viewport = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: std::mem::size_of::<[f32; 4]>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Self {
            label,
            sample_count,
            resolve,
            resolve_view,
            scratch: None,
            viewport,
            bind_group: None,
            vertices: VertexStore::new(label),
            size: [width, height],
        })
    }

    /// Reallocates the output and lets go of the attachments when the size differs from
    /// the current one, preserving the target's uniform and vertex buffers.
    pub fn ensure_size(
        &mut self,
        device: &wgpu::Device,
        width: u32,
        height: u32,
    ) -> Result<(), RenderError> {
        if self.size == [width, height] {
            return Ok(());
        }
        let (resolve, resolve_view) = allocate_output(device, self.label, width, height)?;
        // On WebGPU dropping a texture frees nothing until the page's garbage collector
        // runs, so a resize would otherwise hold both sizes.
        std::mem::replace(&mut self.resolve, resolve).destroy();
        self.resolve_view = resolve_view;
        if let Some(held) = self.scratch.take() {
            scratch::release(held);
        }
        self.size = [width, height];
        Ok(())
    }

    /// Configured raster sample count (`1` or `4`).
    #[must_use]
    pub const fn sample_count(&self) -> u32 {
        self.sample_count
    }

    /// Resolved single-sample premultiplied colour view.
    #[must_use]
    pub const fn view(&self) -> &wgpu::TextureView {
        &self.resolve_view
    }

    /// Resolved single-sample colour texture, for copies and readback.
    #[must_use]
    pub const fn texture(&self) -> &wgpu::Texture {
        &self.resolve
    }

    /// Attachment size `[width_px, height_px]`.
    #[must_use]
    pub const fn size_px(&self) -> [u32; 2] {
        self.size
    }

    /// The attachments to draw with, from `pool` when the target holds none of its size.
    pub(super) fn scratch(&mut self, device: &wgpu::Device, pool: &ScratchPool) -> HeldScratch {
        self.scratch
            .get_or_insert_with(|| pool.get(device, self.label, self.size, self.sample_count))
            .clone()
    }

    pub(super) fn write_viewport(&self, queue: &wgpu::Queue) {
        let [w, h] = self.size;
        let viewport = [w as f32, h as f32, 0.0, 0.0];
        queue.write_buffer(&self.viewport, 0, bytemuck::bytes_of(&viewport));
    }

    pub(super) fn ensure_bind_group(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
    ) {
        if self.bind_group.is_none() {
            self.bind_group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(self.label),
                layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.viewport.as_entire_binding(),
                }],
            }));
        }
    }

    pub(super) fn draw_resources(&self) -> Option<(&wgpu::BindGroup, &wgpu::Buffer)> {
        match (&self.bind_group, self.vertices.buffer()) {
            (Some(bg), Some(buf)) => Some((bg, buf)),
            _ => None,
        }
    }

    pub(super) fn upload_vertices(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        vertices: &[VectorVertex],
    ) -> Result<(), RenderError> {
        self.vertices.upload(device, queue, vertices)
    }
}

fn allocate_output(
    device: &wgpu::Device,
    label: &'static str,
    width: u32,
    height: u32,
) -> Result<(wgpu::Texture, wgpu::TextureView), RenderError> {
    check_size(device, label, width, height)?;
    let output = texture(
        device,
        label,
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        1,
        VECTOR_COLOUR_FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
    );
    let view = output.create_view(&wgpu::TextureViewDescriptor::default());
    Ok((output, view))
}

fn check_size(
    device: &wgpu::Device,
    label: &'static str,
    width: u32,
    height: u32,
) -> Result<(), RenderError> {
    if width == 0 || height == 0 {
        return Err(RenderError::EmptyTexture {
            what: label,
            width,
            height,
        });
    }
    let max = device.limits().max_texture_dimension_2d;
    if width > max || height > max {
        return Err(RenderError::TextureTooLarge {
            what: label,
            width,
            height,
            max,
        });
    }
    Ok(())
}

pub(super) fn texture(
    device: &wgpu::Device,
    label: &'static str,
    size: wgpu::Extent3d,
    sample_count: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count: 1,
        sample_count,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}
