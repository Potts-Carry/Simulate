//! Zero-allocation, `ChaCha20-Poly1305`-authenticated binary UDP/AWDL cockpit telemetry feed
//! (`iOS` iPhone/iPad → `visionOS` Vision Pro).
//!
//! Wire layout (little-endian, single UDP datagram, zero JSON):
//! - Bytes `0..24`: plaintext header (AAD)
//! - Bytes `24..24+N`: `ChaCha20-Poly1305` ciphertext
//! - Bytes `24+N..40+N`: 16-byte Poly1305 authentication tag
//!
//! The 12-byte AEAD nonce is derived deterministically from `(sender_id as u32, nonce_epoch, seq)`
//! with zero wire overhead.

mod codec;
mod crypto;
mod replay;
mod traffic;

pub use crypto::{derive_cockpit_feed_key, uid_hash_hex};
pub use replay::ReplayTracker;
pub use traffic::{
    MAX_TRAFFIC_BATCH_TARGETS, TRAFFIC_BATCH_MAX_FRAME_LEN, TRAFFIC_ENTRY_LEN, TrafficBatchEntry,
    TrafficBatchPayload, decode_traffic_batch_payload, encode_traffic_batch_frame,
    encode_traffic_batch_payload,
};

use thiserror::Error;

/// Plaintext magic prefix (`"SKFD"`).
pub const COCKPIT_FEED_MAGIC: [u8; 4] = *b"SKFD";
/// Current wire format version.
pub const COCKPIT_FEED_VERSION: u8 = 1;
/// Plaintext header size (AAD) in bytes.
pub const HEADER_LEN: usize = 24;
/// Poly1305 authentication tag length in bytes.
pub const TAG_LEN: usize = 16;
/// Fixed plaintext length of [`CockpitStatePayload`] in bytes.
pub const STATE_PAYLOAD_LEN: usize = 88;
/// Fixed total wire length of an encrypted `AttitudeNavState` UDP frame (`24 + 88 + 16 = 128`).
pub const STATE_FRAME_LEN: usize = HEADER_LEN + STATE_PAYLOAD_LEN + TAG_LEN;
/// Key size in bytes (`ChaCha20-Poly1305`).
pub const COCKPIT_FEED_KEY_LEN: usize = 32;

/// Priority tier: Garmin Connext AHRS + GNSS.
pub const PRIO_CONNEXT_AHRS_GNSS: u8 = 100;
/// Priority tier: Garmin Connext AHRS without GNSS fix.
pub const PRIO_CONNEXT_AHRS_ONLY: u8 = 90;
/// Priority tier: GDL-90 AHRS + GNSS.
pub const PRIO_GDL90_AHRS_GNSS: u8 = 80;
/// Priority tier: GDL-90 AHRS without GNSS fix.
pub const PRIO_GDL90_AHRS_ONLY: u8 = 70;
/// Priority tier: Garmin Connext GNSS-only panel (`GPS 175` / `GNC 355`).
pub const PRIO_CONNEXT_GNSS_ONLY: u8 = 60;
/// Priority tier: GDL-90 GNSS-only receiver.
pub const PRIO_GDL90_GNSS_ONLY: u8 = 40;
/// Priority tier: caged host device IMU (+ optional device GNSS).
pub const PRIO_CAGED_DEVICE_IMU_GNSS: u8 = 20;

/// Header flag: `att_quat_body_to_enu` is valid.
pub const FLAG_HAS_ATTITUDE: u8 = 1 << 0;
/// Header flag: `body_rates_rps` is valid.
pub const FLAG_HAS_RATES: u8 = 1 << 1;
/// Header flag: position (`lat_deg`, `lon_deg`, and altitude/track/speed) is valid.
pub const FLAG_HAS_POSITION: u8 = 1 << 2;
/// Header flag: air-data fields (`ias_kt`, `baro_alt_ft`, `vsi_fpm`) contain live readings.
pub const FLAG_HAS_AIRDATA: u8 = 1 << 3;
/// Header flag: attitude came from a mount-caged host device IMU (`MountMatrix`).
pub const FLAG_MOUNT_CAGED: u8 = 1 << 4;

