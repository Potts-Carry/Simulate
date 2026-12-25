//! Draw-graph node issuing the executing slot's aircraft draws.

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

use super::gpu::{SlotGpu, UsdPassGpu, UsdPassState};
use super::shadow::gpu::begin_caster_pass;
use super::{USD_AIRCRAFT_PASS, USD_AIRCRAFT_TRANSLUCENT_PASS};

pub(crate) const USD_SHADOW_PASS: &str = "usd_aircraft_shadow";

fn active_slot(world: &World) -> Option<(&UsdPassGpu, &SlotGpu)> {
    let slot = world.resources.get::<CurrentViewSlot>()?.0?;
    let gpu = world.resources.get::<UsdPassState>()?.gpu.as_ref()?;
    let aircraft = gpu.slots.get(&slot).filter(|s| !s.commands.is_empty())?;
    Some((gpu, aircraft))
}

/// Whether the opaque aircraft pass draws into the executing slot. That pass
/// resolves the samples again, and no pass before it samples the resolved
/// picture after the sky, so earlier ones need not resolve theirs.
pub(crate) fn resolves_scene(world: &World) -> bool {
    active_slot(world).is_some()
}

/// The light map belongs to the executing slot. Both the virtual camera
/// below the water and the direct view above it consume this one draw.
pub(super) struct AircraftShadowNode;

impl Node for AircraftShadowNode {
    fn run(&self, ctx: &mut RenderContext, _state: &RenderResources, world: &World) {
        if let Some((gpu, slot)) = active_slot(world)
            && slot.shadowed
        {
            draw_casters(&mut ctx.command_encoder, gpu, slot);
        }
    }
}

/// Loads the slot's colour and depth and draws its aircraft parts into them.
pub(super) struct UsdAircraftPassNode;

impl Node for UsdAircraftPassNode {
    fn run(&self, render_context: &mut RenderContext, state: &RenderResources, world: &World) {
        let Some((gpu, slot_gpu)) = active_slot(world) else {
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
        let mut pass = begin_pass(
            &mut render_context.command_encoder,
            USD_AIRCRAFT_PASS,
            render_target,
            multisampling_texture.as_ref(),
            depth_texture,
        );
        pass.set_bind_group(1, &slot_gpu.shadow.receiver_group, &[]);
        if slot_gpu.ground_shadow {
            pass.set_pipeline(&gpu.shadow.ground);
            pass.set_bind_group(0, &slot_gpu.bind_group, &[0]);
            pass.draw(0..4, 0..1);
        }
        draw_filtered_commands(&mut pass, gpu, slot_gpu, |c| !c.post_weather);
    }
}

/// Draws ownship translucent parts (gunsight combiner, canopy glazing, propeller discs)
/// after clouds and tonemapping so weather never overwrites the collimated reticle.
pub(super) struct UsdAircraftTranslucentPassNode;

impl Node for UsdAircraftTranslucentPassNode {
    fn writes_custom_scene_depth(&self) -> bool {
        false
    }

    fn has_active_work(&self, _resources: &RenderResources, world: &World) -> bool {
        active_slot(world).is_some_and(|(_, s)| s.commands.iter().any(|c| c.post_weather))
    }

    fn run(&self, render_context: &mut RenderContext, state: &RenderResources, world: &World) {
        let Some((gpu, slot_gpu)) = active_slot(world) else {
            return;
        };
        if !slot_gpu.commands.iter().any(|c| c.post_weather) {
            return;
        }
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
        let mut pass = begin_pass(
            &mut render_context.command_encoder,
            USD_AIRCRAFT_TRANSLUCENT_PASS,
            render_target,
            multisampling_texture.as_ref(),
            depth_texture,
        );
        pass.set_bind_group(1, &slot_gpu.shadow.receiver_group, &[]);
        draw_filtered_commands(&mut pass, gpu, slot_gpu, |c| c.post_weather);
    }
}

fn draw_filtered_commands(
    pass: &mut wgpu::RenderPass<'_>,
    gpu: &UsdPassGpu,
    slot_gpu: &SlotGpu,
    include: impl Fn(&super::gpu::DrawCommand) -> bool,
) {
    let mut bound = None;
    let mut bound_textures = None;
    for command in slot_gpu.commands.iter().filter(|c| include(c)) {
        let Some(Some(mesh)) = gpu
            .meshes
            .get(&command.asset)
            .and_then(|meshes| meshes.get(command.part_index))
        else {
            continue;
        };
        if bound != Some(command.pipeline) {
            pass.set_pipeline(gpu.pipeline(command.pipeline));
            bound = Some(command.pipeline);
        }
        if bound_textures != Some(command.asset) {
            pass.set_bind_group(2, gpu.textures(command.asset), &[]);
            bound_textures = Some(command.asset);
        }
        pass.set_bind_group(0, &slot_gpu.bind_group, &[command.offset]);
        pass.set_vertex_buffer(0, mesh.vertices.slice(..));
        pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..mesh.count, 0, 0..1);
    }
}

