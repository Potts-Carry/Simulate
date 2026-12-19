//! Zero-allocation little-endian codec for the 24-byte header and 88-byte `CockpitStatePayload`.

use super::{
    COCKPIT_FEED_MAGIC, COCKPIT_FEED_VERSION, CockpitFeedError, CockpitFrameHeader, CockpitMsgType,
    CockpitStatePayload, HEADER_LEN, STATE_PAYLOAD_LEN,
};

pub(super) fn encode_header(header: &CockpitFrameHeader, out: &mut [u8; HEADER_LEN]) {
    if let Some(dst) = out.get_mut(0..4) {
        dst.copy_from_slice(&COCKPIT_FEED_MAGIC);
    }
    if let Some(b) = out.get_mut(4) {
        *b = header.version;
    }
    if let Some(b) = out.get_mut(5) {
        *b = header.msg_type as u8;
    }
    if let Some(b) = out.get_mut(6) {
        *b = header.source_priority;
    }
    if let Some(b) = out.get_mut(7) {
        *b = header.flags;
    }
    put_bytes(out, 8, &header.sender_id.to_le_bytes());
    put_bytes(out, 16, &header.seq.to_le_bytes());
    put_bytes(out, 20, &header.nonce_epoch.to_le_bytes());
}

pub(super) fn decode_header(raw: &[u8]) -> Result<CockpitFrameHeader, CockpitFeedError> {
    if raw.len() != HEADER_LEN {
        return Err(CockpitFeedError::InvalidLength);
    }
    let magic = raw.get(0..4).ok_or(CockpitFeedError::InvalidLength)?;
    if magic != COCKPIT_FEED_MAGIC {
        return Err(CockpitFeedError::BadMagic);
    }
    let version = *raw.get(4).ok_or(CockpitFeedError::InvalidLength)?;
    if version != COCKPIT_FEED_VERSION {
        return Err(CockpitFeedError::UnsupportedVersion(version));
    }
    let msg_byte = *raw.get(5).ok_or(CockpitFeedError::InvalidLength)?;
    let msg_type =
        CockpitMsgType::from_u8(msg_byte).ok_or(CockpitFeedError::UnknownMsgType(msg_byte))?;
    let source_priority = *raw.get(6).ok_or(CockpitFeedError::InvalidLength)?;
    let flags = *raw.get(7).ok_or(CockpitFeedError::InvalidLength)?;
    Ok(CockpitFrameHeader {
        version,
        msg_type,
        source_priority,
        flags,
        sender_id: get_u64(raw, 8)?,
        seq: get_u32(raw, 16)?,
        nonce_epoch: get_u32(raw, 20)?,
    })
}

pub(super) fn encode_state_payload(
    payload: &CockpitStatePayload,
    out: &mut [u8; STATE_PAYLOAD_LEN],
) {
    put_bytes(out, 0, &payload.tx_mono_us.to_le_bytes());
    put_bytes(out, 8, &payload.rx_to_tx_us.to_le_bytes());
    put_bytes(out, 12, &payload.source_mask.to_le_bytes());
    put_bytes(out, 14, &payload.reserved.to_le_bytes());
    put_bytes(out, 16, &payload.att_quat_body_to_enu[0].to_le_bytes());
    put_bytes(out, 20, &payload.att_quat_body_to_enu[1].to_le_bytes());
    put_bytes(out, 24, &payload.att_quat_body_to_enu[2].to_le_bytes());
    put_bytes(out, 28, &payload.att_quat_body_to_enu[3].to_le_bytes());
    put_bytes(out, 32, &payload.body_rates_rps[0].to_le_bytes());
    put_bytes(out, 36, &payload.body_rates_rps[1].to_le_bytes());
    put_bytes(out, 40, &payload.body_rates_rps[2].to_le_bytes());
    put_bytes(out, 44, &payload.lat_deg.to_le_bytes());
    put_bytes(out, 52, &payload.lon_deg.to_le_bytes());
    put_bytes(out, 60, &payload.alt_msl_m.to_le_bytes());
    put_bytes(out, 64, &payload.baro_alt_ft.to_le_bytes());
    put_bytes(out, 68, &payload.ias_kt.to_le_bytes());
    put_bytes(out, 72, &payload.gs_kt.to_le_bytes());
    put_bytes(out, 76, &payload.track_true_deg.to_le_bytes());
    put_bytes(out, 80, &payload.vsi_fpm.to_le_bytes());
    put_bytes(out, 84, &payload.heading_mag_deg.to_le_bytes());
}

