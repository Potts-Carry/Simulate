//! Where blocks of distant forest and tiles of buildings lie from an eye. Their geometry stays
//! on the graphics card, and only these few numbers change from frame to frame.

use glam::{DMat3, Vec3};
use maplibre::render::Renderer;

/// Room for one place. Every adapter accepts offsets of this size.
const STRIDE: u32 = 256;
type Place = [[f32; 4]; 4];

/// The places for one eye.
#[derive(Default)]
pub(super) struct Places {
    bytes: Vec<u8>,
    uniform: Option<(wgpu::Buffer, wgpu::BindGroup)>,
}

impl Places {
    pub(super) fn clear(&mut self) {
        self.bytes.clear();
    }

    /// Geometry in globe axes, turned by `basis` to the axes of the eye and moved by `offset`.
    pub(super) fn push(&mut self, basis: DMat3, offset: Vec3) {
        let [x, y, z] = [basis.x_axis, basis.y_axis, basis.z_axis].map(|v| v.as_vec3().extend(0.0));
        let place: Place = [x, y, z, offset.extend(1.0)].map(|v| v.to_array());
        let end = self.bytes.len() + STRIDE as usize;
        self.bytes.extend_from_slice(bytemuck::bytes_of(&place));
        self.bytes.resize(end, 0);
    }

    pub(super) fn upload(&mut self, renderer: &Renderer, layout: &wgpu::BindGroupLayout) {
        let len = self.bytes.len() as u64;
        if len == 0 {
            return;
        }
        if self.uniform.as_ref().is_none_or(|(b, _)| b.size() < len) {
            let buffer = renderer.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("places of blocks"),
                size: len.next_power_of_two(),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = bind(&renderer.device, layout, &buffer);
            self.uniform = Some((buffer, group));
        }
        if let Some((buffer, _)) = &self.uniform {
            renderer.queue.write_buffer(buffer, 0, &self.bytes);
        }
    }

    /// Bind the place that was pushed as number `index`.
    pub(super) fn select(&self, pass: &mut wgpu::RenderPass<'_>, index: u32) {
        if let Some((_, group)) = &self.uniform {
            pass.set_bind_group(1, group, &[index * STRIDE]);
        }
    }
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("place of a block"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer,
                offset: 0,
                size: std::num::NonZeroU64::new(size_of::<Place>() as u64),
            }),
        }],
    })
}

pub(super) fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("place of a block"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: std::num::NonZeroU64::new(size_of::<Place>() as u64),
            },
            count: None,
        }],
    })
}
