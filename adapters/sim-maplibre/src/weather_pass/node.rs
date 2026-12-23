//! Draw-graph nodes for post-`TRANSLUCENT_PASS` `WEATHER_WORLD_PASS` (depth-aware clouds,
//! storms, hurricane eyewall, Beer-Lambert fog, and runway lights behind the sky) and
//! `WEATHER_COCKPIT_PASS` (depth-tested precipitation and aircraft-locked optically refractive
//! cockpit windshield).

use maplibre::{
    render::{
        RenderResources,
        eventually::Eventually::Initialized,
        eye_covering::CurrentViewSlot,
        graph::{Node, RenderContext},
    },
    tcs::world::World,
};

use crate::usd_pass::UsdPassState;

use super::{
    WEATHER_COCKPIT_PASS, WEATHER_WORLD_PASS,
    gpu::{CachedDepthBind, SlotWeatherGpu, WeatherPassGpu, WeatherPassState, WorldDepthMode},
};

pub(super) struct WeatherWorldPassNode;
pub(super) struct WeatherCockpitPassNode;

fn active_slot_gpu(
    world: &World,
) -> Option<(
    maplibre::headless::ViewSlotId,
    &WeatherPassGpu,
    &SlotWeatherGpu,
)> {
    let slot = world.resources.get::<CurrentViewSlot>().and_then(|c| c.0)?;
    let gpu = world
        .resources
        .get::<WeatherPassState>()
        .and_then(|s| s.gpu.as_ref())?;
    let slot_gpu = gpu.slots.get(&slot).filter(|s| s.active)?;
    Some((slot, gpu, slot_gpu))
}

fn matching_depth_bind<'a>(
    device: &wgpu::Device,
    state: &RenderResources,
    gpu: &WeatherPassGpu,
    slot_gpu: &'a SlotWeatherGpu,
) -> Option<std::borrow::Cow<'a, CachedDepthBind>> {
    let Initialized(dt) = &state.depth_texture else {
        return None;
    };
    gpu.draw_depth(device, slot_gpu, dt.texture())
}

fn prepare_backdrop_bg<'a>(
    encoder: &mut wgpu::CommandEncoder,
    render_target: &wgpu::TextureView,
    slot_gpu: &'a SlotWeatherGpu,
    gpu: &'a WeatherPassGpu,
) -> &'a wgpu::BindGroup {
    let rt_tex = render_target.texture();
    if slot_gpu.draw_windshield
        && rt_tex.usage().contains(wgpu::TextureUsages::COPY_SRC)
        && let Some(bd) = slot_gpu.backdrop.as_ref()
        && bd.texture.width() == rt_tex.width()
        && bd.texture.height() == rt_tex.height()
        && bd.texture.format() == rt_tex.format()
    {
        encoder.copy_texture_to_texture(
            rt_tex.as_image_copy(),
            bd.texture.as_image_copy(),
            wgpu::Extent3d {
                width: rt_tex.width(),
                height: rt_tex.height(),
                depth_or_array_layers: 1,
            },
        );
        &bd.bind_group
    } else {
        &gpu.dummy_backdrop_bind
    }
}

