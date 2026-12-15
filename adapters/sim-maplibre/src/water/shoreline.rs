//! Rasterize the local shoreline distance independently of the water triangulation.
//! One strip per segment, one minimum blend per fragment. Interiors, islands and
//! neighbouring tiles participate in the same reduction for a given eye.

use maplibre::{
    render::{
        RenderResources,
        eye_covering::CurrentViewSlot,
        graph::{Node, RenderContext},
    },
    tcs::world::World,
};
use std::collections::BTreeMap;

use super::{
    gpu::{GpuWaterTile, SlotWaterGpu, WaterPassGpu, WaterPassState},
    triangulate::ShoreSegment,
};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const SIDE: u32 = 768;
const SOURCE: &str = concat!(
    include_str!("draw.wgsl"),
    include_str!("shore_domain.wgsl"),
    include_str!("shoreline.wgsl")
);

pub(crate) const SHORE_PASS: &str = "local_waterline";
pub(super) struct ShorelineNode;

fn current(world: &World) -> Option<(&WaterPassGpu, &SlotWaterGpu)> {
    let slot = world.resources.get::<CurrentViewSlot>()?.0?;
    let gpu = world.resources.get::<WaterPassState>()?.gpu.as_ref()?;
    let data = gpu.slots.get(&slot).filter(|s| !s.commands.is_empty())?;
    Some((gpu, data))
}

pub(crate) fn coast_view(world: &World) -> Option<&wgpu::TextureView> {
    current(world).map(|(gpu, _)| &gpu.shoreline.view)
}

pub(crate) fn empty_coast(device: &wgpu::Device) -> wgpu::TextureView {
    texture(device, 1)
}

impl Node for ShorelineNode {
    fn has_active_work(&self, _: &RenderResources, world: &World) -> bool {
        current(world).is_some()
    }

    fn run(&self, context: &mut RenderContext, _: &RenderResources, world: &World) {
        if let Some((gpu, slot)) = current(world) {
            gpu.shoreline
                .record(&mut context.command_encoder, slot, &gpu.tiles);
        }
    }
}

/// Only the two rows used by vs_shore affect its vertex positions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Transform {
    xy: [[u32; 4]; 2],
    level: u64,
}

impl Transform {
    pub(super) fn new(enu: glam::Mat4, level: f64) -> Self {
        Self {
            xy: [enu.row(0), enu.row(1)].map(|v| v.to_array().map(f32::to_bits)),
            level: level.to_bits(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Contributor {
    tile: u64,
    generation: u64,
    transform: Transform,
}

/// Owned by one physical target. A new target starts uninitialized, even
/// for an empty survey, whose correct contents are white in all four lanes.
#[derive(Default)]
struct Survey(std::cell::Cell<Option<Vec<Contributor>>>);

impl Survey {
    fn record(
        &self,
        inputs: impl Iterator<Item = Contributor>,
        draw: impl FnOnce(&mut Vec<Contributor>),
    ) {
        let mut resident = self.0.take();
        if !resident
            .as_ref()
            .is_some_and(|v| v.iter().copied().eq(inputs))
        {
            let stored = resident.get_or_insert_default();
            stored.clear();
            // Gather the new keys while issuing the draws, avoiding a second
            // full walk of the tile map on a moving-camera miss.
            draw(stored);
        }
        self.0.set(resident);
    }
}

// Patches of a tile are contiguous and share its segment buffer. Use the
// first eligible patch's actual transform for both the key and the draw.
fn contributors<'a>(
    slot: &'a SlotWaterGpu,
    tiles: &'a BTreeMap<u64, GpuWaterTile>,
) -> impl Iterator<Item = (Contributor, u32, &'a wgpu::Buffer, u32)> + Clone {
    let mut previous = None;
    slot.commands.iter().filter_map(move |cmd| {
        let transform = cmd.shore?;
        if previous == Some(cmd.gpu_id) {
            return None;
        }
        previous = Some(cmd.gpu_id);
        let tile = tiles.get(&cmd.gpu_id)?;
        let (buffer, count) = tile.shoreline.as_ref()?;
        let key = Contributor {
            tile: cmd.gpu_id,
            generation: tile.generation,
            transform,
        };
        Some((key, cmd.surface_offset, buffer, *count))
    })
}

pub(super) struct ShorelinePass {
    survey: Survey,
    pub(super) view: wgpu::TextureView,
    pipeline: wgpu::RenderPipeline,
}

fn texture(device: &wgpu::Device, side: u32) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("distance to sea, inland water, sand and quays"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | if cfg!(test) {
                    wgpu::TextureUsages::COPY_SRC
                } else {
                    wgpu::TextureUsages::empty()
                },
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

impl ShorelinePass {
    pub(super) fn new(device: &wgpu::Device, draw_layout: &wgpu::BindGroupLayout) -> Self {
        let view = texture(device, SIDE);
        Self {
            survey: Survey::default(),
            view,
            pipeline: build_pipeline(device, draw_layout),
        }
    }

    pub(super) fn record(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        slot: &SlotWaterGpu,
        tiles: &BTreeMap<u64, GpuWaterTile>,
    ) {
        let draws = contributors(slot, tiles);
        let keys = draws.clone().map(|(key, ..)| key);
        self.survey.record(keys, |stored| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shoreline distance"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            for (key, offset, buffer, count) in draws {
                stored.push(key);
                pass.set_bind_group(0, &slot.bind_group, &[offset]);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..4, 0..count);
            }
        });
    }
}

fn build_pipeline(
    device: &wgpu::Device,
    draw_layout: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("shoreline distance"),
        source: wgpu::ShaderSource::Wgsl(SOURCE.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("shoreline distance"),
        bind_group_layouts: &[Some(draw_layout)],
        immediate_size: 0,
    });
    let minimum = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Min,
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("shoreline distance"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_shore"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<ShoreSegment>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_shore"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: FORMAT,
                blend: Some(wgpu::BlendState {
                    color: minimum,
                    alpha: minimum,
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Mat4, Vec3};

    #[test]
    fn physical_target_tracks_both_eyes_geometry_heights_and_empty_surveys() {
        let survey = Survey::default();
        let count = std::cell::Cell::new(0_u32);
        let run = |key: &[Contributor]| {
            survey.record(key.iter().copied(), |stored| {
                stored.extend_from_slice(key);
                count.set(count.get().wrapping_add(1))
            });
        };
        let a = Contributor {
            tile: 2,
            generation: 1,
            transform: Transform::new(Mat4::IDENTITY, 4.0),
        };
        let b = Contributor {
            transform: Transform::new(Mat4::from_translation(Vec3::X * 0.001), 4.0),
            ..a
        };
        let z = Transform::new(Mat4::from_translation(Vec3::Z), 4.0);
        assert_eq!(a.transform, z);
        run(&[]);
        run(&[]);
        assert_eq!(count.get(), 1);
        run(&[a]);
        run(&[a]);
        run(&[b]);
        run(&[a]);
        assert_eq!(count.get(), 4);
        run(&[Contributor { generation: 2, ..a }]);
        run(&[Contributor {
            generation: 2,
            transform: Transform::new(Mat4::IDENTITY, 4.0_f64.next_up()),
            ..a
        }]);
        run(&[a, Contributor { tile: 3, ..a }]);
        run(&[]);
        run(&[]);
        assert_eq!(count.get(), 8);
        let replacement = Survey::default();
        replacement.record(std::iter::empty(), |_| {
            count.set(count.get().wrapping_add(1))
        });
        assert_eq!(count.get(), 9);
    }
}
