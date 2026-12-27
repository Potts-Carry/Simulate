//! Draw-graph nodes issuing the OSM water cutout and PBR surface passes on OTW view slots.

use maplibre::{
    render::{
        RenderResources,
        eventually::Eventually::Initialized,
        eye_covering::CurrentViewSlot,
        graph::{Node, RenderContext},
        resource::Texture,
    },
    tcs::world::World,
};

use super::{OSM_WATER_CUTOUT_PASS, OSM_WATER_SURFACE_PASS, gpu::WaterPassState};

pub(super) struct OsmWaterCutoutNode;

impl Node for OsmWaterCutoutNode {
    fn has_active_work(&self, state: &RenderResources, world: &World) -> bool {
        let Initialized(depth_texture) = &state.depth_texture else {
            return false;
        };
        if !depth_texture.texture().format().has_stencil_aspect() {
            return false;
        }
        let Some(slot) = world
            .resources
            .get::<CurrentViewSlot>()
            .and_then(|current| current.0)
        else {
            return false;
        };
        world
            .resources
            .get::<WaterPassState>()
            .and_then(|pass| pass.gpu.as_ref())
            .and_then(|gpu| gpu.slots.get(&slot))
            .is_some_and(|s| s.google_cutout_active && !s.commands.is_empty())
    }

    fn run(&self, render_context: &mut RenderContext, state: &RenderResources, world: &World) {
        let Some(slot) = world
            .resources
            .get::<CurrentViewSlot>()
            .and_then(|current| current.0)
        else {
            return;
        };
        let Some(gpu) = world
            .resources
            .get::<WaterPassState>()
            .and_then(|pass| pass.gpu.as_ref())
        else {
            return;
        };
        let Some(cutout_pipeline) = gpu.pipelines.cutout.as_ref() else {
            return;
        };
        let Some(slot_gpu) = gpu
            .slots
            .get(&slot)
            .filter(|s| s.google_cutout_active && !s.commands.is_empty())
        else {
            return;
        };
        let Initialized(depth_texture) = &state.depth_texture else {
            return;
        };
        let mut pass =
            render_context
                .command_encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    multiview_mask: None,
                    label: Some(OSM_WATER_CUTOUT_PASS),
                    color_attachments: &[],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: depth_texture,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(0.0),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(0),
                            store: wgpu::StoreOp::Store,
                        }),
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
        if let Some(bridge_pipe) = gpu.pipelines.bridge_stencil.as_ref() {
            draw_bridge_stencils(&mut pass, bridge_pipe, slot_gpu, gpu, true);
        }
        pass.set_pipeline(cutout_pipeline);
        pass.set_stencil_reference(1);
        for cmd in &slot_gpu.commands {
            let Some(offset) = cmd.cutout_offset else {
                continue;
            };
            let Some(tile) = gpu.tiles.get(&cmd.gpu_id) else {
                continue;
            };
            pass.set_bind_group(0, &slot_gpu.bind_group, &[offset]);
            pass.set_vertex_buffer(0, tile.vertices.slice(..));
            pass.set_index_buffer(tile.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(cmd.indices.clone(), 0, 0..1);
        }
    }
}

pub(super) struct OsmWaterSurfaceNode;

impl Node for OsmWaterSurfaceNode {
    fn has_active_work(&self, _resources: &RenderResources, world: &World) -> bool {
        let Some(slot) = world
            .resources
            .get::<CurrentViewSlot>()
            .and_then(|current| current.0)
        else {
            return false;
        };
        world
            .resources
            .get::<WaterPassState>()
            .and_then(|pass| pass.gpu.as_ref())
            .and_then(|gpu| gpu.slots.get(&slot))
            .is_some_and(|s| !s.commands.is_empty())
    }

    fn run(&self, render_context: &mut RenderContext, state: &RenderResources, world: &World) {
        let Some(slot) = world
            .resources
            .get::<CurrentViewSlot>()
            .and_then(|current| current.0)
        else {
            return;
        };
        let Some(gpu) = world
            .resources
            .get::<WaterPassState>()
            .and_then(|pass| pass.gpu.as_ref())
        else {
            return;
        };
        let Some(slot_gpu) = gpu.slots.get(&slot).filter(|s| !s.commands.is_empty()) else {
            return;
        };
        let (
            Initialized(render_target),
            Initialized(multisampling_texture),
            Initialized(depth_texture),
        ) = (
            &state.render_target,
            &state.multisampling_texture,
            &state.depth_texture,
        )
        else {
            return;
        };
        let has_stencil = depth_texture.texture().format().has_stencil_aspect();
        let use_cutout =
            slot_gpu.google_cutout_active && has_stencil && gpu.pipelines.surface_cutout.is_some();
        gpu.spectrum
            .record_passes(&mut render_context.command_encoder);
        let stencil = StencilPlan::select(has_stencil, use_cutout, || {
            slot_gpu.commands.iter().any(|cmd| {
                gpu.tiles
                    .get(&cmd.gpu_id)
                    .and_then(|tile| tile.bridges())
                    .is_some()
            })
        });
        if stencil == StencilPlan::Bridges {
            run_esri_bridge_stencil_pass(
                &mut render_context.command_encoder,
                depth_texture,
                gpu,
                slot_gpu,
            );
        }
        let env_bg = capture_and_bind(render_context, gpu, world, slot);
        let mut pass = begin_surface_pass(
            &mut render_context.command_encoder,
            render_target,
            multisampling_texture.as_ref(),
            depth_texture,
            stencil,
            !crate::usd_pass::resolves_scene(world),
        );
        pass.set_bind_group(1, env_bg.as_ref().unwrap_or(&gpu.fallback_env_bg), &[]);
        draw_surfaces(&mut pass, gpu, slot_gpu, use_cutout, has_stencil);
        if env_bg.is_some() && !use_cutout {
            draw_spray(&mut pass, gpu, slot_gpu);
        }
    }
}

