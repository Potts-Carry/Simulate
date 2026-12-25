//! GPU pipelines, cached per-slot depth/backdrop views, and uniform buffers for
//! `WEATHER_WORLD_PASS` and `WEATHER_COCKPIT_PASS`.

use std::collections::BTreeMap;

use maplibre::{
    context::MapContext,
    headless::ViewSlotId,
    render::{
        Renderer, eventually::Eventually::Initialized, eye_covering::CurrentViewSlot,
        upload_queue::UploadQueue,
    },
};

use super::{
    SlotWeatherDraws, WeatherSlotFrame,
    rain_sim::{RAIN_H, RAIN_W, WindshieldRainSim},
};
use cloud_noise::{CloudNoiseGpu, create_cloud_noise_gpu};
use pipelines::{
    build_cockpit_mesh_triplet, build_cockpit_triplets, build_world_triplets,
    create_backdrop_layout, create_cloud_noise_layout, create_common_layout, create_depth_layout,
    create_dummy_binds,
};
use slot::{create_depth_bind, create_light_instance_buffer, create_slot_gpu, refresh_backdrop};

mod cloud_noise;
mod light_layer;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod light_tests;
mod pipelines;
mod slot;

#[cfg(test)]
pub(crate) use cloud_noise::{generate_detail_volume, generate_shape_volume};
#[cfg(test)]
pub(super) use light_layer::shader_source as light_resolve_shader_source;
#[cfg(test)]
pub(crate) use pipelines::{
    cockpit_mesh_shader_source, cockpit_shader_source, world_shader_source,
};

const WORLD_COMMON_WGSL: &str = include_str!("world_common.wgsl");
const WORLD_CLOUDS_WGSL: &str = include_str!("world_clouds.wgsl");
const WORLD_STORMS_WGSL: &str = include_str!("world_storms.wgsl");
const WORLD_FOG_LIGHTS_WGSL: &str = include_str!("world_fog_lights.wgsl");
const COCKPIT_PRECIP_WGSL: &str = include_str!("cockpit_precip.wgsl");
const COCKPIT_WINDSHIELD_WGSL: &str = include_str!("cockpit_windshield.wgsl");
const COCKPIT_WINDSHIELD_MESH_WGSL: &str = include_str!("cockpit_windshield_mesh.wgsl");

const PRECIP_STREAK_COUNT: u32 = 4_800;
/// Raindrops are far smaller than flakes and need more of them to read as a shower.
const RAIN_STREAK_COUNT: u32 = 15_000;

/// Depth-binding mode supported by a world shader module & pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WorldDepthMode {
    None,
    SingleSample,
    MultiSample,
}

#[derive(Clone)]
pub(super) struct CachedDepthBind {
    pub(super) mode: WorldDepthMode,
    pub(super) texture: wgpu::Texture,
    pub(super) bind_group: wgpu::BindGroup,
}

pub(super) struct CachedBackdrop {
    size: [u32; 2],
    format: wgpu::TextureFormat,
    pub(super) texture: wgpu::Texture,
    pub(super) bind_group: wgpu::BindGroup,
}

impl Drop for CachedBackdrop {
    fn drop(&mut self) {
        self.texture.destroy();
    }
}

pub(super) struct SlotWeatherGpu {
    pub(super) active: bool,
    pub(super) needs_cabin_depth: bool,
    pub(super) runway_light_count: u32,
    pub(super) light_instance_capacity: usize,
    pub(super) light_layer: Option<light_layer::LightLayer>,
    pub(super) light_instance_buf: wgpu::Buffer,
    pub(super) precip_instances: u32,
    pub(super) draw_windshield: bool,
    pub(super) uniform_buf: wgpu::Buffer,
    pub(super) common_bind_group: wgpu::BindGroup,
    pub(super) rain_sim: WindshieldRainSim,
    pub(super) rain_map_tex: wgpu::Texture,
    pub(super) rain_map_view: wgpu::TextureView,
    pub(super) depth_bind: Option<CachedDepthBind>,
    pub(super) backdrop: Option<CachedBackdrop>,
}

impl Drop for SlotWeatherGpu {
    fn drop(&mut self) {
        self.uniform_buf.destroy();
        self.light_instance_buf.destroy();
        self.rain_map_tex.destroy();
    }
}