pub(super) fn decode_state_payload(raw: &[u8]) -> Result<CockpitStatePayload, CockpitFeedError> {
    if raw.len() != STATE_PAYLOAD_LEN {
        return Err(CockpitFeedError::InvalidLength);
    }
    Ok(CockpitStatePayload {
        tx_mono_us: get_u64(raw, 0)?,
        rx_to_tx_us: get_u32(raw, 8)?,
        source_mask: get_u16(raw, 12)?,
        reserved: get_u16(raw, 14)?,
        att_quat_body_to_enu: [
            get_f32(raw, 16)?,
            get_f32(raw, 20)?,
            get_f32(raw, 24)?,
            get_f32(raw, 28)?,
        ],
        body_rates_rps: [get_f32(raw, 32)?, get_f32(raw, 36)?, get_f32(raw, 40)?],
        lat_deg: get_f64(raw, 44)?,
        lon_deg: get_f64(raw, 52)?,
        alt_msl_m: get_f32(raw, 60)?,
        baro_alt_ft: get_f32(raw, 64)?,
        ias_kt: get_f32(raw, 68)?,
        gs_kt: get_f32(raw, 72)?,
        track_true_deg: get_f32(raw, 76)?,
        vsi_fpm: get_f32(raw, 80)?,
        heading_mag_deg: get_f32(raw, 84)?,
    })
}

pub(super) fn put_bytes(dst: &mut [u8], offset: usize, src: &[u8]) {
    if let Some(slice) = dst.get_mut(offset..offset.saturating_add(src.len())) {
        slice.copy_from_slice(src);
    }
}

pub(super) fn get_u16(src: &[u8], offset: usize) -> Result<u16, CockpitFeedError> {
    let bytes: [u8; 2] = src
        .get(offset..offset.saturating_add(2))
        .ok_or(CockpitFeedError::InvalidLength)?
        .try_into()
        .map_err(|_| CockpitFeedError::InvalidLength)?;
    Ok(u16::from_le_bytes(bytes))
}

pub(super) fn get_u32(src: &[u8], offset: usize) -> Result<u32, CockpitFeedError> {
    let bytes: [u8; 4] = src
        .get(offset..offset.saturating_add(4))
        .ok_or(CockpitFeedError::InvalidLength)?
        .try_into()
        .map_err(|_| CockpitFeedError::InvalidLength)?;
    Ok(u32::from_le_bytes(bytes))
}

pub(super) fn get_i32(src: &[u8], offset: usize) -> Result<i32, CockpitFeedError> {
    let bytes: [u8; 4] = src
        .get(offset..offset.saturating_add(4))
        .ok_or(CockpitFeedError::InvalidLength)?
        .try_into()
        .map_err(|_| CockpitFeedError::InvalidLength)?;
    Ok(i32::from_le_bytes(bytes))
}

pub(super) fn get_u64(src: &[u8], offset: usize) -> Result<u64, CockpitFeedError> {
    let bytes: [u8; 8] = src
        .get(offset..offset.saturating_add(8))
        .ok_or(CockpitFeedError::InvalidLength)?
        .try_into()
        .map_err(|_| CockpitFeedError::InvalidLength)?;
    Ok(u64::from_le_bytes(bytes))
}

pub(super) fn get_f32(src: &[u8], offset: usize) -> Result<f32, CockpitFeedError> {
    Ok(f32::from_bits(get_u32(src, offset)?))
}

pub(super) fn get_f64(src: &[u8], offset: usize) -> Result<f64, CockpitFeedError> {
    Ok(f64::from_bits(get_u64(src, offset)?))
}
