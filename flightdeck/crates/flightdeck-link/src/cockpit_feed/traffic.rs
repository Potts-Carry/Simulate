//! Compact binary `TrafficBatch` codec (`msg_type = 2`, max 16 targets, `<= 824 B` total UDP).

use super::codec::{encode_header, get_f32, get_f64, get_i32, get_u32, put_bytes};
use super::crypto::{build_nonce, seal_in_place};
use super::{
    COCKPIT_FEED_KEY_LEN, COCKPIT_FEED_VERSION, CockpitFeedError, CockpitFrameHeader,
    CockpitMsgType, HEADER_LEN, TAG_LEN,
};

/// Maximum number of nearby traffic targets carried in one `TrafficBatch` datagram.
pub const MAX_TRAFFIC_BATCH_TARGETS: usize = 16;
/// Fixed encoded size of one [`TrafficBatchEntry`] (`48` bytes).
pub const TRAFFIC_ENTRY_LEN: usize = 48;
/// Fixed batch header size (`tx_mono_us: u64`, `count: u8`, `reserved: [u8; 3]`, `ownship_icao24: u32`).
const TRAFFIC_BATCH_HEADER_LEN: usize = 16;
/// Maximum wire size of a `TrafficBatch` frame (`24 + 16 + 16*48 + 16 = 824 <= 1100` bytes).
pub const TRAFFIC_BATCH_MAX_FRAME_LEN: usize =
    HEADER_LEN + TRAFFIC_BATCH_HEADER_LEN + MAX_TRAFFIC_BATCH_TARGETS * TRAFFIC_ENTRY_LEN + TAG_LEN;

/// Compact 48-byte nearby traffic target record carried in `msg_type = 2`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrafficBatchEntry {
    /// 24-bit ICAO / track address (`0x00FF_FFFF` masked).
    pub icao24: u32,
    /// Latitude in degrees.
    pub lat_deg: f64,
    /// Longitude in degrees.
    pub lon_deg: f64,
    /// Pressure / geometric altitude in feet MSL.
    pub alt_ft: f32,
    /// True ground track in degrees `[0, 360)` (`NaN` if unknown).
    pub track_deg: f32,
    /// Ground speed in knots.
    pub gs_kt: f32,
    /// Vertical speed in feet per minute.
    pub vs_fpm: i32,
    /// ASCII callsign padded with `0x00` (up to 8 bytes).
    pub callsign: [u8; 8],
    /// Corroborating source mask (`SOURCE_MASK_*`).
    pub source_mask: u8,
    /// Flags (`bit 0 = airborne`, `bit 1 = traffic_alert`).
    pub flags: u8,
    /// Age of the target's position observation relative to batch `tx_mono_us` in milliseconds.
    pub obs_age_ms: u16,
}

/// Low-frequency fused ADS-B/panel traffic snapshot (`msg_type = 2`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrafficBatchPayload {
    /// Sender monotonic timestamp in microseconds.
    pub tx_mono_us: u64,
    /// Ownship 24-bit ICAO Mode-S address (`0` if unknown) for ADS-B shadow omission.
    pub ownship_icao24: u32,
    /// Up to [`MAX_TRAFFIC_BATCH_TARGETS`] nearby targets.
    pub targets: Vec<TrafficBatchEntry>,
}

/// Encodes `payload` into compact binary plaintext bytes.
///
/// # Errors
///
/// Returns [`CockpitFeedError::BatchOverflow`] if `targets.len() > MAX_TRAFFIC_BATCH_TARGETS`.
pub fn encode_traffic_batch_payload(
    payload: &TrafficBatchPayload,
) -> Result<Vec<u8>, CockpitFeedError> {
    if payload.targets.len() > MAX_TRAFFIC_BATCH_TARGETS {
        return Err(CockpitFeedError::BatchOverflow);
    }
    let total_len = TRAFFIC_BATCH_HEADER_LEN
        .saturating_add(payload.targets.len().saturating_mul(TRAFFIC_ENTRY_LEN));
    let mut out = vec![0_u8; total_len];
    put_bytes(&mut out, 0, &payload.tx_mono_us.to_le_bytes());
    if let Some(b) = out.get_mut(8) {
        *b = payload.targets.len() as u8;
    }
    put_bytes(&mut out, 12, &payload.ownship_icao24.to_le_bytes());
    for (idx, entry) in payload.targets.iter().enumerate() {
        let base = TRAFFIC_BATCH_HEADER_LEN.saturating_add(idx.saturating_mul(TRAFFIC_ENTRY_LEN));
        put_bytes(&mut out, base, &entry.icao24.to_le_bytes());
        put_bytes(&mut out, base + 4, &entry.lat_deg.to_le_bytes());
        put_bytes(&mut out, base + 12, &entry.lon_deg.to_le_bytes());
        put_bytes(&mut out, base + 20, &entry.alt_ft.to_le_bytes());
        put_bytes(&mut out, base + 24, &entry.track_deg.to_le_bytes());
        put_bytes(&mut out, base + 28, &entry.gs_kt.to_le_bytes());
        put_bytes(&mut out, base + 32, &entry.vs_fpm.to_le_bytes());
        put_bytes(&mut out, base + 36, &entry.callsign);
        if let Some(b) = out.get_mut(base + 44) {
            *b = entry.source_mask;
        }
        if let Some(b) = out.get_mut(base + 45) {
            *b = entry.flags;
        }
        put_bytes(&mut out, base + 46, &entry.obs_age_ms.to_le_bytes());
    }
    Ok(out)
}