pub(super) struct WeatherPassGpu {
    format: wgpu::TextureFormat,
    pub(super) world_no_depth: wgpu::RenderPipeline,
    pub(super) world_single_depth: wgpu::RenderPipeline,
    pub(super) world_msaa_depth: wgpu::RenderPipeline,
    pub(super) lights_no_depth: wgpu::RenderPipeline,
    pub(super) lights_single_depth: wgpu::RenderPipeline,
    pub(super) lights_msaa_depth: wgpu::RenderPipeline,
    pub(super) light_resolve: wgpu::RenderPipeline,
    pub(super) precip_no_depth: wgpu::RenderPipeline,
    pub(super) precip_single_depth: wgpu::RenderPipeline,
    pub(super) precip_msaa_depth: wgpu::RenderPipeline,
    pub(super) windshield_no_depth: wgpu::RenderPipeline,
    pub(super) windshield_single_depth: wgpu::RenderPipeline,
    pub(super) windshield_msaa_depth: wgpu::RenderPipeline,
    pub(super) windshield_mesh_no_depth: wgpu::RenderPipeline,
    pub(super) windshield_mesh_single_depth: wgpu::RenderPipeline,
    pub(super) windshield_mesh_msaa_depth: wgpu::RenderPipeline,
    common_layout: wgpu::BindGroupLayout,
    depth_single_layout: wgpu::BindGroupLayout,
    depth_msaa_layout: wgpu::BindGroupLayout,
    backdrop_layout: wgpu::BindGroupLayout,
    backdrop_sampler: wgpu::Sampler,
    dummy_depth: wgpu::Texture,
    pub(super) dummy_depth_bind: wgpu::BindGroup,
    pub(super) clear_transmittance: wgpu::BindGroup,
    pub(super) dummy_backdrop_bind: wgpu::BindGroup,
    dummy_backdrop: wgpu::Texture,
    dummy_rain: wgpu::Texture,
    pub(super) cloud_noise: CloudNoiseGpu,
    pub(super) slots: BTreeMap<ViewSlotId, SlotWeatherGpu>,
}

impl Drop for WeatherPassGpu {
    fn drop(&mut self) {
        self.dummy_depth.destroy();
        self.dummy_backdrop.destroy();
        self.dummy_rain.destroy();
    }
}

#[derive(Default)]
pub(super) struct WeatherPassState {
    /// Whether to build the pipelines with the first frame, behind the loading screen,
    /// instead of when the weather first turns, which stops the picture in flight.
    pub(super) early: bool,
    pub(super) gpu: Option<WeatherPassGpu>,
}

pub(super) fn prepare(ctx: &mut MapContext, draws: &SlotWeatherDraws) {
    let Some(slot) = ctx
        .world
        .resources
        .get::<CurrentViewSlot>()
        .and_then(|c| c.0)
    else {
        return;
    };
    let Ok(frames) = draws.try_borrow() else {
        return;
    };
    let frame = frames.get(&slot);
    let is_clear = frame.is_none_or(|f| f.weather.is_clear());
    let Some(state) = ctx.world.resources.get_mut::<WeatherPassState>() else {
        return;
    };
    if is_clear && state.gpu.is_none() && !state.early {
        return;
    }
    let Renderer {
        device,
        queue,
        resources,
        settings,
        ..
    } = &ctx.renderer;
    let color_format = resources.surface.surface_format();
    let gpu = state.gpu.get_or_insert_with(|| {
        WeatherPassGpu::new(device, queue, color_format, settings.depth_texture_format)
    });
    if let Some(frame) = frame.filter(|_| !is_clear) {
        let depth_tex = match &resources.depth_texture {
            Initialized(t) => Some(t.texture()),
            _ => None,
        };
        let target_tex = match &resources.render_target {
            Initialized(v) => Some(v.texture()),
            _ => None,
        };
        gpu.upload_slot(device, queue, slot, frame, depth_tex, target_tex);
    } else if let Some(slot_gpu) = gpu.slots.get_mut(&slot) {
        slot_gpu.active = false;
    }
}

impl WeatherPassGpu {
    pub(super) fn bind_transmittance(
        &self,
        device: &wgpu::Device,
        view: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        pipelines::bind_transmittance(device, &self.lights_no_depth, view)
    }

