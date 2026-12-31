//! Connext record-kind classification, bounded length validation, and multi-fragment reassembly.

use super::{CONTROL_HEADER, CONTROL_KIND, DATA_HEADER, DATA_KIND};

/// Middle continuation fragment record kind (`0x00`) for multi-part records (>2 fragments).
pub(crate) const CONT_MID_KIND: u8 = 0x00;
/// First fragment record kind (`0x04`) of a multi-part message.
pub(crate) const FRAG_FIRST_KIND: u8 = 0x04;
/// Final continuation fragment record kind (`0x08`) of a multi-part message.
pub(crate) const FRAG_FINAL_KIND: u8 = 0x08;
/// Upper bound on a single wire record's declared `total_len` to prevent stray-byte stalls.
pub(crate) const MAX_RECORD_LEN: usize = 4_096;

const MAX_REASSEMBLED_LEN: usize = 16_384;
const MAX_INFLIGHT_STREAMS: usize = 8;
const UAT_UPLINK_LEN: usize = 432;

/// Splits a reassembled `svc 0x30, src 0x10` FIS-B payload (`[count, 432B * count]`) into
/// raw DO-282B 432-byte UAT ground uplink frames.
#[must_use]
pub(crate) fn decode_fisb_uplinks(body: &[u8]) -> Vec<Vec<u8>> {
    let Some(&count) = body.first() else {
        return Vec::new();
    };
    let n = usize::from(count);
    let mut frames = Vec::with_capacity(n);
    for idx in 0..n {
        let start = 1usize.saturating_add(idx.saturating_mul(UAT_UPLINK_LEN));
        let end = start.saturating_add(UAT_UPLINK_LEN);
        let Some(slice) = body.get(start..end) else {
            break;
        };
        frames.push(slice.to_vec());
    }
    frames
}

/// Returns the fixed header length for a recognized Connext record kind, or `None` if unknown.
#[must_use]
pub(crate) const fn record_header_len(kind: u8) -> Option<usize> {
    match kind {
        CONTROL_KIND => Some(CONTROL_HEADER),
        CONT_MID_KIND | FRAG_FIRST_KIND | FRAG_FINAL_KIND | DATA_KIND => Some(DATA_HEADER),
        _ => None,
    }
}

/// Validates that `total_len` is within `[req_header, MAX_RECORD_LEN]`.
#[must_use]
pub(crate) const fn is_valid_record_len(total_len: usize, req_header: usize) -> bool {
    total_len >= req_header && total_len <= MAX_RECORD_LEN
}

/// Pops the next complete, length-validated Connext wire record from `buffer`, discarding stray bytes.
pub(crate) fn pop_next_record(buffer: &mut Vec<u8>) -> Option<Vec<u8>> {
    while buffer.len() >= CONTROL_HEADER {
        if buffer.first() != Some(&super::MARKER) {
            buffer.remove(0);
            continue;
        }
        let (Some(len_lo), Some(len_hi), Some(kind)) = (
            buffer.get(1).copied(),
            buffer.get(2).copied(),
            buffer.get(3).copied(),
        ) else {
            return None;
        };
        let total_len = usize::from(u16::from_le_bytes([len_lo, len_hi]));
        let Some(req_header) = record_header_len(kind) else {
            buffer.remove(0);
            continue;
        };
        if !is_valid_record_len(total_len, req_header) {
            buffer.remove(0);
            continue;
        }
        if buffer.len() < total_len {
            return None;
        }
        return Some(buffer.drain(..total_len).collect());
    }
    None
}

#[derive(Clone, Debug)]
struct FragmentEntry {
    key: (u8, u8, u16),
    payload: Vec<u8>,
}

/// Bounded per-`(source, service, subtype)` fragment reassembler (`0x04` -> `0x00`* -> `0x08`).
#[derive(Clone, Debug, Default)]
pub(crate) struct FragmentAssembler {
    entries: Vec<FragmentEntry>,
}

impl FragmentAssembler {
    /// Creates an empty fragment reassembler.
    #[must_use]
    pub(crate) const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Drops all in-flight partial fragments.
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    /// Consumes one data/fragment record body and returns the complete payload once finalized.
    pub(crate) fn push(
        &mut self,
        kind: u8,
        source: u8,
        service: u8,
        subtype: u16,
        body: &[u8],
    ) -> Option<Vec<u8>> {
        let key = (source, service, subtype);
        match kind {
            DATA_KIND => {
                self.remove_key(key);
                Some(body.to_vec())
            }
            FRAG_FIRST_KIND => {
                self.remove_key(key);
                if body.len() > MAX_REASSEMBLED_LEN {
                    return None;
                }
                if self.entries.len() >= MAX_INFLIGHT_STREAMS {
                    self.entries.remove(0);
                }
                self.entries.push(FragmentEntry {
                    key,
                    payload: body.to_vec(),
                });
                None
            }
            CONT_MID_KIND => {
                let idx = self.entries.iter().position(|e| e.key == key)?;
                let exceeds = self.entries.get(idx).is_none_or(|e| {
                    e.payload.len().saturating_add(body.len()) > MAX_REASSEMBLED_LEN
                });
                if exceeds {
                    self.entries.remove(idx);
                    return None;
                }
                if let Some(entry) = self.entries.get_mut(idx) {
                    entry.payload.extend_from_slice(body);
                }
                None
            }
            FRAG_FINAL_KIND => {
                let idx = self.entries.iter().position(|e| e.key == key)?;
                let mut entry = self.entries.remove(idx);
                if entry.payload.len().saturating_add(body.len()) > MAX_REASSEMBLED_LEN {
                    return None;
                }
                entry.payload.extend_from_slice(body);
                Some(entry.payload)
            }
            _ => None,
        }
    }

    fn remove_key(&mut self, key: (u8, u8, u16)) {
        if let Some(idx) = self.entries.iter().position(|e| e.key == key) {
            self.entries.remove(idx);
        }
    }
}
