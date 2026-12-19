//! `HKDF-SHA256` key derivation, Bonjour `uid_hash`, nonce construction, and in-place
//! `ChaCha20-Poly1305` AEAD sealing/opening for `cockpit_feed`.

use chacha20poly1305::aead::{AeadInPlace, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce, Tag};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::{COCKPIT_FEED_KEY_LEN, CockpitFeedError, TAG_LEN};

const HKDF_SALT: &[u8] = b"sokoly-cockpit-feed-v1";
const HKDF_INFO_PREFIX: &[u8] = b"sokoly-cockpit-feed-v1:";
const UID_HASH_DOMAIN: &[u8] = b"sokoly-cockpit-feed-uid-v1:";
const SHA256_BLOCK_LEN: usize = 64;

/// Derives a 32-byte `cockpit_feed_key` from a 32-byte E2EE `SMK` and `user_id` via RFC 5869
/// `HKDF-SHA256` with domain separation `"sokoly-cockpit-feed-v1"`.
#[must_use]
pub fn derive_cockpit_feed_key(
    smk: &[u8; COCKPIT_FEED_KEY_LEN],
    user_id: &str,
) -> [u8; COCKPIT_FEED_KEY_LEN] {
    let prk = Zeroizing::new(hmac_sha256(HKDF_SALT, smk));
    let mut info = Zeroizing::new(Vec::with_capacity(
        HKDF_INFO_PREFIX
            .len()
            .saturating_add(user_id.len())
            .saturating_add(1),
    ));
    info.extend_from_slice(HKDF_INFO_PREFIX);
    info.extend_from_slice(user_id.as_bytes());
    info.push(1_u8);
    hmac_sha256(&*prk, &info)
}

/// Computes an 8-character lowercase hex identifier for Bonjour TXT matching (zero PII).
#[must_use]
pub fn uid_hash_hex(user_id: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(UID_HASH_DOMAIN);
    hasher.update(user_id.as_bytes());
    let digest = hasher.finalize();
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(8);
    if let Some(prefix) = digest.get(..4) {
        for &b in prefix {
            if let Some(&hi) = HEX.get(usize::from(b >> 4)) {
                out.push(char::from(hi));
            }
            if let Some(&lo) = HEX.get(usize::from(b & 0x0f)) {
                out.push(char::from(lo));
            }
        }
    }
    out
}

/// Builds the deterministic 12-byte `ChaCha20-Poly1305` nonce `(sender_lo32 || epoch || seq)`.
#[must_use]
pub(super) fn build_nonce(sender_id: u64, nonce_epoch: u32, seq: u32) -> [u8; 12] {
    let mut nonce = [0_u8; 12];
    let sender_lo = (sender_id as u32).to_le_bytes();
    let epoch_bytes = nonce_epoch.to_le_bytes();
    let seq_bytes = seq.to_le_bytes();
    if let Some(dst) = nonce.get_mut(0..4) {
        dst.copy_from_slice(&sender_lo);
    }
    if let Some(dst) = nonce.get_mut(4..8) {
        dst.copy_from_slice(&epoch_bytes);
    }
    if let Some(dst) = nonce.get_mut(8..12) {
        dst.copy_from_slice(&seq_bytes);
    }
    nonce
}

pub(super) fn seal_in_place(
    key: &[u8; COCKPIT_FEED_KEY_LEN],
    nonce: &[u8; 12],
    aad: &[u8],
    buffer: &mut [u8],
) -> Result<[u8; TAG_LEN], CockpitFeedError> {
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    let tag = cipher
        .encrypt_in_place_detached(Nonce::from_slice(nonce), aad, buffer)
        .map_err(|_| CockpitFeedError::AuthFailed)?;
    tag.as_slice()
        .try_into()
        .map_err(|_| CockpitFeedError::AuthFailed)
}

pub(super) fn open_in_place(
    key: &[u8; COCKPIT_FEED_KEY_LEN],
    nonce: &[u8; 12],
    aad: &[u8],
    buffer: &mut [u8],
    tag: &[u8; TAG_LEN],
) -> Result<(), CockpitFeedError> {
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    cipher
        .decrypt_in_place_detached(Nonce::from_slice(nonce), aad, buffer, Tag::from_slice(tag))
        .map_err(|_| CockpitFeedError::AuthFailed)
}

fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut padded = Zeroizing::new([0_u8; SHA256_BLOCK_LEN]);
    if key.len() > SHA256_BLOCK_LEN {
        let hashed = Sha256::digest(key);
        if let Some(dst) = padded.get_mut(..hashed.len()) {
            dst.copy_from_slice(hashed.as_slice());
        }
    } else if let Some(dst) = padded.get_mut(..key.len()) {
        dst.copy_from_slice(key);
    }

    let mut ipad = Zeroizing::new([0x36_u8; SHA256_BLOCK_LEN]);
    let mut opad = Zeroizing::new([0x5c_u8; SHA256_BLOCK_LEN]);
    for ((ip, op), &kb) in ipad.iter_mut().zip(opad.iter_mut()).zip(padded.iter()) {
        *ip ^= kb;
        *op ^= kb;
    }

    let mut inner = Sha256::new();
    inner.update(*ipad);
    inner.update(message);
    let inner_raw = inner.finalize();
    let mut inner_digest = Zeroizing::new([0_u8; 32]);
    inner_digest.copy_from_slice(inner_raw.as_slice());

    let mut outer = Sha256::new();
    outer.update(*opad);
    outer.update(inner_digest.as_slice());
    let digest = outer.finalize();
    let mut out = [0_u8; 32];
    out.copy_from_slice(digest.as_slice());
    out
}