/// Fine-grained source bit: Garmin Connext AHRS.
pub const SRC_CONNEXT_AHRS: u16 = 1 << 0;
/// Fine-grained source bit: Garmin Connext GNSS.
pub const SRC_CONNEXT_GNSS: u16 = 1 << 1;
/// Fine-grained source bit: GDL-90 AHRS.
pub const SRC_GDL90_AHRS: u16 = 1 << 2;
/// Fine-grained source bit: GDL-90 GNSS.
pub const SRC_GDL90_GNSS: u16 = 1 << 3;
/// Fine-grained source bit: caged host device IMU.
pub const SRC_CAGED_DEVICE_IMU: u16 = 1 << 4;
/// Fine-grained source bit: host device internal GNSS/baro.
pub const SRC_DEVICE_GNSS: u16 = 1 << 5;

/// Wire message type discriminant in header byte 5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum CockpitMsgType {
    /// High-frequency ownship attitude, body angular rates, and navigation state (`128 B` frame).
    AttitudeNavState = 1,
    /// Low-frequency fused ADS-B/panel traffic snapshot (`1-2 Hz`, `<= 1100 B`).
    TrafficBatch = 2,
    /// Reserved for low-frequency active route transfer.
    ActiveRoute = 3,
}

impl CockpitMsgType {
    /// Parses a wire `msg_type` byte.
    #[must_use]
    pub const fn from_u8(byte: u8) -> Option<Self> {
        match byte {
            1 => Some(Self::AttitudeNavState),
            2 => Some(Self::TrafficBatch),
            3 => Some(Self::ActiveRoute),
            _ => None,
        }
    }
}

/// Plaintext 24-byte frame header authenticated as AEAD Associated Data (AAD).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CockpitFrameHeader {
    /// Wire format version (`COCKPIT_FEED_VERSION`).
    pub version: u8,
    /// Message type discriminant.
    pub msg_type: CockpitMsgType,
    /// Sender arbitration priority (`20..=100`).
    pub source_priority: u8,
    /// Presence / mount flags (`FLAG_*`).
    pub flags: u8,
    /// Stable 64-bit sender device identifier.
    pub sender_id: u64,
    /// Monotonic sequence number per `(sender_id, nonce_epoch)`.
    pub seq: u32,
    /// Random per-launch epoch preventing ChaCha20 nonce reuse after sender restart.
    pub nonce_epoch: u32,
}

/// Fixed 88-byte high-frequency aircraft-body state payload (`msg_type = 1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CockpitStatePayload {
    /// Sender monotonic clock timestamp in microseconds.
    pub tx_mono_us: u64,
    /// Sender processing delay from raw panel RX to UDP TX in microseconds.
    pub rx_to_tx_us: u32,
    /// Fine-grained source bitmask (`SRC_*`).
    pub source_mask: u16,
    /// Reserved alignment field (always `0`).
    pub reserved: u16,
    /// Unit quaternion `[w, x, y, z]` rotating Aircraft Body `(Right, Forward, Up)` to ENU.
    pub att_quat_body_to_enu: [f32; 4],
    /// Body-frame angular rates `[p, q, r]` in `rad/s`.
    pub body_rates_rps: [f32; 3],
    /// Geodetic latitude in degrees (`NaN` if invalid).
    pub lat_deg: f64,
    /// Geodetic longitude in degrees (`NaN` if invalid).
    pub lon_deg: f64,
    /// Geometric altitude above MSL in metres (`NaN` if unavailable).
    pub alt_msl_m: f32,
    /// Barometric pressure altitude in feet (`NaN` if unavailable).
    pub baro_alt_ft: f32,
    /// Indicated airspeed in knots (`NaN` if unavailable).
    pub ias_kt: f32,
    /// Ground speed in knots (`NaN` if unavailable).
    pub gs_kt: f32,
    /// True ground track in degrees `[0, 360)` (`NaN` if unavailable).
    pub track_true_deg: f32,
    /// Vertical speed in feet per minute (`NaN` if unavailable).
    pub vsi_fpm: f32,
    /// Magnetic heading in degrees `[0, 360)` (`NaN` if unavailable).
    pub heading_mag_deg: f32,
}