fn draw_surfaces(
    pass: &mut wgpu::RenderPass<'_>,
    gpu: &super::gpu::WaterPassGpu,
    slot_gpu: &super::gpu::SlotWaterGpu,
    use_cutout: bool,
    has_stencil: bool,
) {
    let pipeline = if use_cutout {
        gpu.pipelines
            .surface_cutout
            .as_ref()
            .unwrap_or(&gpu.pipelines.surface_esri)
    } else {
        &gpu.pipelines.surface_esri
    };

    let mut previous_cutout = None;
    for cmd in &slot_gpu.commands {
        let Some(tile) = gpu.tiles.get(&cmd.gpu_id) else {
            continue;
        };
        // Only ocean draws have a sea-level stencil. Inland lakes
        // still use the elevation-tested pass on photogrammetry views.
        let sea_cutout = use_cutout && cmd.cutout_offset.is_some();
        if previous_cutout != Some(sea_cutout) {
            pass.set_pipeline(if sea_cutout {
                pipeline
            } else {
                &gpu.pipelines.surface_esri
            });
            if has_stencil {
                pass.set_stencil_reference(u32::from(sea_cutout));
            }
            previous_cutout = Some(sea_cutout);
        }
        pass.set_bind_group(0, &slot_gpu.bind_group, &[cmd.surface_offset]);
        pass.set_vertex_buffer(0, tile.vertices.slice(..));
        pass.set_index_buffer(tile.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(cmd.indices.clone(), 0, 0..1);
    }
}

// The water depth is complete before the transparent spray draws. Ocean
// polygons in a tile share one patch, so each source stream is drawn once.
fn draw_spray(
    pass: &mut wgpu::RenderPass<'_>,
    gpu: &super::gpu::WaterPassGpu,
    slot: &super::gpu::SlotWaterGpu,
) {
    let mut bound = false;
    for cmd in &slot.commands {
        if cmd.shore.is_none() || !cmd.spray {
            continue;
        }
        let Some((sources, count)) = gpu.tiles.get(&cmd.gpu_id).and_then(|t| t.spray.as_ref())
        else {
            continue;
        };
        if !bound {
            pass.set_pipeline(&gpu.pipelines.spray);
            bound = true;
        }
        pass.set_bind_group(0, &slot.bind_group, &[cmd.surface_offset]);
        pass.set_vertex_buffer(0, sources.slice(..));
        // Six differently timed puffs per launch point, two triangles each.
        pass.draw(0..36, 0..*count);
    }
}

fn run_esri_bridge_stencil_pass(
    encoder: &mut wgpu::CommandEncoder,
    depth_texture: &Texture,
    gpu: &super::gpu::WaterPassGpu,
    slot_gpu: &super::gpu::SlotWaterGpu,
) {
    let mut pre_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        multiview_mask: None,
        label: Some("osm_water_bridge_stencil_prepass"),
        color_attachments: &[],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth_texture,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(0),
                store: wgpu::StoreOp::Store,
            }),
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
    });
    if let Some(bridge_pipe) = gpu.pipelines.bridge_stencil.as_ref() {
        draw_bridge_stencils(&mut pre_pass, bridge_pipe, slot_gpu, gpu, false);
    }
}