impl Node for WeatherWorldPassNode {
    fn run(&self, render_context: &mut RenderContext, state: &RenderResources, world: &World) {
        let Some((slot, gpu, slot_gpu)) = active_slot_gpu(world) else {
            return;
        };
        let Initialized(render_target) = &state.render_target else {
            return;
        };
        // The OTW graph already integrated the full field in HDR. Sensor views
        // have no atmospheric target and still need the standalone world shader.
        let atmosphere = world
            .resources
            .get::<crate::atmosphere::gpu::AtmosphereState>()
            .and_then(|state| state.gpu.as_ref())
            .and_then(|atmo| atmo.slots.get(&slot))
            .filter(|target| target.active && target.atmosphere_enabled);
        let has_lights = slot_gpu.runway_light_count > 0;
        if atmosphere.is_some() && !has_lights {
            return;
        }
        let depth = matching_depth_bind(render_context.device, state, gpu, slot_gpu);
        let (world_pipe, depth_bg) = match depth.as_deref() {
            Some(db) if db.mode == WorldDepthMode::MultiSample => {
                (&gpu.world_msaa_depth, &db.bind_group)
            }
            Some(db) => (&gpu.world_single_depth, &db.bind_group),
            None => (&gpu.world_no_depth, &gpu.dummy_depth_bind),
        };
        let encoder = &mut render_context.command_encoder;
        if atmosphere.is_none() {
            let mut pass = begin_resolved_pass(encoder, WEATHER_WORLD_PASS, render_target);
            pass.set_bind_group(0, &slot_gpu.common_bind_group, &[]);
            pass.set_bind_group(1, depth_bg, &[]);
            pass.set_bind_group(2, &gpu.cloud_noise.bind_group, &[]);
            pass.set_pipeline(world_pipe);
            pass.draw(0..3, 0..1);
        }
        if has_lights {
            let visibility = atmosphere
                .and_then(|target| {
                    target.light_visibility(|view| {
                        gpu.bind_transmittance(render_context.device, view)
                    })
                })
                .unwrap_or(&gpu.clear_transmittance);
            draw_lights(
                encoder,
                render_target,
                gpu,
                slot_gpu,
                depth.as_deref(),
                visibility,
            );
        }
    }
}

/// Accumulate lamp irradiance and transfer it back to the resolved scene.
pub(super) fn draw_lights(
    encoder: &mut wgpu::CommandEncoder,
    target: &wgpu::TextureView,
    gpu: &WeatherPassGpu,
    slot: &SlotWeatherGpu,
    binding: Option<&CachedDepthBind>,
    transmittance: &wgpu::BindGroup,
) {
    let (pipeline, depth) = match binding {
        Some(db) if db.mode == WorldDepthMode::MultiSample => {
            (&gpu.lights_msaa_depth, &db.bind_group)
        }
        Some(db) => (&gpu.lights_single_depth, &db.bind_group),
        // Without cabin depth, an unmasked quad would paint over the aircraft.
        None if slot.needs_cabin_depth => return,
        None => (&gpu.lights_no_depth, &gpu.dummy_depth_bind),
    };
    let Some(layer) = &slot.light_layer else {
        return;
    };
    let [x, y, width, height] = layer.rect;
    let texture = target.texture();
    if width == 0
        || height == 0
        || x + width > texture.width()
        || y + height > texture.height()
        || !texture.usage().contains(wgpu::TextureUsages::COPY_SRC)
    {
        return;
    }
    // MapLibre uses an unorm attachment containing encoded sRGB. Both camera
    // and cockpit views accumulate in the same linear space before transfer.
    encoder.copy_texture_to_texture(
        wgpu::TexelCopyTextureInfo {
            origin: wgpu::Origin3d { x, y, z: 0 },
            ..texture.as_image_copy()
        },
        layer.scene.as_image_copy(),
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("linear runway lamps"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &layer.emission,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_viewport(0.0, 0.0, width as f32, height as f32, 0.0, 1.0);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &slot.common_bind_group, &[]);
        pass.set_bind_group(1, depth, &[]);
        pass.set_bind_group(2, transmittance, &[]);
        pass.set_vertex_buffer(0, slot.light_instance_buf.slice(..));
        pass.draw(0..6, 0..slot.runway_light_count);
    }
    let mut pass = begin_resolved_pass(encoder, "resolve runway lamps", target);
    pass.set_scissor_rect(x, y, width, height);
    pass.set_pipeline(&gpu.light_resolve);
    pass.set_bind_group(0, &slot.common_bind_group, &[]);
    pass.set_bind_group(1, &layer.bind, &[]);
    pass.draw(0..3, 0..1);
}

