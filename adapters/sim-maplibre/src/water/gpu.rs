//! GPU buffers, per-slot uniform packing, and prepare system for OSM water passes.

pub(super) mod environment;
mod pack;
pub(super) mod pipeline;
#[cfg(test)]
mod tests;

use std::{collections::BTreeMap, num::NonZeroU64};

use bytemuck::{Pod, Zeroable};
use maplibre::{
    context::MapContext,
    headless::ViewSlotId,
    render::{Renderer, eye_covering::CurrentViewSlot, settings::Msaa, upload_queue::UploadQueue},
    tcs::tiles::Tiles,
    terrain::{DemDetail, TerrainCoverageIndex},
};

use super::{
    SHADER, SharedWaterManager, SharedWaterSlotFrames, SlotWaterFrame, WaterCutoutSlots,
    atmosphere_colors,
    manager::{DrawnWaterTile, WaterGpuSyncBatch},
    spectrum::WaterSpectrumGpu,
    triangulate::DecodedWaterTile,
};
use crate::atmosphere::gpu::UNIFORM_BYTES as ATMO_UNIFORM_BYTES;
use environment::{Environment, Samplers, env_bind_group_layout};
use pack::{WaterProjection, pack_slot_draws, upload_water_tile};
use pipeline::{WaterPipelines, build_pipelines};

pub(super) const DRAW_BYTES: usize = 256;
pub(super) const DRAW_STRIDE: u64 = 256;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct WaterDrawUniform {
    clip_from_tile: [[f32; 4]; 4],
    enu_from_tile: [[f32; 4]; 4],
    sun: [f32; 4],
    moon: [f32; 4],
    sky_zenith: [f32; 4],
    sky_horizon: [f32; 4],
    sun_color: [f32; 4],
    weather: [f32; 4],
    water_opt: [f32; 4],
    surface: [f32; 4],
}

const _: () = assert!(size_of::<WaterDrawUniform>() == DRAW_BYTES);

pub(super) struct GpuWaterTile {
    pub(super) generation: u64,
    pub(super) shoreline: Option<(wgpu::Buffer, u32)>,
    pub(super) spray: Option<(wgpu::Buffer, u32)>,
    pub(super) vertices: wgpu::Buffer,
    pub(super) indices: wgpu::Buffer,
    pub(super) bridge_vertices: Option<wgpu::Buffer>,
    pub(super) bridge_indices: Option<wgpu::Buffer>,
    pub(super) bridge_count: u32,
}

impl GpuWaterTile {
    pub(super) fn bridges(&self) -> Option<(&wgpu::Buffer, &wgpu::Buffer, u32)> {
        if self.bridge_count == 0 {
            return None;
        }
        Some((
            self.bridge_vertices.as_ref()?,
            self.bridge_indices.as_ref()?,
            self.bridge_count,
        ))
    }
}

impl Drop for GpuWaterTile {
    fn drop(&mut self) {
        self.vertices.destroy();
        self.indices.destroy();
        if let Some((segments, _)) = &self.shoreline {
            segments.destroy();
        }
        if let Some((origins, _)) = &self.spray {
            origins.destroy();
        }
        if let Some(buf) = &self.bridge_vertices {
            buf.destroy();
        }
        if let Some(buf) = &self.bridge_indices {
            buf.destroy();
        }
    }
}

pub(super) struct WaterDrawCmd {
    pub(super) gpu_id: u64,
    pub(super) indices: std::ops::Range<u32>,
    pub(super) cutout_offset: Option<u32>,
    pub(super) surface_offset: u32,
    pub(super) shore: Option<super::shoreline::Transform>,
    pub(super) spray: bool,
}

pub(super) struct SlotWaterGpu {
    pub(super) bind_group: wgpu::BindGroup,
    uniforms: wgpu::Buffer,
    capacity: u64,
    scratch_uniforms: Vec<u8>,
    pub(super) google_cutout_active: bool,
    pub(super) commands: Vec<WaterDrawCmd>,
    pub(super) reflection: Option<super::mirror::Slot>,
    pub(super) environment: environment::Bindings,
}

impl Drop for SlotWaterGpu {
    fn drop(&mut self) {
        self.uniforms.destroy();
    }
}

pub(super) struct WaterPassGpu {
    pub(super) pipelines: WaterPipelines,
    draw_layout: wgpu::BindGroupLayout,
    pub(super) env_layout: wgpu::BindGroupLayout,
    pub(super) spectrum: WaterSpectrumGpu,
    pub(super) shoreline: super::shoreline::ShorelinePass,
    pub(super) mirror: Option<super::mirror::Mirror>,
    pub(super) samplers: Samplers,
    pub(super) dummy_uniform_buf: wgpu::Buffer,
    pub(super) fallback_env_bg: wgpu::BindGroup,
    pub(super) tiles: BTreeMap<u64, GpuWaterTile>,
    upload_generation: u64,
    pub(super) slots: BTreeMap<ViewSlotId, SlotWaterGpu>,
}

impl Drop for WaterPassGpu {
    fn drop(&mut self) {
        self.dummy_uniform_buf.destroy();
    }
}

