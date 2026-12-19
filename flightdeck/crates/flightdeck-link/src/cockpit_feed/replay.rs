//! Per-sender 64-bit sliding anti-replay window with epoch retirement tracking.
//!
//! Callers MUST run [`ReplayTracker::check`] before AEAD verification and call
//! [`ReplayTracker::commit`] **only after** `ChaCha20-Poly1305` authentication succeeds,
//! preventing unauthenticated forged packets from poisoning replay state.

use super::CockpitFeedError;

const MAX_TRACKED_SENDERS: usize = 8;
const MAX_RETIRED_EPOCHS: usize = 8;
const WINDOW_BITS: u32 = 64;

#[derive(Clone, Copy, Debug)]
struct SenderWindow {
    sender_id: u64,
    nonce_epoch: u32,
    highest_seq: u32,
    bitmap: u64,
    retired_epochs: [u32; MAX_RETIRED_EPOCHS],
    retired_count: usize,
    retired_cursor: usize,
    last_touch: u64,
}

impl SenderWindow {
    const fn new(sender_id: u64, nonce_epoch: u32, seq: u32, touch: u64) -> Self {
        Self {
            sender_id,
            nonce_epoch,
            highest_seq: seq,
            bitmap: 1_u64,
            retired_epochs: [0_u32; MAX_RETIRED_EPOCHS],
            retired_count: 0,
            retired_cursor: 0,
            last_touch: touch,
        }
    }

    fn is_retired(&self, epoch: u32) -> bool {
        let count = self.retired_count.min(MAX_RETIRED_EPOCHS);
        for idx in 0..count {
            if self.retired_epochs.get(idx).copied() == Some(epoch) {
                return true;
            }
        }
        false
    }

    fn retire_current_epoch(&mut self) {
        if let Some(slot) = self.retired_epochs.get_mut(self.retired_cursor) {
            *slot = self.nonce_epoch;
        }
        self.retired_cursor = self.retired_cursor.wrapping_add(1) % MAX_RETIRED_EPOCHS;
        if self.retired_count < MAX_RETIRED_EPOCHS {
            self.retired_count = self.retired_count.wrapping_add(1);
        }
    }

    fn check(&self, nonce_epoch: u32, seq: u32) -> Result<(), CockpitFeedError> {
        if nonce_epoch != self.nonce_epoch {
            return if self.is_retired(nonce_epoch) {
                Err(CockpitFeedError::ReplayRejected)
            } else {
                Ok(())
            };
        }
        if seq > self.highest_seq {
            return Ok(());
        }
        let delta = self.highest_seq.saturating_sub(seq);
        if delta >= WINDOW_BITS {
            return Err(CockpitFeedError::ReplayRejected);
        }
        let mask = 1_u64 << delta;
        if (self.bitmap & mask) != 0 {
            return Err(CockpitFeedError::ReplayRejected);
        }
        Ok(())
    }

    fn commit(&mut self, nonce_epoch: u32, seq: u32, touch: u64) {
        self.last_touch = touch;
        if nonce_epoch != self.nonce_epoch {
            self.retire_current_epoch();
            self.nonce_epoch = nonce_epoch;
            self.highest_seq = seq;
            self.bitmap = 1_u64;
            return;
        }
        if seq > self.highest_seq {
            let shift = seq.saturating_sub(self.highest_seq);
            self.bitmap = if shift >= WINDOW_BITS {
                1_u64
            } else {
                (self.bitmap << shift) | 1_u64
            };
            self.highest_seq = seq;
        } else {
            let delta = self.highest_seq.saturating_sub(seq);
            if delta < WINDOW_BITS {
                self.bitmap |= 1_u64 << delta;
            }
        }
    }
}

/// Fixed-capacity anti-replay tracker for up to 8 concurrent cockpit senders.
#[derive(Clone, Debug, Default)]
pub struct ReplayTracker {
    slots: [Option<SenderWindow>; MAX_TRACKED_SENDERS],
    tick: u64,
}

impl ReplayTracker {
    /// Creates an empty [`ReplayTracker`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            slots: [None; MAX_TRACKED_SENDERS],
            tick: 0,
        }
    }

    /// Checks whether `(sender_id, nonce_epoch, seq)` would be accepted without mutating state.
    ///
    /// # Errors
    ///
    /// Returns [`CockpitFeedError::ReplayRejected`] on duplicate, stale, or retired-epoch frames.
    pub fn check(
        &self,
        sender_id: u64,
        nonce_epoch: u32,
        seq: u32,
    ) -> Result<(), CockpitFeedError> {
        for slot in self.slots.iter().flatten() {
            if slot.sender_id == sender_id {
                return slot.check(nonce_epoch, seq);
            }
        }
        Ok(())
    }

    /// Records an AEAD-authenticated `(sender_id, nonce_epoch, seq)` in the sliding window.
    pub fn commit(&mut self, sender_id: u64, nonce_epoch: u32, seq: u32) {
        self.tick = self.tick.wrapping_add(1);
        let touch = self.tick;
        for slot in &mut self.slots {
            if let Some(win) = slot.as_mut()
                && win.sender_id == sender_id
            {
                win.commit(nonce_epoch, seq, touch);
                return;
            }
        }
        let mut target_idx = 0_usize;
        let mut oldest_touch = u64::MAX;
        for (idx, slot) in self.slots.iter().enumerate() {
            match slot {
                None => {
                    target_idx = idx;
                    break;
                }
                Some(win) if win.last_touch < oldest_touch => {
                    oldest_touch = win.last_touch;
                    target_idx = idx;
                }
                Some(_) => {}
            }
        }
        if let Some(dst) = self.slots.get_mut(target_idx) {
            *dst = Some(SenderWindow::new(sender_id, nonce_epoch, seq, touch));
        }
    }

    /// Clears all tracked sender windows (for example when rotating the feed key).
    pub fn reset(&mut self) {
        self.slots = [None; MAX_TRACKED_SENDERS];
    }
}