/// Refills the shared shadow map with ownship's opaque parts seen from this slot's Sun.
fn draw_casters(encoder: &mut wgpu::CommandEncoder, gpu: &UsdPassGpu, slot_gpu: &SlotGpu) {
    let mut pass = begin_caster_pass(encoder, &gpu.shadow.map);
    pass.set_pipeline(&gpu.shadow.caster);
    pass.set_bind_group(1, &slot_gpu.shadow.caster_group, &[]);
    draw_opaque_ownship(&mut pass, gpu, slot_gpu, false, |c| {
        c.casts_shadow && !c.dial_detail
    });
}

/// The 192 px mirror can omit small instruments. The shadow caster
/// list and the cabin mask both keep their original membership.
pub(crate) fn draw_reflected_ownship(
    pass: &mut wgpu::RenderPass<'_>,
    gpu: &UsdPassGpu,
    slot: &SlotGpu,
) {
    pass.set_bind_group(1, &slot.shadow.receiver_group, &[]);
    draw_opaque_ownship(pass, gpu, slot, true, |c| c.casts_shadow && !c.dial_detail);
}

/// Fill an otherwise idle depth-resolve target before water shading. The
/// cloud pass later overwrites the entire target with final scene depth.
/// Overdraw is safe here. Any opaque hit closer than the water hides it.
pub(crate) fn cabin_silhouette(
    ctx: &mut RenderContext,
    world: &World,
    scratch: &wgpu::TextureView,
) -> bool {
    let Some((gpu, slot)) = active_slot(world) else {
        return false;
    };
    if !slot.commands.iter().any(|c| c.cabin_occluder) {
        return false;
    }
    let mut pass = ctx
        .command_encoder
        .begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("opaque cockpit over water"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: scratch,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            multiview_mask: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
    pass.set_pipeline(&gpu.cabin);
    draw_opaque_ownship(&mut pass, gpu, slot, false, |c| {
        c.cabin_occluder && !c.dial_detail
    });
    true
}

fn draw_opaque_ownship(
    pass: &mut wgpu::RenderPass<'_>,
    gpu: &UsdPassGpu,
    slot_gpu: &SlotGpu,
    textured: bool,
    include: impl Fn(&super::gpu::DrawCommand) -> bool,
) {
    let mut bound = None;
    for command in slot_gpu.commands.iter().filter(|c| include(c)) {
        let Some(Some(mesh)) = gpu
            .meshes
            .get(&command.asset)
            .and_then(|meshes| meshes.get(command.part_index))
        else {
            continue;
        };
        if textured && bound != Some(command.asset) {
            pass.set_bind_group(2, gpu.textures(command.asset), &[]);
            bound = Some(command.asset);
        }
        pass.set_bind_group(0, &slot_gpu.bind_group, &[command.offset]);
        pass.set_vertex_buffer(0, mesh.vertices.slice(..));
        pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..mesh.count, 0, 0..1);
    }
}

/// Opens a pass that keeps the map's colour (resolving MSAA when enabled) and depth.
fn begin_pass<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    label: &'static str,
    render_target: &'e wgpu::TextureView,
    multisampling_texture: Option<&'e Texture>,
    depth_texture: &'e Texture,
) -> wgpu::RenderPass<'e> {
    let has_stencil = depth_texture.texture().format().has_stencil_aspect();
    let (view, resolve_target) = match multisampling_texture {
        Some(texture) => (&**texture, Some(render_target)),
        None => (render_target, None),
    };
    let keep_depth = wgpu::Operations {
        load: wgpu::LoadOp::Load,
        store: wgpu::StoreOp::Store,
    };
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        multiview_mask: None,
        label: Some(label),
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
            depth_ops: Some(keep_depth),
            stencil_ops: has_stencil.then_some(wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            }),
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
    })
}