#[derive(Default)]
pub(super) struct WaterPassState {
    pub(super) gpu: Option<WaterPassGpu>,
}

pub(super) fn prepare(
    ctx: &mut MapContext,
    manager: &SharedWaterManager,
    slots: &SharedWaterSlotFrames,
) {
    let Some(slot) = ctx
        .world
        .resources
        .get::<CurrentViewSlot>()
        .and_then(|current| current.0)
    else {
        return;
    };
    let Ok(mut mgr) = manager.try_borrow_mut() else {
        return;
    };
    let Ok(slot_frames) = slots.try_borrow() else {
        return;
    };
    let frame = slot_frames.get(&slot).copied();
    let WaterGpuSyncBatch {
        clear,
        generation,
        evictions,
        uploads,
        mut drawn,
    } = mgr.take_gpu_sync(frame.is_some());

    if !drawn.is_empty() {
        sample_inland_heights(
            &mut drawn,
            ctx.world.resources.get::<TerrainCoverageIndex>(),
            &ctx.world.tiles,
        );
    }

    let has_stencil = ctx
        .renderer
        .settings
        .depth_texture_format
        .has_stencil_aspect();
    let Some(state) = ctx.world.resources.get_mut::<WaterPassState>() else {
        return;
    };
    let gpu = ensure_water_gpu(state, &ctx.renderer);
    let device = &ctx.renderer.device;
    let queue = &ctx.renderer.queue;

    if clear {
        gpu.tiles.clear();
    }
    sync_tiles(gpu, device, queue, evictions, uploads);
    let cutout_active = gpu.upload_slot(device, queue, slot, frame, &drawn, has_stencil);
    if let Some(slot_gpu) = gpu.slots.get_mut(&slot) {
        let view = frame
            .filter(|_| !slot_gpu.commands.is_empty())
            .and_then(|f| {
                gpu.spectrum
                    .prepare(queue.inner(), f.weather, f.elapsed_s, generation);
                super::mirror::view(&f, &mgr, &drawn, cutout_active)
            });
        super::mirror::prepare(
            device,
            queue,
            &mut gpu.mirror,
            &mut slot_gpu.reflection,
            view,
        );
    }
    if let Some(cutouts) = ctx.world.resources.get_mut::<WaterCutoutSlots>() {
        cutouts.active.insert(slot, cutout_active);
    }
}

pub(super) fn ensure_water_gpu<'a>(
    state: &'a mut WaterPassState,
    renderer: &Renderer,
) -> &'a mut WaterPassGpu {
    let Renderer {
        device,
        resources,
        settings,
        ..
    } = renderer;
    state.gpu.get_or_insert_with(|| {
        let samples = if resources.surface.is_multisampling_supported(settings.msaa) {
            settings.msaa
        } else {
            Msaa { samples: 1 }
        };
        WaterPassGpu::new(
            device,
            resources.surface.surface_format(),
            settings.depth_texture_format,
            samples.samples,
        )
    })
}

fn sync_tiles(
    gpu: &mut WaterPassGpu,
    device: &wgpu::Device,
    queue: &UploadQueue,
    evictions: Vec<u64>,
    uploads: Vec<(u64, DecodedWaterTile)>,
) {
    for evicted in evictions {
        gpu.tiles.remove(&evicted);
    }
    for (gpu_id, decoded) in uploads {
        gpu.upload_tile(device, queue, gpu_id, &decoded);
    }
}

fn sample_inland_heights(
    drawn: &mut [DrawnWaterTile],
    coverage: Option<&TerrainCoverageIndex>,
    world_tiles: &Tiles,
) {
    let Some(coverage) = coverage else {
        return;
    };
    for tile in drawn {
        let Some(sample) = tile.patch.inland_sample else {
            continue;
        };
        let lat_rad = sample.lat_rad;
        let mx = ((sample.lon_deg() + 180.0) / 360.0).rem_euclid(1.0);
        let sin_lat = lat_rad.sin().clamp(-0.999999, 0.999999);
        let my = (0.5 - ((1.0 + sin_lat) / (1.0 - sin_lat)).ln() / (4.0 * std::f64::consts::PI))
            .clamp(0.0, 1.0 - 1e-7);
        if let Some(h) = coverage.loaded_ground_cached(world_tiles, mx, my, DemDetail::Finest)
            && h.is_finite()
        {
            tile.elevation_m = Some(h);
        }
    }
}

