//! Reusable offscreen color/MSAA/depth target and GPU instance buffers for [`FlockPass`].

use bytemuck::{Pod, bytes_of, cast_slice};

use super::pipelines::FlockUniforms;
use super::{FlockInstance, FlockTrailVertex};
use crate::RenderError;
use crate::aperture::padded_bytes_per_row;
use crate::gpu::DEPTH_FORMAT;

const MIN_INSTANCE_CAP: usize = 1024;
const MIN_TRAIL_CAP: usize = 256;

/// Offscreen colour/depth target and reusable dynamic buffers for [`super::FlockPass`].
pub struct FlockTarget {
    size_px: [u32; 2],
    sample_count: u32,
    format: wgpu::TextureFormat,
    color_tex: wgpu::Texture,
    color_view: wgpu::TextureView,
    msaa_view: Option<wgpu::TextureView>,
    depth_view: wgpu::TextureView,
    uniform_buf: wgpu::Buffer,
    uniform_bg: wgpu::BindGroup,
    pred_uniform_buf: wgpu::Buffer,
    pred_uniform_bg: wgpu::BindGroup,
    instance_buf: wgpu::Buffer,
    instance_cap: usize,
    pred_instance_buf: wgpu::Buffer,
    pred_instance_cap: usize,
    trail_buf: wgpu::Buffer,
    trail_cap: usize,
}

impl FlockTarget {
    /// Creates a new target matching `format` and `sample_count` (`1` or `4`).
    pub fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        size_px: [u32; 2],
        format: wgpu::TextureFormat,
        sample_count: u32,
    ) -> Result<Self, RenderError> {
        let [w, h] = size_px;
        if w == 0 || h == 0 {
            return Err(RenderError::EmptyTexture {
                what: "flock target",
                width: w,
                height: h,
            });
        }
        let max_dim = device.limits().max_texture_dimension_2d;
        if w > max_dim || h > max_dim {
            return Err(RenderError::TextureTooLarge {
                what: "flock target",
                width: w,
                height: h,
                max: max_dim,
            });
        }
        let sc = if sample_count >= 4 { 4 } else { 1 };
        let (color_tex, color_view, msaa_view, depth_view) =
            create_attachments(device, size_px, format, sc);

        let uniform_buf = create_uniform_buf(device, "flock uniform");
        let uniform_bg = create_uniform_bg(device, layout, &uniform_buf, "flock uniform bg");
        let pred_uniform_buf = create_uniform_buf(device, "flock predator uniform");
        let pred_uniform_bg =
            create_uniform_bg(device, layout, &pred_uniform_buf, "flock predator bg");

        let instance_buf = create_dyn_buf::<FlockInstance>(device, MIN_INSTANCE_CAP, "flock inst");
        let pred_instance_buf = create_dyn_buf::<FlockInstance>(device, 16, "flock pred inst");
        let trail_buf = create_dyn_buf::<FlockTrailVertex>(device, MIN_TRAIL_CAP, "flock trail");

        Ok(Self {
            size_px,
            sample_count: sc,
            format,
            color_tex,
            color_view,
            msaa_view,
            depth_view,
            uniform_buf,
            uniform_bg,
            pred_uniform_buf,
            pred_uniform_bg,
            instance_buf,
            instance_cap: MIN_INSTANCE_CAP,
            pred_instance_buf,
            pred_instance_cap: 16,
            trail_buf,
            trail_cap: MIN_TRAIL_CAP,
        })
    }

    /// Physical pixel dimensions `[width, height]`.
    #[must_use]
    pub const fn size_px(&self) -> [u32; 2] {
        self.size_px
    }

    /// Sample count (`1` or `4`).
    #[must_use]
    pub const fn sample_count(&self) -> u32 {
        self.sample_count
    }

    /// Resolved colour texture view.
    #[must_use]
    pub const fn view(&self) -> &wgpu::TextureView {
        &self.color_view
    }

    pub(super) const fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    pub(super) const fn msaa_view(&self) -> Option<&wgpu::TextureView> {
        self.msaa_view.as_ref()
    }

    pub(super) const fn depth_view(&self) -> &wgpu::TextureView {
        &self.depth_view
    }

    pub(super) const fn uniform_bg(&self) -> &wgpu::BindGroup {
        &self.uniform_bg
    }

    pub(super) const fn pred_uniform_bg(&self) -> &wgpu::BindGroup {
        &self.pred_uniform_bg
    }

    pub(super) const fn instance_buf(&self) -> &wgpu::Buffer {
        &self.instance_buf
    }

    pub(super) const fn pred_instance_buf(&self) -> &wgpu::Buffer {
        &self.pred_instance_buf
    }

    pub(super) const fn trail_buf(&self) -> &wgpu::Buffer {
        &self.trail_buf
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn upload_frame(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        body_u: &FlockUniforms,
        pred_u: &FlockUniforms,
        instances: &[FlockInstance],
        predators: &[FlockInstance],
        trails: &[FlockTrailVertex],
    ) {
        queue.write_buffer(&self.uniform_buf, 0, bytes_of(body_u));
        queue.write_buffer(&self.pred_uniform_buf, 0, bytes_of(pred_u));
        upload_slice(
            device,
            queue,
            &mut self.instance_buf,
            &mut self.instance_cap,
            instances,
            "flock inst",
        );
        upload_slice(
            device,
            queue,
            &mut self.pred_instance_buf,
            &mut self.pred_instance_cap,
            predators,
            "flock pred inst",
        );
        upload_slice(
            device,
            queue,
            &mut self.trail_buf,
            &mut self.trail_cap,
            trails,
            "flock trail",
        );
    }

    /// Reads the resolved `RGBA8UnormSrgb` colour attachment back to CPU memory.
    pub fn readback_rgba(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<Vec<u8>, RenderError> {
        let [width, height] = self.size_px;
        let bytes_per_row =
            padded_bytes_per_row(width, 4).ok_or_else(|| RenderError::Readback {
                detail: format!("width {width} overflows readback row stride"),
            })?;
        let unpadded_row = (width as usize).saturating_mul(4);
        let total = u64::from(bytes_per_row).saturating_mul(u64::from(height));
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("flock readback"),
            size: total,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("flock readback copy"),
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.color_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);

        let slice = staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            drop(tx.send(res));
        });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|err| RenderError::Readback {
                detail: err.to_string(),
            })?;
        rx.recv()
            .map_err(|err| RenderError::Readback {
                detail: err.to_string(),
            })?
            .map_err(|err| RenderError::Readback {
                detail: err.to_string(),
            })?;

        let mapped = slice
            .get_mapped_range()
            .map_err(|err| RenderError::Readback {
                detail: err.to_string(),
            })?;
        let mut out = Vec::with_capacity(unpadded_row.saturating_mul(height as usize));
        for row in mapped.chunks_exact(bytes_per_row as usize) {
            if let Some(pixels) = row.get(..unpadded_row) {
                out.extend_from_slice(pixels);
            }
        }
        drop(mapped);
        staging.unmap();
        Ok(out)
    }
}