impl Node for WeatherCockpitPassNode {
    fn run(&self, render_context: &mut RenderContext, state: &RenderResources, world: &World) {
        let Some((slot, gpu, slot_gpu)) = active_slot_gpu(world) else {
            return;
        };
        if slot_gpu.precip_instances == 0 && !slot_gpu.draw_windshield {
            return;
        }
        let Initialized(render_target) = &state.render_target else {
            return;
        };
        let depth = matching_depth_bind(render_context.device, state, gpu, slot_gpu);
        let (precip_pipe, windshield_pipe, windshield_mesh_pipe, depth_bg) = match depth.as_deref()
        {
            Some(db) if db.mode == WorldDepthMode::MultiSample => (
                &gpu.precip_msaa_depth,
                &gpu.windshield_msaa_depth,
                &gpu.windshield_mesh_msaa_depth,
                &db.bind_group,
            ),
            Some(db) => (
                &gpu.precip_single_depth,
                &gpu.windshield_single_depth,
                &gpu.windshield_mesh_single_depth,
                &db.bind_group,
            ),
            None => (
                &gpu.precip_no_depth,
                &gpu.windshield_no_depth,
                &gpu.windshield_mesh_no_depth,
                &gpu.dummy_depth_bind,
            ),
        };
        let encoder = &mut render_context.command_encoder;
        // Rain falls outside the glass. Draw it first, so wet glass refracts it too
        // instead of painting a rainless copy of the scene over it.
        if slot_gpu.precip_instances > 0 {
            let mut pass = begin_resolved_pass(encoder, "falling precipitation", render_target);
            pass.set_bind_group(0, &slot_gpu.common_bind_group, &[]);
            pass.set_bind_group(1, &gpu.dummy_backdrop_bind, &[]);
            pass.set_bind_group(2, depth_bg, &[]);
            pass.set_pipeline(precip_pipe);
            pass.draw(0..6, 0..slot_gpu.precip_instances);
        }
        if slot_gpu.draw_windshield {
            let backdrop_bg = prepare_backdrop_bg(encoder, render_target, slot_gpu, gpu);
            let mut pass = begin_resolved_pass(encoder, WEATHER_COCKPIT_PASS, render_target);
            pass.set_bind_group(0, &slot_gpu.common_bind_group, &[]);
            pass.set_bind_group(1, backdrop_bg, &[]);
            pass.set_bind_group(2, depth_bg, &[]);
            draw_windshield_layer(
                &mut pass,
                world,
                slot,
                windshield_pipe,
                windshield_mesh_pipe,
            );
        }
    }
}

fn draw_windshield_layer<'a>(
    pass: &mut wgpu::RenderPass<'a>,
    world: &'a World,
    slot: maplibre::headless::ViewSlotId,
    windshield_pipe: &'a wgpu::RenderPipeline,
    windshield_mesh_pipe: &'a wgpu::RenderPipeline,
) {
    let usd_gpu = world
        .resources
        .get::<UsdPassState>()
        .and_then(|s| s.gpu.as_ref());
    let usd_slot = usd_gpu.and_then(|g| g.slots.get(&slot));
    let has_3d_glass = usd_slot.is_some_and(|s| s.commands.iter().any(|c| c.exterior_windshield));
    if let (Some(usd_gpu), Some(usd_slot), true) = (usd_gpu, usd_slot, has_3d_glass) {
        pass.set_pipeline(windshield_mesh_pipe);
        for cmd in usd_slot.commands.iter().filter(|c| c.exterior_windshield) {
            let Some(Some(mesh)) = usd_gpu
                .meshes
                .get(&cmd.asset)
                .and_then(|meshes| meshes.get(cmd.part_index))
            else {
                continue;
            };
            pass.set_bind_group(3, &usd_slot.bind_group, &[cmd.offset]);
            pass.set_vertex_buffer(0, mesh.vertices.slice(..));
            pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.count, 0, 0..1);
        }
    } else {
        pass.set_pipeline(windshield_pipe);
        pass.draw(0..3, 0..1);
    }
}

fn begin_resolved_pass<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    label: &'static str,
    render_target: &'e wgpu::TextureView,
) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        multiview_mask: None,
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            depth_slice: None,
            view: render_target,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
    })
}
