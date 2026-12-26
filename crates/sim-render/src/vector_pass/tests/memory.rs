use std::future::ready;

use super::{
    FULL_CLIP, HeadlessGpu, RenderError, SIZE, VectorScenePass, VectorTarget, VectorVertex, alpha,
    draw, quad, read_back,
};

const BAD_CAPACITY: u64 = 1 << 24;

/// The object wgpu hands out for a buffer it could not create.
fn invalid_buffer(device: &wgpu::Device) -> wgpu::Buffer {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("invalid"),
        size: BAD_CAPACITY,
        usage: wgpu::BufferUsages::empty(),
        mapped_at_creation: false,
    });
    assert!(pollster::block_on(scope.pop()).is_some());
    buffer
}

fn out_of_memory() -> Option<wgpu::Error> {
    Some(wgpu::Error::OutOfMemory {
        source: "test".into(),
    })
}

fn small_scene() -> Vec<VectorVertex> {
    let mut v = Vec::new();
    quad(&mut v, [0.0, 0.0, 16.0, 16.0], [1.0; 4], FULL_CLIP, 0.1);
    v
}

fn setup() -> Option<(HeadlessGpu, VectorScenePass, VectorTarget)> {
    let gpu = pollster::block_on(HeadlessGpu::new()).ok()?;
    let pass = pollster::block_on(VectorScenePass::new(&gpu.device)).unwrap();
    let target = VectorTarget::new(&gpu.device, "memory test", SIZE, SIZE).unwrap();
    Some((gpu, pass, target))
}

#[test]
fn a_buffer_without_memory_is_an_error_and_the_next_scene_draws() {
    let Some((gpu, pass, mut target)) = setup() else {
        return;
    };
    let refused = target.vertices.adopt(
        invalid_buffer(&gpu.device),
        BAD_CAPACITY,
        Box::pin(ready(out_of_memory())),
    );
    assert!(matches!(
        refused,
        Err(RenderError::OutOfMemory {
            bytes: BAD_CAPACITY,
            ..
        })
    ));
    assert!(target.vertices.buffer().is_none());
    draw(&gpu, &pass, &mut target, &small_scene());
    assert_eq!(alpha(&read_back(&gpu, &target), 8, 8), 255);
}

#[test]
fn a_failure_reported_later_does_not_reach_the_next_scene() {
    let Some((gpu, pass, mut target)) = setup() else {
        return;
    };
    // As in a browser: no answer when the buffer is created, one by the next upload.
    let mut asked = false;
    let later = std::future::poll_fn(move |_| {
        if std::mem::replace(&mut asked, true) {
            std::task::Poll::Ready(out_of_memory())
        } else {
            std::task::Poll::Pending
        }
    });
    target
        .vertices
        .adopt(invalid_buffer(&gpu.device), BAD_CAPACITY, Box::pin(later))
        .unwrap();
    assert!(target.vertices.buffer().is_some());
    draw(&gpu, &pass, &mut target, &small_scene());
    assert_eq!(alpha(&read_back(&gpu, &target), 8, 8), 255);
}
