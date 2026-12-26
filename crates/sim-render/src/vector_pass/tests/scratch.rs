use std::sync::Arc;

use super::{
    FULL_CLIP, HeadlessGpu, SIZE, VectorScenePass, VectorTarget, VectorVertex, alpha, quad,
    read_back,
};
use crate::vector_pass::scratch::HeldScratch;

fn scene([x0, y0, x1, y1]: [f32; 4]) -> Vec<VectorVertex> {
    let mut v = Vec::new();
    quad(&mut v, [x0, y0, x1, y1], [1.0; 4], FULL_CLIP, 0.1);
    v
}

fn held(gpu: &HeadlessGpu, pass: &VectorScenePass, target: &mut VectorTarget) -> HeldScratch {
    target.scratch(&gpu.device, &pass.scratches)
}

#[test]
fn targets_of_one_size_share_attachments_across_clones_of_a_pass() {
    let Ok(gpu) = pollster::block_on(HeadlessGpu::new()) else {
        return;
    };
    let hud_pass = pollster::block_on(VectorScenePass::new(&gpu.device)).unwrap();
    let menu_pass = hud_pass.clone();
    let mut hud = VectorTarget::new(&gpu.device, "hud", SIZE, SIZE).unwrap();
    let mut menu = VectorTarget::new(&gpu.device, "menu", SIZE, SIZE).unwrap();
    // Both in one command buffer: neither may show what the other drew.
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    for (pass, target, area) in [
        (&hud_pass, &mut hud, [0.0, 0.0, 12.0, 12.0]),
        (&menu_pass, &mut menu, [16.0, 16.0, 30.0, 30.0]),
    ] {
        pass.encode(&gpu.device, &gpu.queue, &mut encoder, target, &scene(area))
            .unwrap();
    }
    gpu.queue.submit([encoder.finish()]);
    assert!(Arc::ptr_eq(
        &held(&gpu, &hud_pass, &mut hud),
        &held(&gpu, &menu_pass, &mut menu)
    ));

    let (hud_px, menu_px) = (read_back(&gpu, &hud), read_back(&gpu, &menu));
    gpu.check_device().unwrap();
    assert_eq!([alpha(&hud_px, 4, 4), alpha(&hud_px, 24, 24)], [255, 0]);
    assert_eq!([alpha(&menu_px, 4, 4), alpha(&menu_px, 24, 24)], [0, 255]);
}

#[test]
fn a_resize_leaves_the_attachments_to_the_target_that_still_draws_with_them() {
    let Ok(gpu) = pollster::block_on(HeadlessGpu::new()) else {
        return;
    };
    let pass = pollster::block_on(VectorScenePass::new(&gpu.device)).unwrap();
    let mut resized = VectorTarget::new(&gpu.device, "resized", SIZE, SIZE).unwrap();
    let mut kept = VectorTarget::new(&gpu.device, "kept", SIZE, SIZE).unwrap();
    let before = held(&gpu, &pass, &mut resized);
    assert!(Arc::ptr_eq(&before, &held(&gpu, &pass, &mut kept)));
    let left = Arc::downgrade(&before);
    drop(before);

    resized.ensure_size(&gpu.device, SIZE * 2, SIZE).unwrap();
    super::draw(&gpu, &pass, &mut kept, &scene([0.0, 0.0, 12.0, 12.0]));
    let px = read_back(&gpu, &kept);
    gpu.check_device().unwrap();
    assert_eq!([alpha(&px, 4, 4), alpha(&px, 24, 24)], [255, 0]);

    // Nothing holds the old size any more once the second target has left it as well.
    kept.ensure_size(&gpu.device, SIZE * 2, SIZE).unwrap();
    assert!(left.upgrade().is_none());
    assert!(Arc::ptr_eq(
        &held(&gpu, &pass, &mut resized),
        &held(&gpu, &pass, &mut kept)
    ));
}