    fn new(
        device: &wgpu::Device,
        queue: &UploadQueue,
        format: wgpu::TextureFormat,
        depth_format: wgpu::TextureFormat,
    ) -> Self {
        let common_layout = create_common_layout(device);
        let depth_single_layout = create_depth_layout(device, false);
        let depth_msaa_layout = create_depth_layout(device, true);
        let backdrop_layout = create_backdrop_layout(device);
        let cloud_noise_layout = create_cloud_noise_layout(device);
        let cloud_noise = create_cloud_noise_gpu(device, queue, &cloud_noise_layout);
        let backdrop_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("weather backdrop sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let (world, lights) = build_world_triplets(
            device,
            format,
            &common_layout,
            &depth_single_layout,
            &depth_msaa_layout,
            &cloud_noise_layout,
        );
        let (precip, windshield) = build_cockpit_triplets(
            device,
            format,
            &common_layout,
            &backdrop_layout,
            &depth_single_layout,
            &depth_msaa_layout,
        );
        let usd_draw_layout = crate::usd_pass::create_draw_bind_group_layout(device);
        let mesh = build_cockpit_mesh_triplet(
            device,
            format,
            &common_layout,
            &backdrop_layout,
            &depth_single_layout,
            &depth_msaa_layout,
            &usd_draw_layout,
        );
        Self::from_parts(
            device,
            format,
            depth_format,
            world,
            lights,
            precip,
            windshield,
            mesh,
            common_layout,
            depth_single_layout,
            depth_msaa_layout,
            backdrop_layout,
            backdrop_sampler,
            cloud_noise,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn from_parts(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        depth_format: wgpu::TextureFormat,
        [world_no_depth, world_single_depth, world_msaa_depth]: [wgpu::RenderPipeline; 3],
        [lights_no_depth, lights_single_depth, lights_msaa_depth]: [wgpu::RenderPipeline; 3],
        [precip_no_depth, precip_single_depth, precip_msaa_depth]: [wgpu::RenderPipeline; 3],
        [
            windshield_no_depth,
            windshield_single_depth,
            windshield_msaa_depth,
        ]: [wgpu::RenderPipeline; 3],
        [
            windshield_mesh_no_depth,
            windshield_mesh_single_depth,
            windshield_mesh_msaa_depth,
        ]: [wgpu::RenderPipeline; 3],
        common_layout: wgpu::BindGroupLayout,
        depth_single_layout: wgpu::BindGroupLayout,
        depth_msaa_layout: wgpu::BindGroupLayout,
        backdrop_layout: wgpu::BindGroupLayout,
        backdrop_sampler: wgpu::Sampler,
        cloud_noise: CloudNoiseGpu,
    ) -> Self {
        let (dummy_depth, dummy_depth_bind, dummy_backdrop, dummy_rain, dummy_backdrop_bind) =
            create_dummy_binds(
                device,
                format,
                depth_format,
                &depth_single_layout,
                &backdrop_layout,
            );
        let clear_transmittance = pipelines::clear_transmittance(device, &lights_no_depth);
        Self {
            format,
            clear_transmittance,
            world_no_depth,
            world_single_depth,
            world_msaa_depth,
            lights_no_depth,
            lights_single_depth,
            lights_msaa_depth,
            light_resolve: light_layer::resolve_pipeline(
                device,
                format,
                &common_layout,
                &backdrop_layout,
            ),
            precip_no_depth,
            precip_single_depth,
            precip_msaa_depth,
            windshield_no_depth,
            windshield_single_depth,
            windshield_msaa_depth,
            windshield_mesh_no_depth,
            windshield_mesh_single_depth,
            windshield_mesh_msaa_depth,
            common_layout,
            depth_single_layout,
            depth_msaa_layout,
            backdrop_layout,
            backdrop_sampler,
            dummy_depth,
            dummy_depth_bind,
            dummy_backdrop_bind,
            dummy_backdrop,
            dummy_rain,
            cloud_noise,
            slots: BTreeMap::new(),
        }
    }

    /// A resize or slot switch can replace the attachment after preparation.
    /// Use the current texture even if its dimensions and sample count match.
    pub(super) fn draw_depth<'a>(
        &self,
        device: &wgpu::Device,
        slot: &'a SlotWeatherGpu,
        texture: &wgpu::Texture,
    ) -> Option<std::borrow::Cow<'a, CachedDepthBind>> {
        if let Some(cached) = slot.depth_bind.as_ref().filter(|db| db.texture == *texture) {
            return Some(std::borrow::Cow::Borrowed(cached));
        }
        create_depth_bind(
            device,
            texture,
            &self.depth_single_layout,
            &self.depth_msaa_layout,
        )
        .map(std::borrow::Cow::Owned)
    }

