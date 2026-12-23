//! Keeps display-only pixels, and any exposure measured from them, out of CPU readback.

use maplibre::headless::ViewSlotId;

use super::TruthSceneMap;

impl TruthSceneMap {
    /// Whether the next out-the-window frame can still contain Google 3D Tiles.
    /// A manager in use counts as yes.
    pub(super) fn google_may_draw(&self) -> bool {
        self.tiles3d_manager.try_borrow().map_or(true, |mgr| {
            !mgr.status().policy().allows_readback() || mgr.has_resident_or_drawn_tiles()
        })
    }

    /// Whether `slot` last drew with display-only tiles, so its image and its adapted
    /// exposure still derive from them.
    pub(super) fn holds_display_only(&self, slot: ViewSlotId) -> bool {
        self.display_only_slots.contains(&slot)
    }

    /// Starts the first clean frame of each tainted view without any history.
    pub(super) fn drop_display_only_history(&mut self) {
        if !self.google_may_draw() {
            for slot in &self.display_only_slots {
                self.prev_slot_stamps.remove(slot);
            }
        }
    }

    /// Records whether the out-the-window views just drawn could contain display-only tiles.
    pub(super) fn mark_display_only(&mut self, drawn: &[ViewSlotId]) {
        let live = self.google_may_draw();
        for &slot in drawn {
            if slot != self.otw_slot && Some(slot) != self.otw_right_slot {
                continue;
            }
            if live {
                self.display_only_slots.insert(slot);
            } else {
                self.display_only_slots.remove(&slot);
            }
        }
    }
}
