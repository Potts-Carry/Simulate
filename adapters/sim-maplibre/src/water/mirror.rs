//! The visible water image predates the aircraft draw. For a low pass, fit a
//! small virtual camera to the reflected airframe and render only its opaque
//! parts. The two eyes reuse the target in draw order, never the camera pose.

mod camera;
#[cfg(test)]
mod tests;

use std::{num::NonZeroU64, sync::OnceLock};

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};
use maplibre::{
    context::MapContext, headless::ViewSlotId, render::upload_queue::UploadQueue, tcs::world::World,
};

use super::{
    SlotWaterFrame,
    gpu::{WaterPassState, ensure_water_gpu},
    manager::DrawnWaterTile,
};
use crate::{clip_from_anchor_enu, usd_pass};

const SIDE: u32 = 192;
const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(super) struct View {
    clip_from_enu: [[f32; 4]; 4],
    bounds: [f32; 4],
    axis_level: [f32; 4],
}

pub(super) fn view(
    frame: &SlotWaterFrame,
    manager: &super::OsmWaterManager,
    tiles: &[DrawnWaterTile],
    cutout: bool,
) -> Option<View> {
    let bounds = frame.airframe?;
    let centre = bounds.truncate();
    if centre.length_squared() > 150.0 * 150.0 {
        return None;
    }
    let eye = frame.stamp.anchor;
    let radius = frame.stamp.render_body.radius_meters;
    let level_at = |fraction: f32| {
        let lat = eye.lat_deg + (f64::from(centre.y * fraction) / radius).to_degrees();
        let lon = eye.lon_deg
            + (f64::from(centre.x * fraction) / (radius * lat.to_radians().cos().max(0.01)))
                .to_degrees();
        let patch = manager.surface_at(tiles, lat, (lon + 180.0).rem_euclid(360.0) - 180.0)?;
        Some((patch.render_level_m(cutout)? - eye.altitude_msl_m) as f32)
    };
    let level = reflecting_level(centre.z, level_at)?;
    fit(clip_from_anchor_enu(&frame.stamp).as_mat4(), bounds, level)
}

// A midpoint only seeds the height estimate. Intersect the virtual-eye
// line with that plane, checking once more if it selects a different body.
fn reflecting_level(centre_z: f32, level_at: impl Fn(f32) -> Option<f32>) -> Option<f32> {
    let valid = |level: &f32| *level < -0.1 && *level < centre_z;
    let mut level = level_at(0.5)
        .filter(valid)
        .or_else(|| level_at(1.0).filter(valid))?;
    for _ in 0..2 {
        let fraction = -level / (centre_z - 2.0 * level);
        let next = level_at(fraction).filter(valid)?;
        if next == level {
            return Some(level);
        }
        level = next;
    }
    None
}

fn fit(clip: Mat4, bounds: Vec4, level: f32) -> Option<View> {
    let centre = bounds.truncate();
    let radius = 1.06 * bounds.w;
    let virtual_eye = Vec3::Z * (2.0 * level);
    let offset = centre - virtual_eye;
    let distance = offset.length();
    if level >= -0.1
        || level >= centre.z
        || !distance.is_finite()
        || !radius.is_finite()
        || radius <= 0.0
        || distance > 150.0
    {
        return None;
    }
    // Test the mirrored sphere against the four side planes, with room
    // for a wave to move its image back onto the screen.
    let image = centre.with_z(-offset.z).extend(1.0);
    let w = clip.row(3);
    for v in [clip.row(0), clip.row(1)] {
        for plane in [w + v, w - v] {
            if plane.dot(image) < -(radius + distance * 0.055) * plane.truncate().length() {
                return None;
            }
        }
    }
    let (projection, axis) = camera::projection(virtual_eye, offset, radius);
    Some(View {
        clip_from_enu: projection.to_cols_array_2d(),
        bounds: bounds.to_array(),
        axis_level: axis.extend(level).to_array(),
    })
}

pub(super) struct Mirror {
    #[cfg(test)]
    captured: std::sync::atomic::AtomicBool,
    pipeline: OnceLock<wgpu::RenderPipeline>,
    layout: wgpu::BindGroupLayout,
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
}

pub(super) struct Slot {
    group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
}

/// Builds the water and reflection pipelines as soon as there is an aircraft to
/// reflect. Left to the first low pass over water, they stop it for half a second.
pub(super) fn warm(ctx: &mut MapContext) {
    let Some((water, aircraft)) = ctx
        .world
        .resources
        .query_mut::<(&mut WaterPassState, &usd_pass::UsdPassState)>()
    else {
        return;
    };
    let device = &ctx.renderer.device;
    let _ = ensure_water_gpu(water, &ctx.renderer)
        .mirror
        .get_or_insert_with(|| Mirror::new(device))
        .pipeline(device, aircraft);
}

pub(super) fn prepare(
    device: &wgpu::Device,
    queue: &UploadQueue,
    mirror: &mut Option<Mirror>,
    slot: &mut Option<Slot>,
    view: Option<View>,
) {
    let Some(view) = view else {
        *slot = None;
        return;
    };
    let mirror = mirror.get_or_insert_with(|| Mirror::new(device));
    let slot = slot.get_or_insert_with(|| mirror.slot(device));
    queue.write_buffer(&slot.uniform, 0, bytemuck::bytes_of(&view));
}

pub(super) fn uniform_entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: NonZeroU64::new(size_of::<View>() as u64),
        },
        count: None,
    }
}

impl Mirror {
    #[cfg(test)]
    pub(super) fn captured(&self) -> bool {
        self.captured.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("reflection view"),
            entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
        });
        let texture = |format, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("reflected aircraft"),
                    size: wgpu::Extent3d {
                        width: SIDE,
                        height: SIDE,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        Self {
            #[cfg(test)]
            captured: Default::default(),
            pipeline: OnceLock::new(),
            layout,
            color: texture(COLOR, wgpu::TextureUsages::TEXTURE_BINDING),
            depth: texture(DEPTH, wgpu::TextureUsages::empty()),
        }
    }

    fn pipeline(
        &self,
        device: &wgpu::Device,
        aircraft: &usd_pass::UsdPassState,
    ) -> Option<&wgpu::RenderPipeline> {
        let gpu = aircraft.gpu.as_ref()?;
        Some(
            self.pipeline
                .get_or_init(|| gpu.reflection_pipeline(device, &self.layout, COLOR, DEPTH)),
        )
    }

    fn slot(&self, device: &wgpu::Device) -> Slot {
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mirrored eye"),
            size: size_of::<View>() as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::UNIFORM,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mirrored eye"),
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        Slot { group, uniform }
    }

    pub(super) fn capture<'a>(
        &'a self,
        ctx: &mut maplibre::render::graph::RenderContext,
        world: &World,
        id: ViewSlotId,
        view: &'a Slot,
    ) -> Option<(&'a wgpu::TextureView, &'a wgpu::Buffer)> {
        let state = world.resources.get::<usd_pass::UsdPassState>()?;
        let gpu = state.gpu.as_ref()?;
        let aircraft = gpu.slots.get(&id).filter(|s| !s.commands.is_empty())?;
        let pipeline = self.pipeline(ctx.device, state)?;
        #[cfg(test)]
        self.captured
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let mut pass = ctx
            .command_encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("aircraft from below the surface"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.color,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(3, &view.group, &[]);
        usd_pass::draw_reflected_ownship(&mut pass, gpu, aircraft);
        Some((&self.color, &view.uniform))
    }
}
