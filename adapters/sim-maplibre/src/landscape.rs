//! Georeferenced trees, outcrops and relief for high-detail out-the-window views. The vector
//! source, terrain coverage and atmosphere are shared with the physical scene.
//! Draw into the terrain depth buffer before the atmosphere resolves it.

use crate::{
    atmosphere::{ATMOSPHERE_SKY_PASS, AtmosphereQuality, gpu::AtmosphereState},
    water::{SharedWaterManager, SharedWaterSlotFrames},
};
use maplibre::{
    context::MapContext,
    headless::{ViewSlotId, environment::HeadlessEnvironment},
    kernel::Kernel,
    plugin::{Plugin, PluginError},
    render::{
        RenderResources, Renderer,
        draw_graph::node::SCENE_3D_PASS,
        eventually::Eventually::Initialized,
        eye_covering::CurrentViewSlot,
        graph::{Node, RenderContext},
    },
    schedule::{RenderStageLabel, Schedule},
    tcs::world::World,
    terrain::TerrainCoverageIndex,
};
use std::{collections::BTreeMap, rc::Rc};

mod far_crowns;
mod geometry;
mod gpu;
mod houses;
mod places;
mod relief;
mod scatter;
mod streets;
mod surface;

const PASS: &str = "landscape";
/// Higher than this, trees and buildings are out of range or too small to see.
const MAX_ALTITUDE_M: f64 = 5_100.0;

pub(crate) struct LandscapePlugin {
    source: SharedWaterManager,
    slots: SharedWaterSlotFrames,
}

impl LandscapePlugin {
    pub(crate) fn new(source: &SharedWaterManager, slots: &SharedWaterSlotFrames) -> Self {
        Self {
            source: Rc::clone(source),
            slots: Rc::clone(slots),
        }
    }
}

impl Plugin<HeadlessEnvironment> for LandscapePlugin {
    fn build(
        &self,
        schedule: &mut Schedule,
        _kernel: Rc<Kernel<HeadlessEnvironment>>,
        world: &mut World,
        renderer: &mut Renderer,
    ) -> Result<(), PluginError> {
        let source = Rc::clone(&self.source);
        let slots = Rc::clone(&self.slots);
        world.resources.insert(State::default());
        schedule.add_system_to_stage(RenderStageLabel::Prepare, move |ctx: &mut _| {
            prepare(ctx, &source, &slots);
            Ok(())
        })?;
        let graph = &mut renderer.render_graph;
        graph.add_node(PASS, LandscapeNode)?;
        graph.add_node_edge(SCENE_3D_PASS, PASS)?;
        graph.add_node_edge(PASS, ATMOSPHERE_SKY_PASS)?;
        Ok(())
    }
}

#[derive(Default)]
struct State {
    objects: scatter::Instances,
    terrain: relief::Relief,
    streets: streets::Streets,
    slots: BTreeMap<ViewSlotId, gpu::Batch>,
    pipeline: Option<gpu::Pipelines>,
}

/// Draw nothing for this eye until its frame is prepared.
fn rest(world: &mut World, slot: ViewSlotId) {
    let state = world.resources.get_mut::<State>();
    if let Some(batch) = state.and_then(|state| state.slots.get_mut(&slot)) {
        batch.rest();
    }
}

