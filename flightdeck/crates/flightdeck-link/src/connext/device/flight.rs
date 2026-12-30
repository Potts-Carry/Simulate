//! Virtual flight telemetry and route generation.
use super::ConnextDeviceSession;
use crate::connext::{
    encode_ahrs_record, encode_data_record,
    plan::{encode_fpn_rp_active_leg_record, encode_fpn_rp_route_record},
};

impl ConnextDeviceSession {
    pub(super) fn encode_active_leg_record(&self) -> Option<Vec<u8>> {
        let from = self.route.get(self.active_leg_index)?;
        let to = self.route.get(self.active_leg_index.saturating_add(1))?;
        encode_fpn_rp_active_leg_record(from, to).ok()
    }

    pub(super) fn encode_full_route_and_leg(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if let Ok(rec) = encode_fpn_rp_route_record(&self.route) {
            out.extend_from_slice(&rec);
        }
        if let Some(leg_rec) = self.encode_active_leg_record() {
            out.extend_from_slice(&leg_rec);
        }
        out
    }
}

/// Encode all six sensor words, preserving the measured Euler quantization.
#[must_use]
pub fn attitude(heading: f64, pitch: f64, roll: f64, axes: [i16; 3]) -> Vec<u8> {
    let mut record = encode_ahrs_record(heading, pitch, roll);
    record.truncate(18);
    record.extend(axes.into_iter().flat_map(i16::to_le_bytes));
    record
}

/// Give a virtual GGA or RMC a fractional epoch and regenerate its checksum.
#[must_use]
pub fn fast_fix(record: &[u8], hundredths: u8) -> Option<Vec<u8>> {
    let src = match record.get(4)? {
        0 => 1,
        2 => 3,
        _ => return None,
    };
    let text = std::str::from_utf8(record.get(8..)?).ok()?;
    let core = text.strip_prefix('$')?.split_once('*')?.0.replacen(
        ".00,",
        &format!(".{:02},", hundredths % 100),
        1,
    );
    let sum = core.bytes().fold(0, |a, b| a ^ b);
    Some(encode_data_record(
        12,
        src,
        32,
        0,
        format!("${core}*{sum:02X}\r\n").as_bytes(),
    ))
}
