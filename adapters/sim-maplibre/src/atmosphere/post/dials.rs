//! Update the opaque dial pixels without integrating weather a second time.

use maplibre::{headless::ViewSlotId, tcs::world::World};

use super::{AtmosphereState, PostPassState, create_combine_bg};

pub(crate) fn redraw_dials(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    world: &World,
    slot: ViewSlotId,
    (faces, rect): (&wgpu::TextureView, [u32; 4]),
    output: &wgpu::TextureView,
) -> Option<()> {
    let gpu = world.resources.get::<AtmosphereState>()?.gpu.as_ref()?;
    let target = gpu.slots.get(&slot).filter(|t| t.active)?;
    let pipes = world.resources.get::<PostPassState>()?.pipelines.as_ref()?;
    let tone = target.bindings.tonemap.get()?;
    let combine = create_combine_bg(&pipes.combine_layout, device, gpu, target, faces);
    patch(
        encoder,
        &pipes.dial_combine,
        &combine,
        &target.hdr_scene_view,
        rect,
    );
    patch(encoder, &pipes.dial_tonemap, tone, output, rect);
    Some(())
}

fn patch(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    bindings: &wgpu::BindGroup,
    target: &wgpu::TextureView,
    [x, y, w, h]: [u32; 4],
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("retained cockpit instruments"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    pass.set_scissor_rect(x, y, w, h);
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bindings, &[]);
    pass.draw(0..3, 0..1);
}
