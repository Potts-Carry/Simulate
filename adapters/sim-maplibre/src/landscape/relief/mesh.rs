//! Each DEM revision owns one immutable local mesh. Eyes share those vertex
//! buffers and keep separate streams of camera-relative transforms.

use super::{INDICES, Patch, indices};
use glam::{DMat3, DVec3};
use maplibre::render::Renderer;

type Transform = [[f32; 3]; 4];

pub(in crate::landscape) const LAYOUT: [Option<wgpu::VertexBufferLayout<'static>>; 2] = [
    Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<[f32; 3]>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3],
    }),
    Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<Transform>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![1 => Float32x3, 2 => Float32x3, 3 => Float32x3, 4 => Float32x3],
    }),
];

fn transform(basis: DMat3, origin: DVec3, eye: DVec3) -> Transform {
    [
        basis.x_axis,
        basis.y_axis,
        basis.z_axis,
        basis * (origin - eye),
    ]
    .map(|column| column.as_vec3().to_array())
}

#[derive(Default)]
pub(in crate::landscape) struct Buffer {
    patches: Vec<wgpu::Buffer>,
    transforms: Vec<Transform>,
    instances: Option<wgpu::Buffer>,
    indices: Option<wgpu::Buffer>,
}

impl Buffer {
    pub(in crate::landscape) fn is_empty(&self) -> bool {
        self.patches.is_empty()
    }

    #[cfg(test)]
    pub(in crate::landscape) fn streams(&self) -> Option<(&[wgpu::Buffer], &wgpu::Buffer)> {
        Some((&self.patches, self.instances.as_ref()?))
    }

    pub(super) fn clear(&mut self) {
        self.patches.clear();
        self.transforms.clear();
    }

    pub(super) fn push(
        &mut self,
        renderer: &Renderer,
        patch: &mut Patch,
        basis: DMat3,
        eye: DVec3,
    ) {
        // Leave culled and flat patches on the CPU until their first draw.
        let buffer = patch.vertices.get_or_insert_with(|| {
            let points = std::mem::take(&mut patch.points);
            renderer.queue.create_buffer_init(
                &renderer.device,
                &wgpu::util::BufferInitDescriptor {
                    label: Some("sunlit terrain patch"),
                    contents: bytemuck::cast_slice(&points),
                    usage: wgpu::BufferUsages::VERTEX,
                },
            )
        });
        self.patches.push(buffer.clone());
        self.transforms.push(transform(basis, patch.origin, eye));
    }

    pub(super) fn upload(&mut self, renderer: &Renderer) {
        if self.is_empty() {
            return;
        }
        let bytes = bytemuck::cast_slice(&self.transforms);
        let device = &renderer.device;
        if self
            .instances
            .as_ref()
            .is_none_or(|v| v.size() < bytes.len() as u64)
        {
            self.instances = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("terrain patch transforms"),
                size: bytes.len().next_power_of_two() as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if let Some(buffer) = &self.instances {
            renderer.queue.write_buffer(buffer, 0, bytes);
        }
        self.indices.get_or_insert_with(|| {
            renderer.queue.create_buffer_init(
                device,
                &wgpu::util::BufferInitDescriptor {
                    label: Some("sunlit terrain patch indices"),
                    contents: bytemuck::cast_slice(&indices()),
                    usage: wgpu::BufferUsages::INDEX,
                },
            )
        });
    }

    pub(in crate::landscape) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        group: &wgpu::BindGroup,
    ) {
        let (Some(transforms), Some(indices)) = (&self.instances, &self.indices) else {
            return;
        };
        if self.is_empty() {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.set_vertex_buffer(1, transforms.slice(..));
        for (index, vertices) in (0_u32..).zip(&self.patches) {
            pass.set_vertex_buffer(0, vertices.slice(..));
            pass.draw_indexed(0..INDICES, 0, index..index.wrapping_add(1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pose::sphere_enu_basis;
    use glam::{Mat3, Vec3};

    #[test]
    fn local_mesh_tracks_eye_motion_with_submillimetre_error() {
        assert_eq!(size_of::<Transform>(), 48);
        for (lat, lon) in [(0.0, 0.0), (45.02, 11.19), (83.7, 179.999)] {
            let [east, north, up] = sphere_enu_basis(lat, lon);
            let origin = up * 6_371_231.43;
            for shift in [0.0, 0.064, 728.27] {
                let eye = origin + east * shift + north * 561.33 + up * 82.004;
                let [e, n, u] = sphere_enu_basis(lat, lon + 0.001);
                let basis = DMat3::from_cols(e, n, u).transpose();
                let [x, y, z, offset] = transform(basis, origin, eye).map(Vec3::from_array);
                let rotation = Mat3::from_cols(x, y, z);
                for span in [-215.8, 0.0, 122.19] {
                    let vertex = origin + east * span - north * 32.125 + up * 142.001;
                    let projected = rotation * (vertex - origin).as_vec3() + offset;
                    let reference = basis * (vertex - eye);
                    assert!(reference.distance(projected.as_dvec3()) < 0.0005);
                }
            }
        }
    }
}