impl WaterPassGpu {
    pub(super) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        depth_format: wgpu::TextureFormat,
        samples: u32,
    ) -> Self {
        let draw_layout = build_draw_layout(device);
        let env_layout = env_bind_group_layout(device, ATMO_UNIFORM_BYTES as u64);
        let spectrum = WaterSpectrumGpu::new(device);
        let shoreline = super::shoreline::ShorelinePass::new(device, &draw_layout);
        let samplers = Samplers::new(device);
        let dummy_uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("water dummy atmo uniform"),
            size: ATMO_UNIFORM_BYTES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let fallback_env_bg = Environment {
            uniform: &dummy_uniform_buf,
            scene: &spectrum.dummy_view,
            terrain: &spectrum.dummy_depth_view,
            cabin: &spectrum.dummy_depth_view,
            sky: &spectrum.dummy_view,
            weather: &spectrum.dummy_view,
            noise: &environment::empty_cloud_volume(device),
            cumulus: &crate::atmosphere::cumulus::CumulusMap::empty(device),
            shore: &shoreline.view,
            sun: &crate::atmosphere::sunlight::SunMap::empty(device),
            mountains: &crate::atmosphere::mountain_shade::empty(device),
            clouds: &spectrum.dummy_view,
            mirror: (&spectrum.dummy_view, &dummy_uniform_buf),
        }
        .bind(device, &env_layout, &spectrum.cascade_views, &samplers);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("osm water"),
            source: wgpu::ShaderSource::Wgsl(
                format!(
                    "const TARGET_ENCODES: bool = {};\n{SHADER}",
                    format.is_srgb()
                )
                .into(),
            ),
        });
        let cutout_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("osm water cutout"),
            bind_group_layouts: &[Some(&draw_layout)],
            immediate_size: 0,
        });
        let surface_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("osm water surface"),
            bind_group_layouts: &[Some(&draw_layout), Some(&env_layout)],
            immediate_size: 0,
        });
        let pipelines = build_pipelines(
            device,
            &cutout_layout,
            &surface_layout,
            &module,
            format,
            depth_format,
            samples,
        );
        Self {
            pipelines,
            draw_layout,
            env_layout,
            spectrum,
            shoreline,
            mirror: None,
            samplers,
            dummy_uniform_buf,
            fallback_env_bg,
            tiles: BTreeMap::new(),
            upload_generation: 0,
            slots: BTreeMap::new(),
        }
    }

    fn upload_tile(
        &mut self,
        device: &wgpu::Device,
        queue: &UploadQueue,
        gpu_id: u64,
        decoded: &DecodedWaterTile,
    ) {
        self.upload_generation = self.upload_generation.wrapping_add(1);
        if let Some(gpu_tile) = upload_water_tile(device, queue, decoded, self.upload_generation) {
            self.tiles.insert(gpu_id, gpu_tile);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn upload_slot(
        &mut self,
        device: &wgpu::Device,
        queue: &UploadQueue,
        slot: ViewSlotId,
        frame: Option<SlotWaterFrame>,
        drawn: &[DrawnWaterTile],
        has_stencil: bool,
    ) -> bool {
        if let Some(previous) = self.slots.get_mut(&slot) {
            previous.commands.clear();
            previous.google_cutout_active = false;
        }
        let Some(frame) = frame.filter(|_| !drawn.is_empty()) else {
            return false;
        };
        let cutout_active = frame.google_active && has_stencil;
        let total_slots = drawn
            .len()
            .saturating_mul(if cutout_active { 2 } else { 1 });
        let needed = (total_slots as u64).saturating_mul(DRAW_STRIDE);
        let stale = self.slots.get(&slot).is_none_or(|s| s.capacity < needed);
        if stale {
            let fresh = self.new_slot(device, needed);
            self.slots.insert(slot, fresh);
        }
        let Some(slot_gpu) = self.slots.get_mut(&slot) else {
            return false;
        };
        let Some(proj) = WaterProjection::from_stamp(&frame.stamp) else {
            return false;
        };
        slot_gpu.google_cutout_active = cutout_active;
        let atmo = atmosphere_colors(
            frame.sun_enu,
            frame.moon_enu,
            frame.daylight,
            frame.sun_visible_fraction,
            frame.weather,
        );
        let weather = frame.weather.sanitized();
        let byte_cap = total_slots.saturating_mul(DRAW_STRIDE as usize);
        if slot_gpu.scratch_uniforms.len() < byte_cap {
            slot_gpu.scratch_uniforms.resize(byte_cap, 0);
        }
        let draw_idx =
            pack_slot_draws(slot_gpu, drawn, &proj, &frame, atmo, weather, cutout_active);
        if draw_idx > 0 {
            let len = draw_idx.saturating_mul(DRAW_STRIDE as usize);
            if let Some(used) = slot_gpu.scratch_uniforms.get(..len) {
                queue.write_buffer(&slot_gpu.uniforms, 0, used);
            }
        }
        cutout_active && !slot_gpu.commands.is_empty()
    }

    fn new_slot(&self, device: &wgpu::Device, needed: u64) -> SlotWaterGpu {
        let capacity = needed.next_power_of_two().max(DRAW_STRIDE * 16);
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("osm water slot uniforms"),
            size: capacity,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("osm water slot"),
            layout: &self.draw_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniforms,
                    offset: 0,
                    size: NonZeroU64::new(DRAW_BYTES as u64),
                }),
            }],
        });
        SlotWaterGpu {
            bind_group,
            uniforms,
            capacity,
            scratch_uniforms: Vec::new(),
            google_cutout_active: false,
            commands: Vec::new(),
            reflection: None,
            environment: Default::default(),
        }
    }
}

fn build_draw_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("osm water draw"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: NonZeroU64::new(DRAW_BYTES as u64),
            },
            count: None,
        }],
    })
}