fn draw_bridge_stencils<'a>(
    pass: &mut wgpu::RenderPass<'a>,
    bridge_pipe: &'a wgpu::RenderPipeline,
    slot_gpu: &'a super::gpu::SlotWaterGpu,
    gpu: &'a super::gpu::WaterPassGpu,
    cutout_mode: bool,
) {
    pass.set_pipeline(bridge_pipe);
    pass.set_stencil_reference(2);
    let mut last_tile = None;
    for cmd in &slot_gpu.commands {
        if last_tile == Some(cmd.gpu_id) {
            continue;
        }
        last_tile = Some(cmd.gpu_id);
        let Some(offset) = (if cutout_mode {
            cmd.cutout_offset
        } else {
            Some(cmd.surface_offset)
        }) else {
            continue;
        };
        let Some(tile) = gpu.tiles.get(&cmd.gpu_id) else {
            continue;
        };
        if let Some((bv, bi, count)) = tile.bridges() {
            pass.set_bind_group(0, &slot_gpu.bind_group, &[offset]);
            pass.set_vertex_buffer(0, bv.slice(..));
            pass.set_index_buffer(bi.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..count, 0, 0..1);
        }
    }
}

fn capture_and_bind(
    ctx: &mut RenderContext,
    gpu: &super::gpu::WaterPassGpu,
    world: &World,
    slot: maplibre::headless::ViewSlotId,
) -> Option<wgpu::BindGroup> {
    let atmo_gpu = world
        .resources
        .get::<crate::atmosphere::gpu::AtmosphereState>()?
        .gpu
        .as_ref()?;
    let target = atmo_gpu.slots.get(&slot).filter(|t| t.active)?;
    let water = gpu.slots.get(&slot)?;
    let [prev, _] = target.cloud_history();
    let clouds = if target.history_valid {
        prev
    } else {
        &gpu.spectrum.dummy_view
    };
    // The shared mirror image is overwritten for every eye, even on a cache hit.
    let mirror = gpu
        .mirror
        .as_ref()
        .zip(water.reflection.as_ref())
        .and_then(|(mirror, view)| mirror.capture(ctx, world, slot, view))
        .unwrap_or((&gpu.spectrum.dummy_view, &gpu.dummy_uniform_buf));
    let cabin = if crate::usd_pass::cabin_silhouette(ctx, world, &target.scene_depth_view) {
        &target.scene_depth_view
    } else {
        &gpu.spectrum.dummy_depth_view
    };
    let environment = super::gpu::environment::Environment {
        cabin,
        mirror,
        uniform: &target.uniform_buffer,
        scene: &target.scene_pre_water_view,
        terrain: &target.terrain_depth_view,
        sky: &atmo_gpu.luts.skyview_view,
        weather: &atmo_gpu.noise.weather_2d_view,
        noise: &atmo_gpu.noise.base_3d_view,
        cumulus: &target.cumulus.map,
        shore: &gpu.shoreline.view,
        sun: atmo_gpu.sunlight(target),
        mountains: crate::atmosphere::mountain_shade::tables(world, slot)?,
        clouds,
    };
    Some(water.environment.get(
        ctx.device,
        gpu,
        &environment,
        target.history_valid.then_some(target.history_write_idx),
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StencilPlan {
    Absent,
    Cutout,
    Bridges,
    Clear,
}

impl StencilPlan {
    fn select(stencil: bool, cutout: bool, bridges: impl FnOnce() -> bool) -> Self {
        if !stencil {
            Self::Absent
        } else if cutout {
            Self::Cutout
        } else if bridges() {
            Self::Bridges
        } else {
            Self::Clear
        }
    }

    fn ops(self) -> Option<wgpu::Operations<u32>> {
        let load = match self {
            Self::Absent => return None,
            Self::Clear => wgpu::LoadOp::Clear(0),
            Self::Bridges | Self::Cutout => wgpu::LoadOp::Load,
        };
        Some(wgpu::Operations {
            load,
            store: wgpu::StoreOp::Store,
        })
    }
}

fn begin_surface_pass<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    render_target: &'e wgpu::TextureView,
    multisampling_texture: Option<&'e Texture>,
    depth_texture: &'e Texture,
    stencil: StencilPlan,
    resolve: bool,
) -> wgpu::RenderPass<'e> {
    let (view, resolve_target) = match multisampling_texture {
        Some(texture) => (&**texture, resolve.then_some(render_target)),
        None => (render_target, None),
    };
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        multiview_mask: None,
        label: Some(OSM_WATER_SURFACE_PASS),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            depth_slice: None,
            view,
            resolve_target,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth_texture,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: stencil.ops(),
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_stencil_is_cleared_even_when_the_prepass_disappears() {
        let ops = |plan: StencilPlan| plan.ops().map(|o| o.load);
        let draw = StencilPlan::select(true, false, || true);
        assert_eq!(draw, StencilPlan::Bridges);
        assert_eq!(ops(draw), Some(wgpu::LoadOp::Load));
        assert_eq!(
            ops(StencilPlan::select(true, false, || false)),
            Some(wgpu::LoadOp::Clear(0))
        );
        for bridges in [true, false] {
            assert_eq!(
                ops(StencilPlan::select(true, true, || bridges)),
                Some(wgpu::LoadOp::Load)
            );
            assert_eq!(ops(StencilPlan::select(false, false, || bridges)), None);
        }
    }
}
