//! Fits a view's attachments to its current resolution.

use maplibre::headless::ViewSlotId;

use super::{AtmosphereGpu, SlotAtmosphereTargets};

impl AtmosphereGpu {
    /// Rebuilds the slot's attachments when its resolution changes.
    pub(super) fn fit_slot(
        &mut self,
        device: &wgpu::Device,
        slot: ViewSlotId,
        size: [u32; 2],
        px: [u32; 2],
    ) {
        let fits = |t: &SlotAtmosphereTargets| {
            t.size_px == size && [t.clouds_raw.width(), t.clouds_raw.height()] == px
        };
        if self.slots.get(&slot).is_some_and(fits) {
            return;
        }
        let mut next = SlotAtmosphereTargets::new(device, size, px);
        if let Some(old) = self.slots.get_mut(&slot) {
            // The eye keeps its adaptation when only the size of its picture changes.
            std::mem::swap(&mut next.meter, &mut old.meter);
        }
        self.slots.insert(slot, next);
    }
}
