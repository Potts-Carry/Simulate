//! Multisampled colour and depth, which hold nothing from one vector pass to the next.

#[cfg(target_arch = "wasm32")]
use std::rc::{Rc as Shared, Weak};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc as Shared, Weak};
use std::sync::{Mutex, PoisonError};

use super::target::{VECTOR_COLOUR_FORMAT, texture};
use crate::gpu::DEPTH_FORMAT;

/// Transient textures live in tile memory alone where the graphics chip has it, as Apple's
/// do. Browsers may not know the flag yet.
const USAGE: wgpu::TextureUsages = if cfg!(target_arch = "wasm32") {
    wgpu::TextureUsages::RENDER_ATTACHMENT
} else {
    wgpu::TextureUsages::RENDER_ATTACHMENT.union(wgpu::TextureUsages::TRANSIENT_ATTACHMENT)
};

/// Attachments a pass clears at its start and discards at its end.
pub(super) struct Scratch {
    size: [u32; 2],
    sample_count: u32,
    msaa: Option<(wgpu::Texture, wgpu::TextureView)>,
    depth: wgpu::Texture,
    depth_view: wgpu::TextureView,
}

/// Keeps a [`Scratch`] alive; the last holder frees it.
pub(super) type HeldScratch = Shared<Scratch>;

impl Scratch {
    fn new(
        device: &wgpu::Device,
        label: &'static str,
        [width, height]: [u32; 2],
        sample_count: u32,
    ) -> Self {
        let extent = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let attachment = |format| {
            let made = texture(device, label, extent, sample_count, format, USAGE);
            let view = made.create_view(&wgpu::TextureViewDescriptor::default());
            (made, view)
        };
        let (depth, depth_view) = attachment(DEPTH_FORMAT);
        Self {
            size: [width, height],
            sample_count,
            msaa: (sample_count > 1).then(|| attachment(VECTOR_COLOUR_FORMAT)),
            depth,
            depth_view,
        }
    }

    pub(super) fn msaa_view(&self) -> Option<&wgpu::TextureView> {
        self.msaa.as_ref().map(|(_, view)| view)
    }

    pub(super) const fn depth_view(&self) -> &wgpu::TextureView {
        &self.depth_view
    }
}

/// Lets go of `held`. The last holder frees the textures now: on WebGPU dropping a texture
/// frees nothing until the page's garbage collector runs.
pub(super) fn release(held: HeldScratch) {
    if let Some(last) = Shared::into_inner(held) {
        if let Some((msaa, _)) = &last.msaa {
            msaa.destroy();
        }
        last.depth.destroy();
    }
}

/// The attachments in use on one device, so that targets of one size share them. The passes
/// of a queue run one after the other, and each clears the attachments before it draws.
#[derive(Clone, Default)]
pub(super) struct ScratchPool(Shared<Mutex<Vec<Weak<Scratch>>>>);

impl ScratchPool {
    /// The attachments of `size` that some target already holds, or new ones.
    pub(super) fn get(
        &self,
        device: &wgpu::Device,
        label: &'static str,
        size: [u32; 2],
        sample_count: u32,
    ) -> HeldScratch {
        let mut in_use = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        in_use.retain(|scratch| scratch.strong_count() > 0);
        if let Some(fitting) = in_use
            .iter()
            .filter_map(Weak::upgrade)
            .find(|scratch| scratch.size == size && scratch.sample_count == sample_count)
        {
            return fitting;
        }
        let made = Shared::new(Scratch::new(device, label, size, sample_count));
        in_use.push(Shared::downgrade(&made));
        made
    }
}