/// Decodes compact binary plaintext bytes back into a [`TrafficBatchPayload`].
///
/// # Errors
///
/// Returns [`CockpitFeedError::InvalidLength`] or [`CockpitFeedError::BatchOverflow`].
pub fn decode_traffic_batch_payload(raw: &[u8]) -> Result<TrafficBatchPayload, CockpitFeedError> {
    if raw.len() < TRAFFIC_BATCH_HEADER_LEN {
        return Err(CockpitFeedError::InvalidLength);
    }
    let tx_mono_us = {
        let bytes: [u8; 8] = raw
            .get(0..8)
            .ok_or(CockpitFeedError::InvalidLength)?
            .try_into()
            .map_err(|_| CockpitFeedError::InvalidLength)?;
        u64::from_le_bytes(bytes)
    };
    let count = usize::from(*raw.get(8).ok_or(CockpitFeedError::InvalidLength)?);
    let ownship_icao24 = get_u32(raw, 12)?;
    if count > MAX_TRAFFIC_BATCH_TARGETS {
        return Err(CockpitFeedError::BatchOverflow);
    }
    let expected = TRAFFIC_BATCH_HEADER_LEN.saturating_add(count.saturating_mul(TRAFFIC_ENTRY_LEN));
    if raw.len() != expected {
        return Err(CockpitFeedError::InvalidLength);
    }
    let mut targets = Vec::with_capacity(count);
    for idx in 0..count {
        let base = TRAFFIC_BATCH_HEADER_LEN.saturating_add(idx.saturating_mul(TRAFFIC_ENTRY_LEN));
        let callsign: [u8; 8] = raw
            .get(base + 36..base + 44)
            .ok_or(CockpitFeedError::InvalidLength)?
            .try_into()
            .map_err(|_| CockpitFeedError::InvalidLength)?;
        let obs_age_bytes: [u8; 2] = raw
            .get(base + 46..base + 48)
            .ok_or(CockpitFeedError::InvalidLength)?
            .try_into()
            .map_err(|_| CockpitFeedError::InvalidLength)?;
        targets.push(TrafficBatchEntry {
            icao24: get_u32(raw, base)?,
            lat_deg: get_f64(raw, base + 4)?,
            lon_deg: get_f64(raw, base + 12)?,
            alt_ft: get_f32(raw, base + 20)?,
            track_deg: get_f32(raw, base + 24)?,
            gs_kt: get_f32(raw, base + 28)?,
            vs_fpm: get_i32(raw, base + 32)?,
            callsign,
            source_mask: *raw.get(base + 44).ok_or(CockpitFeedError::InvalidLength)?,
            flags: *raw.get(base + 45).ok_or(CockpitFeedError::InvalidLength)?,
            obs_age_ms: u16::from_le_bytes(obs_age_bytes),
        });
    }
    Ok(TrafficBatchPayload {
        tx_mono_us,
        ownship_icao24,
        targets,
    })
}

/// Encodes and encrypts a `TrafficBatch` UDP datagram (`<= 824 B`).
///
/// # Errors
///
/// Returns [`CockpitFeedError`] if the batch overflows or AEAD encryption fails.
pub fn encode_traffic_batch_frame(
    key: &[u8; COCKPIT_FEED_KEY_LEN],
    header: &CockpitFrameHeader,
    payload: &TrafficBatchPayload,
) -> Result<Vec<u8>, CockpitFeedError> {
    let mut hdr = *header;
    hdr.version = COCKPIT_FEED_VERSION;
    hdr.msg_type = CockpitMsgType::TrafficBatch;
    let mut header_bytes = [0_u8; HEADER_LEN];
    encode_header(&hdr, &mut header_bytes);
    let mut body = encode_traffic_batch_payload(payload)?;
    let nonce = build_nonce(hdr.sender_id, hdr.nonce_epoch, hdr.seq);
    let tag = seal_in_place(key, &nonce, &header_bytes, &mut body)?;
    let mut frame = Vec::with_capacity(
        HEADER_LEN
            .saturating_add(body.len())
            .saturating_add(TAG_LEN),
    );
    frame.extend_from_slice(&header_bytes);
    frame.extend_from_slice(&body);
    frame.extend_from_slice(&tag);
    Ok(frame)
}