    fn upload_slot(
        &mut self,
        device: &wgpu::Device,
        queue: &UploadQueue,
        slot: ViewSlotId,
        frame: &WeatherSlotFrame,
        depth_tex: Option<&wgpu::Texture>,
        target_tex: Option<&wgpu::Texture>,
    ) {
        let slot_gpu = self.slots.entry(slot).or_insert_with(|| {
            create_slot_gpu(device, &self.common_layout, &self.backdrop_sampler)
        });

        slot_gpu.active = !frame.weather.is_clear();
        slot_gpu.needs_cabin_depth = frame.weather.is_cockpit_view;
        upload_light_instances(
            device,
            queue,
            slot_gpu,
            frame,
            &self.backdrop_layout,
            self.format,
        );
        slot_gpu.precip_instances =
            if frame.weather.precip_kind > 0 && frame.weather.precip_rate_mm_h > 0.05 {
                let rate = (frame.weather.precip_rate_mm_h / 32.0).clamp(0.0, 1.0);
                let most = if matches!(frame.weather.precip_kind, 1 | 2) {
                    RAIN_STREAK_COUNT
                } else {
                    PRECIP_STREAK_COUNT
                };
                (most as f32 * (0.25 + 0.75 * rate.sqrt())) as u32
            } else {
                0
            };
        slot_gpu.draw_windshield = needs_windshield(frame);
        queue.write_buffer(&slot_gpu.uniform_buf, 0, &frame.uniform);
        if slot_gpu.draw_windshield {
            slot_gpu
                .rain_sim
                .step_and_rasterize(&frame.weather.windshield, frame.weather.sim_time_s);
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &slot_gpu.rain_map_tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                slot_gpu.rain_sim.rgba_bytes(),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some((RAIN_W * 4) as u32),
                    rows_per_image: Some(RAIN_H as u32),
                },
                wgpu::Extent3d {
                    width: RAIN_W as u32,
                    height: RAIN_H as u32,
                    depth_or_array_layers: 1,
                },
            );
        }

        if slot_gpu.depth_bind.as_ref().map(|db| &db.texture) != depth_tex {
            slot_gpu.depth_bind = depth_tex.and_then(|dtex| {
                create_depth_bind(
                    device,
                    dtex,
                    &self.depth_single_layout,
                    &self.depth_msaa_layout,
                )
            });
        }
        if slot_gpu.draw_windshield
            && let Some(ttex) = target_tex
            && ttex.usage().contains(wgpu::TextureUsages::COPY_SRC)
        {
            refresh_backdrop(device, slot_gpu, ttex, &self.backdrop_layout);
        }
    }
}

fn needs_windshield(frame: &WeatherSlotFrame) -> bool {
    let ws = &frame.weather.windshield;
    let has_glass_fx = ws.wetness > 0.01
        || frame.weather.windshield_wetness > 0.01
        || ws.rime_frost > 0.01
        || frame.weather.windshield_frost > 0.01
        || ws.glaze_ice > 0.01
        || (ws.equipment.has_clear_view_screen && ws.clear_view_screen)
        || (ws.equipment.has_wiper
            && (ws.wiper_wake_strength > 0.02 || ws.wiper_sweep_norm > 0.01));
    frame.weather.is_cockpit_view && has_glass_fx
}

fn upload_light_instances(
    device: &wgpu::Device,
    queue: &UploadQueue,
    slot_gpu: &mut SlotWeatherGpu,
    frame: &WeatherSlotFrame,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) {
    let light_instances = &frame.runway_light_instances;
    let [_, _, width, height] = frame.light_rect;
    if light_instances.is_empty() || width == 0 || height == 0 {
        slot_gpu.runway_light_count = 0;
        return;
    }
    light_layer::LightLayer::prepare(
        device,
        layout,
        &mut slot_gpu.light_layer,
        format,
        frame.light_rect,
    );
    slot_gpu.runway_light_count = u32::try_from(light_instances.len()).unwrap_or(0);
    if light_instances.len() > slot_gpu.light_instance_capacity {
        let next_cap = light_instances.len().next_power_of_two();
        slot_gpu.light_instance_buf.destroy();
        slot_gpu.light_instance_buf = create_light_instance_buffer(device, next_cap);
        slot_gpu.light_instance_capacity = next_cap;
    }
    queue.write_buffer(
        &slot_gpu.light_instance_buf,
        0,
        bytemuck::cast_slice(light_instances),
    );
}