fn prepare(ctx: &mut MapContext, source: &SharedWaterManager, slots: &SharedWaterSlotFrames) {
    let Some(slot) = ctx
        .world
        .resources
        .get::<CurrentViewSlot>()
        .and_then(|s| s.0)
    else {
        return;
    };
    rest(&mut ctx.world, slot);
    let Some((stand, cover, atmo)) =
        ctx.world
            .resources
            .query_mut::<(&mut State, &TerrainCoverageIndex, &mut AtmosphereState)>()
    else {
        return;
    };
    let Ok(views) = slots.try_borrow() else {
        return;
    };
    let Some(frame) = views.get(&slot).filter(|v| !v.google_active) else {
        return;
    };
    let Some(target) = atmo.gpu.as_mut().and_then(|gpu| gpu.slots.get_mut(&slot)) else {
        return;
    };
    if !target.active
        || !target.atmosphere_enabled
        || target.weather.quality == AtmosphereQuality::Compact
    {
        return;
    }
    let Ok(manager) = source.try_borrow() else {
        return;
    };
    let batch = stand.slots.entry(slot).or_default();
    batch
        .surface
        .sync(&ctx.renderer, &frame.stamp, &manager.land_cover);
    let view = stand.objects.populate(
        &frame.stamp,
        target.size_px,
        frame.sun_enu.as_vec3(),
        &manager.land_cover,
        cover,
        &ctx.world.tiles,
    );
    stand.terrain.prepare(
        frame,
        cover,
        &ctx.world.tiles,
        &ctx.renderer,
        &mut batch.ground,
    );
    // Built with the first frame, behind the loading screen, not when the first tree shows.
    let renderer = &ctx.renderer;
    let pipelines = stand
        .pipeline
        .get_or_insert_with(|| gpu::Pipelines::new(renderer));
    batch.plant(renderer, pipelines, &mut stand.objects, view.as_ref());
    let terrain = (cover, &ctx.world.tiles);
    let quarter = &mut batch.quarter;
    stand
        .streets
        .prepare(&frame.stamp, &manager.towns, terrain, renderer, quarter);
    quarter.places.upload(renderer, &pipelines.places);
    let objects = &stand.objects;
    let casters =
        objects.casts_shadows() || batch.quarter.casts_shadows() || !batch.ground.is_empty();
    if frame.sun_enu.z > 0.01 && casters {
        target
            .local_shadows
            .get_or_insert_with(|| crate::atmosphere::sunlight::SunMap::local(&renderer.device));
        target.has_casters = true;
    }
    batch.upload(renderer, objects);
}

pub(crate) fn materials(world: &World) -> Option<&wgpu::TextureView> {
    let slot = world.resources.get::<CurrentViewSlot>()?.0?;
    world
        .resources
        .get::<State>()?
        .slots
        .get(&slot)?
        .surface
        .view()
}

struct LandscapeNode;

fn active(world: &World) -> Option<(&gpu::Pipelines, &gpu::Batch, ViewSlotId)> {
    let slot = world.resources.get::<CurrentViewSlot>()?.0?;
    let state = world.resources.get::<State>()?;
    Some((
        state.pipeline.as_ref()?,
        state.slots.get(&slot).filter(|b| b.active)?,
        slot,
    ))
}

impl Node for LandscapeNode {
    fn has_active_work(&self, _resources: &RenderResources, world: &World) -> bool {
        active(world).is_some()
    }

    fn run(&self, context: &mut RenderContext, state: &RenderResources, world: &World) {
        let Some((pipelines, batch, slot)) = active(world) else {
            return;
        };
        let Some(sky) = world
            .resources
            .get::<AtmosphereState>()
            .and_then(|s| s.gpu.as_ref())
        else {
            return;
        };
        let Some(target) = sky.slots.get(&slot) else {
            return;
        };
        let (Initialized(render_target), Initialized(msaa), Initialized(depth)) = (
            &state.render_target,
            &state.multisampling_texture,
            &state.depth_texture,
        ) else {
            return;
        };
        let bindings = target
            .bindings
            .landscape
            .get_or_init(|| pipelines.bind(context.device, sky, &target.uniform_buffer));
        if let Some(map) = target.local_shadows.as_ref().filter(|_| target.has_casters) {
            pipelines.cast(&mut context.command_encoder, &map.view, bindings, batch);
        }
        if !batch.has_instances() {
            return;
        }
        let (view, resolve_target) = match msaa {
            Some(texture) => (&**texture, Some(&**render_target)),
            None => (&**render_target, None),
        };
        let mut pass = context
            .command_encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(PASS),
                multiview_mask: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
        pipelines.draw_eye(&mut pass, bindings, batch);
    }
}

#[cfg(test)]
pub(crate) fn check_stereo_relief(world: &World) -> Result<Vec<wgpu::Buffer>, &'static str> {
    let state = world.resources.get::<State>().ok_or("no landscape")?;
    let mut streams = state.slots.values().filter_map(|batch| {
        assert!(batch.active && !batch.has_instances());
        batch.ground.streams()
    });
    let (left, a) = streams.next().ok_or("no left relief")?;
    let (right, b) = streams.next().ok_or("no right relief")?;
    assert!(!left.is_empty());
    assert_eq!(left, right);
    assert_ne!(a, b);
    Ok(left.to_vec())
}
