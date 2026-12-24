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
        rays: [u32; 2],
        history: [u32; 2],
    ) {
        let extent = |t: &wgpu::Texture| [t.width(), t.height()];
        let fits = |t: &SlotAtmosphereTargets| {
            let [accumulated, _] = &t.clouds_history;
            t.size_px == size && extent(&t.clouds_raw) == rays && extent(accumulated) == history
        };
        if self.slots.get(&slot).is_some_and(fits) {
            return;
        }
        let mut next = SlotAtmosphereTargets::new(device, size, rays, history, &self.cumulus);
        if let Some(old) = self.slots.get_mut(&slot) {
            // The eye keeps its adaptation when only the size of its picture changes.
            std::mem::swap(&mut next.meter, &mut old.meter);
            std::mem::swap(&mut next.cumulus, &mut old.cumulus);
        }
        self.slots.insert(slot, next);
    }
}
