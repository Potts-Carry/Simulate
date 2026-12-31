//! Session reception counters. No clock is inferred from a receive timestamp alone.
use super::{FisBProductTime, FisBUplinkDecoder, Observation, Trace};
use crate::airmass::product_time::{closest, resolve};
use std::collections::BTreeMap;

impl FisBProductTime {
    /// Resolve a yearless product clock once at ingestion, in UTC seconds.
    fn issue(self, now: i64) -> Option<i64> {
        resolve(self, now)
    }

    /// Compare active and withdrawal headers on the same UTC cycle. A header
    /// can name a future start. Never use the product-age clock to order it.
    #[must_use]
    pub fn later_than_withdrawal(self, withdrawn: Self, at: i64) -> bool {
        self.on_cycle(at)
            .zip(withdrawn.on_cycle(at))
            .is_some_and(|(a, b)| a > b)
    }

    fn on_cycle(self, anchor: i64) -> Option<i64> {
        if anchor <= 0 {
            return None;
        }
        let second = self.second.unwrap_or(0);
        let clock = time::Time::from_hms(self.hour, self.minute, second).ok()?;
        match (self.month, self.day) {
            (Some(m), Some(d)) => {
                closest((m, d, self.hour, self.minute), anchor)?.checked_add(i64::from(second))
            }
            (None, None) => {
                // Anchor both clocks at withdrawal, even if the first copy
                // of an old half arrives days later. A twelve-hour tie is ambiguous.
                let date = time::OffsetDateTime::from_unix_timestamp(anchor)
                    .ok()?
                    .date();
                let stamp = date.with_time(clock).assume_utc().unix_timestamp();
                let delta = (stamp - anchor + 43_200).rem_euclid(86_400) - 43_200;
                (delta != -43_200).then_some(anchor + delta)
            }
            _ => None,
        }
    }
}

/// Observations of one numbered product, including undecoded APDUs.
#[derive(Clone, Debug, Default)]
pub struct Reception {
    /// APDU count, including retransmissions and individual segments.
    pub count: u64,
    /// Latest received header resolved at first sight, when usable.
    pub issue: Option<i64>,
    /// Count by rejection reason.
    pub reasons: BTreeMap<&'static str, u64>,
    clocks: BTreeMap<FisBProductTime, i64>,
}

impl FisBUplinkDecoder {
    /// Numbered products seen, including unsupported payloads.
    #[must_use]
    pub const fn reception(&self) -> &BTreeMap<u16, Reception> {
        &self.seen
    }

    /// Counts of recognised non-product information frames.
    #[must_use]
    pub const fn information(&self) -> &BTreeMap<&'static str, u64> {
        &self.information
    }

    /// Damaged frames or headers without a reliable product number.
    #[must_use]
    pub const fn errors(&self) -> &BTreeMap<&'static str, u64> {
        &self.errors
    }

    /// Partial files still waiting for segments of this product.
    #[must_use]
    pub fn pending(&self, id: u16) -> usize {
        self.incomplete
            .keys()
            .filter(|(product, _, _)| *product == id)
            .count()
    }

    /// Account for a discarded record in a downstream product consumer.
    pub fn reject(&mut self, id: u16, why: &'static str) {
        self.trace.push(Observation::Rejected(Some(id), why));
        let n = self
            .seen
            .entry(id)
            .or_default()
            .reasons
            .entry(why)
            .or_default();
        *n = n.wrapping_add(1);
    }

    pub(super) fn malformed(&mut self, why: &'static str) {
        if why != "Invalid header" {
            self.trace.push(Observation::Rejected(None, why));
        }
        let n = self.errors.entry(why).or_default();
        *n = n.wrapping_add(1);
    }

    pub(super) fn observe(&mut self, id: u16, time: FisBProductTime) {
        let row = self.seen.entry(id).or_default();
        row.count = row.count.wrapping_add(1);
        // Alternating retransmissions must not roll yesterday’s clock forward.
        if let Some(issue) = row.clocks.get(&time) {
            row.issue = Some(*issue);
        } else if row.clocks.len() >= 4096 {
            row.issue = None;
            self.reject(id, "Product clock limit");
        } else if let Some(issue) = time.issue(self.utc) {
            row.clocks.insert(time, issue);
            row.issue = Some(issue);
        } else {
            row.issue = None;
            self.reject(id, "Unknown product time");
        }
    }

    /// End partial assemblies on transport reset, preserving complete products and withdrawals.
    pub fn reset_segments(&mut self) {
        for ((id, _, _), _) in std::mem::take(&mut self.incomplete) {
            self.reject(id, "Disconnected before completion");
        }
    }
}

/// Join an already validated, complete set of ordered segments. TWGO can
/// repeat the same six-byte product header at the start of each segment.
#[must_use]
pub fn assembled_payload(product_id: u16, segments: &BTreeMap<u16, Vec<u8>>) -> Vec<u8> {
    assemble(product_id, segments, &mut Trace::default())
}
pub(super) fn assemble(
    product_id: u16,
    segments: &BTreeMap<u16, Vec<u8>>,
    trace: &mut Trace,
) -> Vec<u8> {
    let mut bytes = Vec::new();
    for part in segments.values() {
        if matches!(product_id, 8 | 11 | 12 | 14 | 15)
            && let Some((header, tail)) = part.split_at_checked(6)
            && bytes.get(..6) == Some(header)
        {
            trace.push(Observation::RepeatedHeader);
            bytes.extend_from_slice(tail);
        } else {
            bytes.extend_from_slice(part);
        }
    }
    bytes
}