impl Default for CockpitStatePayload {
    fn default() -> Self {
        Self {
            tx_mono_us: 0,
            rx_to_tx_us: 0,
            source_mask: 0,
            reserved: 0,
            att_quat_body_to_enu: [1.0, 0.0, 0.0, 0.0],
            body_rates_rps: [0.0, 0.0, 0.0],
            lat_deg: f64::NAN,
            lon_deg: f64::NAN,
            alt_msl_m: f32::NAN,
            baro_alt_ft: f32::NAN,
            ias_kt: f32::NAN,
            gs_kt: f32::NAN,
            track_true_deg: f32::NAN,
            vsi_fpm: f32::NAN,
            heading_mag_deg: f32::NAN,
        }
    }
}

/// Decoded and AEAD-authenticated cockpit feed frame.
#[derive(Clone, Debug, PartialEq)]
pub enum DecodedCockpitFrame {
    /// High-frequency attitude/rate/navigation state.
    State {
        /// Authenticated frame header.
        header: CockpitFrameHeader,
        /// Decrypted state payload.
        payload: CockpitStatePayload,
    },
    /// Low-frequency fused traffic batch.
    Traffic {
        /// Authenticated frame header.
        header: CockpitFrameHeader,
        /// Decrypted traffic batch payload.
        payload: TrafficBatchPayload,
    },
}

/// Typed errors returned by `cockpit_feed` encoding, decoding, and replay protection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum CockpitFeedError {
    /// Packet shorter than minimum valid frame size or payload length mismatch.
    #[error("cockpit feed frame length is invalid")]
    InvalidLength,
    /// Missing or wrong `SKFD` magic prefix.
    #[error("cockpit feed magic header mismatch")]
    BadMagic,
    /// Unsupported wire version byte.
    #[error("cockpit feed version {0} is unsupported")]
    UnsupportedVersion(u8),
    /// Unknown message type discriminant.
    #[error("cockpit feed message type {0} is unknown")]
    UnknownMsgType(u8),
    /// AEAD tag verification failed (wrong key, tampered AAD, or corrupted ciphertext).
    #[error("cockpit feed AEAD authentication failed")]
    AuthFailed,
    /// Duplicate, stale (`> 64` behind), or old-epoch sequence number rejected.
    #[error("cockpit feed frame rejected by replay window")]
    ReplayRejected,
    /// Traffic batch exceeded [`MAX_TRAFFIC_BATCH_TARGETS`] or output capacity.
    #[error("cockpit feed batch payload exceeds limit")]
    BatchOverflow,
}