fn create_attachments(
    device: &wgpu::Device,
    size_px: [u32; 2],
    format: wgpu::TextureFormat,
    sample_count: u32,
) -> (
    wgpu::Texture,
    wgpu::TextureView,
    Option<wgpu::TextureView>,
    wgpu::TextureView,
) {
    let [width, height] = size_px;
    let extent = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let color_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("flock color"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let color_view = color_tex.create_view(&wgpu::TextureViewDescriptor::default());
    let msaa_view = (sample_count > 1).then(|| {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("flock msaa color"),
                size: extent,
                mip_level_count: 1,
                sample_count,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default())
    });
    let depth_view = device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("flock depth"),
            size: extent,
            mip_level_count: 1,
            sample_count,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default());
    (color_tex, color_view, msaa_view, depth_view)
}

fn create_uniform_buf(device: &wgpu::Device, label: &str) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: std::mem::size_of::<FlockUniforms>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn create_uniform_bg(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
    label: &str,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    })
}

fn create_dyn_buf<T: Pod>(device: &wgpu::Device, cap: usize, label: &str) -> wgpu::Buffer {
    let bytes = (cap.max(1) as u64).saturating_mul(std::mem::size_of::<T>() as u64);
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: bytes,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn upload_slice<T: Pod>(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    buf: &mut wgpu::Buffer,
    cap: &mut usize,
    items: &[T],
    label: &str,
) {
    if items.is_empty() {
        return;
    }
    if items.len() > *cap {
        let next_cap = items.len().next_power_of_two().max(*cap);
        *buf = create_dyn_buf::<T>(device, next_cap, label);
        *cap = next_cap;
    }
    queue.write_buffer(buf, 0, cast_slice(items));
}
