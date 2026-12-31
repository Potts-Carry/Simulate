//! Virtual flight telemetry and route generation.
use super::ConnextDeviceSession;
use crate::connext::{
    encode_ahrs_record, encode_data_record,
    plan::{encode_fpn_rp_active_leg_record, encode_fpn_rp_route_record},
};

impl ConnextDeviceSession {
    pub(super) fn full_reply(&self) -> Option<Vec<u8>> {
        self.route_reply
            .clone()
            .or_else(|| encode_fpn_rp_route_record(&self.route).ok())
    }

    pub(super) fn encode_active_leg_record(&self) -> Option<Vec<u8>> {
        if self.leg_reply.is_some() {
            return self.leg_reply.clone();
        }
        let from = self.route.get(self.active_leg_index)?;
        let to = self.route.get(self.active_leg_index.saturating_add(1))?;
        encode_fpn_rp_active_leg_record(from, to).ok()
    }

    pub(super) fn encode_full_route_and_leg(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if let Some(rec) = self.full_reply() {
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

impl ConnextDeviceSession {
    /// Supply full and active replies independently to simulate polled holds,
    /// OBS course changes or explicit clears. None restores normal generation.
    ///
    /// # Errors
    /// Rejects non-reply or oversized records.
    pub fn set_guidance_replies(
        &mut self,
        route: Option<&str>,
        leg: Option<&str>,
    ) -> Result<(), flightdeck_ownship::error::FlightDeckError> {
        let reply = |source, body: &str| {
            if !(body == "FPN/RP" || body.starts_with("FPN/RP:"))
                || body.len() > 4088
                || !body.is_ascii()
            {
                return Err(flightdeck_ownship::error::FlightDeckError::ConnextRecord {
                    reason: "Invalid virtual panel reply".into(),
                });
            }
            Ok(encode_data_record(12, source, 80, 4096, body.as_bytes()))
        };
        let full = route.map(|r| reply(2, r)).transpose()?;
        self.leg_reply = leg.map(|r| reply(16, r)).transpose()?;
        self.route_reply = full;
        Ok(())
    }
}