/// Encodes and encrypts an `AttitudeNavState` frame into caller-provided `out_buf` with **zero heap allocations**.
///
/// Returns [`STATE_FRAME_LEN`] (`128` bytes) on success.
///
/// # Errors
///
/// Returns [`CockpitFeedError::AuthFailed`] if AEAD in-place encryption fails.
pub fn encode_state_frame(
    key: &[u8; COCKPIT_FEED_KEY_LEN],
    header: &CockpitFrameHeader,
    payload: &CockpitStatePayload,
    out_buf: &mut [u8; STATE_FRAME_LEN],
) -> Result<usize, CockpitFeedError> {
    let mut hdr = *header;
    hdr.version = COCKPIT_FEED_VERSION;
    hdr.msg_type = CockpitMsgType::AttitudeNavState;

    let mut header_bytes = [0_u8; HEADER_LEN];
    codec::encode_header(&hdr, &mut header_bytes);
    let mut plain = [0_u8; STATE_PAYLOAD_LEN];
    codec::encode_state_payload(payload, &mut plain);

    let nonce = crypto::build_nonce(hdr.sender_id, hdr.nonce_epoch, hdr.seq);
    let tag = crypto::seal_in_place(key, &nonce, &header_bytes, &mut plain)?;

    if let Some(dst) = out_buf.get_mut(..HEADER_LEN) {
        dst.copy_from_slice(&header_bytes);
    }
    if let Some(dst) = out_buf.get_mut(HEADER_LEN..HEADER_LEN + STATE_PAYLOAD_LEN) {
        dst.copy_from_slice(&plain);
    }
    if let Some(dst) = out_buf.get_mut(HEADER_LEN + STATE_PAYLOAD_LEN..STATE_FRAME_LEN) {
        dst.copy_from_slice(&tag);
    }
    Ok(STATE_FRAME_LEN)
}

/// Validates header, checks replay without mutating state, verifies `ChaCha20-Poly1305` AEAD,
/// commits the replay window **only after authentication succeeds**, and decodes the payload.
///
/// # Errors
///
/// Returns [`CockpitFeedError`] for malformed headers, replay violations, or failed AEAD tags.
pub fn decode_frame(
    key: &[u8; COCKPIT_FEED_KEY_LEN],
    raw: &[u8],
    replay: &mut ReplayTracker,
) -> Result<DecodedCockpitFrame, CockpitFeedError> {
    let header_bytes = raw
        .get(..HEADER_LEN)
        .ok_or(CockpitFeedError::InvalidLength)?;
    let header = codec::decode_header(header_bytes)?;
    replay.check(header.sender_id, header.nonce_epoch, header.seq)?;

    let body = raw
        .get(HEADER_LEN..)
        .ok_or(CockpitFeedError::InvalidLength)?;
    if body.len() < TAG_LEN {
        return Err(CockpitFeedError::InvalidLength);
    }
    let ct_len = body.len().saturating_sub(TAG_LEN);
    let ct = body.get(..ct_len).ok_or(CockpitFeedError::InvalidLength)?;
    let tag_slice = body
        .get(ct_len..body.len())
        .ok_or(CockpitFeedError::InvalidLength)?;
    let tag: [u8; TAG_LEN] = tag_slice
        .try_into()
        .map_err(|_| CockpitFeedError::InvalidLength)?;
    let nonce = crypto::build_nonce(header.sender_id, header.nonce_epoch, header.seq);

    match header.msg_type {
        CockpitMsgType::AttitudeNavState => {
            if ct_len != STATE_PAYLOAD_LEN {
                return Err(CockpitFeedError::InvalidLength);
            }
            let mut buf = [0_u8; STATE_PAYLOAD_LEN];
            buf.copy_from_slice(ct);
            crypto::open_in_place(key, &nonce, header_bytes, &mut buf, &tag)?;
            replay.commit(header.sender_id, header.nonce_epoch, header.seq);
            let payload = codec::decode_state_payload(&buf)?;
            Ok(DecodedCockpitFrame::State { header, payload })
        }
        CockpitMsgType::TrafficBatch => {
            if raw.len() > TRAFFIC_BATCH_MAX_FRAME_LEN {
                return Err(CockpitFeedError::InvalidLength);
            }
            let mut buf = ct.to_vec();
            crypto::open_in_place(key, &nonce, header_bytes, &mut buf, &tag)?;
            replay.commit(header.sender_id, header.nonce_epoch, header.seq);
            let payload = decode_traffic_batch_payload(&buf)?;
            Ok(DecodedCockpitFrame::Traffic { header, payload })
        }
        CockpitMsgType::ActiveRoute => Err(CockpitFeedError::UnknownMsgType(3)),
    }
}
