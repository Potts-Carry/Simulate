//! End-to-end encryption (`XChaCha20-Poly1305` + `HKDF-SHA256` + AAD) for `doc-sync`.
//!
//! Wire envelope format:
//! `[version: 1B = 0x01][key_id: 8B][nonce: 24B][XChaCha20-Poly1305 ciphertext + 16B tag]`.
//!
//! `key_id` is the first 8 bytes of `SHA-256("sokoly-smk-id-v1:" || smk)`, enabling
//! anti-split-brain detection before uploading or decrypting without revealing the SMK.

use std::fmt;

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::error::StoreError;

mod group_key;
mod keywrap;
pub use group_key::{
    GROUP_KEY_WRAP_VERSION, GroupKeyWrap, OperationKeyEnvelope, WRAPPED_GROUP_KEY_LEN,
};
pub use keywrap::{
    PRF_KDF_VERSION, PRF_SALT_LEN, PRF_SECRET_LEN, WRAPPED_SMK_LEN, WrappedSmk, derive_prf_salt,
    global_prf_eval_salt, unwrap_smk_with_prf, wrap_smk_with_prf_and_nonce,
};
#[cfg(not(target_arch = "wasm32"))]
pub use keywrap::{wrap_smk_with_prf, wrap_smk_with_prf_salt};

/// Current binary E2EE envelope version.
pub const E2EE_VERSION: u8 = 1;
/// Required length of a Sync Master Key (SMK) in bytes.
pub const SMK_LEN: usize = 32;
/// Length of the public SMK fingerprint in bytes.
pub const KEY_ID_LEN: usize = 8;
/// Length of an XChaCha20-Poly1305 random nonce in bytes.
pub const NONCE_LEN: usize = 24;
/// Length of a Poly1305 authentication tag in bytes.
pub const TAG_LEN: usize = 16;
/// Header size (`version` + `key_id` + `nonce`).
pub const HEADER_LEN: usize = 1 + KEY_ID_LEN + NONCE_LEN;
/// Minimum valid envelope size (empty plaintext still carries header + tag).
pub const MIN_ENVELOPE_LEN: usize = HEADER_LEN + TAG_LEN;

const KEY_ID_DOMAIN: &[u8] = b"sokoly-smk-id-v1:";
const HKDF_SALT: &[u8] = b"sokoly-doc-sync-v1";
const SHA256_BLOCK_LEN: usize = 64;

/// Discriminates encrypted payloads inside AAD so snapshots and ops cannot be swapped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum EnvelopeKind {
    /// Incremental Loro operation update (`payload_b64`).
    Op = 1,
    /// Compacted Loro document snapshot (`compact_snapshot_b64` / `snapshot_b64`).
    Snapshot = 2,
}

/// Zeroizing 32-byte Sync Master Key paired with its public 8-byte `key_id` fingerprint.
#[derive(Clone)]
pub struct E2eeKeyMaterial {
    smk: Zeroizing<[u8; SMK_LEN]>,
    key_id: [u8; KEY_ID_LEN],
}

impl fmt::Debug for E2eeKeyMaterial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("E2eeKeyMaterial")
            .field("key_id", &self.key_id_hex())
            .finish_non_exhaustive()
    }
}

impl E2eeKeyMaterial {
    /// Constructs key material from a 32-byte SMK and computes its 8-byte `key_id`.
    #[must_use]
    pub fn from_smk(smk: [u8; SMK_LEN]) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(KEY_ID_DOMAIN);
        hasher.update(smk);
        let digest = hasher.finalize();
        let mut key_id = [0_u8; KEY_ID_LEN];
        if let Some(prefix) = digest.get(..KEY_ID_LEN) {
            key_id.copy_from_slice(prefix);
        }
        Self {
            smk: Zeroizing::new(smk),
            key_id,
        }
    }

    /// Parses key material from an arbitrary byte slice, requiring exactly 32 bytes.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::Crypto`] when `slice.len() != 32`.
    pub fn from_slice(slice: &[u8]) -> Result<Self, StoreError> {
        let bytes: [u8; SMK_LEN] = slice
            .try_into()
            .map_err(|_| StoreError::Crypto("SMK must be exactly 32 bytes".to_owned()))?;
        Ok(Self::from_smk(bytes))
    }

    /// Public 8-byte fingerprint of the SMK (`SHA-256("sokoly-smk-id-v1:" || smk)[0..8]`).
    #[must_use]
    pub const fn key_id(&self) -> [u8; KEY_ID_LEN] {
        self.key_id
    }

    /// Lowercase hex encoding of [`Self::key_id`] (16 ASCII characters).
    #[must_use]
    pub fn key_id_hex(&self) -> String {
        encode_hex(&self.key_id)
    }

    /// Derives a per-`(user_id, doc_id)` 32-byte subkey using RFC 5869 `HKDF-SHA256`.
    #[must_use]
    pub fn derive_doc_key(&self, user_id: &str, doc_id: &str) -> Zeroizing<[u8; SMK_LEN]> {
        let prk = hmac_sha256(HKDF_SALT, self.smk.as_slice());
        let info = format!("sokoly-doc-sync-v1:{user_id}:{doc_id}");
        let mut okm_input = Vec::with_capacity(info.len().saturating_add(1));
        okm_input.extend_from_slice(info.as_bytes());
        okm_input.push(1_u8);
        let derived = hmac_sha256(&prk, &okm_input);
        Zeroizing::new(derived)
    }

    /// Borrows the raw 32-byte SMK strictly within closure scope for domain-separated key derivation.
    pub fn with_smk_bytes<R>(&self, f: impl FnOnce(&[u8; SMK_LEN]) -> R) -> R {
        f(&self.smk)
    }
}

/// Encodes `bytes` as lowercase hexadecimal.
#[must_use]
pub fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len().saturating_mul(2));
    for &b in bytes {
        let hi = usize::from(b >> 4);
        let lo = usize::from(b & 0x0f);
        if let Some(&hc) = HEX.get(hi) {
            out.push(char::from(hc));
        }
        if let Some(&lc) = HEX.get(lo) {
            out.push(char::from(lc));
        }
    }
    out
}

/// Builds deterministic length-prefixed AAD binding ciphertext to user, doc, kind, and op ID.
#[must_use]
pub fn build_aad(
    version: u8,
    key_id: &[u8; KEY_ID_LEN],
    kind: EnvelopeKind,
    user_id: &str,
    doc_id: &str,
    op_id: &str,
) -> Vec<u8> {
    let cap = 1_usize
        .saturating_add(KEY_ID_LEN)
        .saturating_add(1)
        .saturating_add(12)
        .saturating_add(user_id.len())
        .saturating_add(doc_id.len())
        .saturating_add(op_id.len());
    let mut out = Vec::with_capacity(cap);
    out.push(version);
    out.extend_from_slice(key_id);
    out.push(kind as u8);
    push_len_prefixed(&mut out, user_id.as_bytes());
    push_len_prefixed(&mut out, doc_id.as_bytes());
    push_len_prefixed(&mut out, op_id.as_bytes());
    out
}

/// Reads the public 8-byte `key_id` from an envelope header without requiring the SMK.
///
/// # Errors
///
/// Returns [`StoreError::Crypto`] when `envelope` is too short or uses an unsupported version.
pub fn inspect_envelope_key_id(envelope: &[u8]) -> Result<[u8; KEY_ID_LEN], StoreError> {
    if envelope.len() < MIN_ENVELOPE_LEN {
        return Err(StoreError::Crypto(
            "E2EE envelope shorter than minimum valid size".to_owned(),
        ));
    }
    let version = *envelope
        .first()
        .ok_or_else(|| StoreError::Crypto("missing E2EE version byte".to_owned()))?;
    if version != E2EE_VERSION {
        return Err(StoreError::Crypto(format!(
            "unsupported E2EE envelope version {version}"
        )));
    }
    let slice = envelope
        .get(1..1 + KEY_ID_LEN)
        .ok_or_else(|| StoreError::Crypto("missing E2EE key_id bytes".to_owned()))?;
    slice
        .try_into()
        .map_err(|_| StoreError::Crypto("invalid E2EE key_id length".to_owned()))
}

/// Encrypts `plaintext` with an explicit 24-byte nonce (deterministic testing & WASM helper).
///
/// # Errors
///
/// Returns [`StoreError::Crypto`] if AEAD encryption fails.
pub fn encrypt_with_nonce(
    key: &E2eeKeyMaterial,
    user_id: &str,
    doc_id: &str,
    kind: EnvelopeKind,
    op_id: &str,
    plaintext: &[u8],
    nonce: [u8; NONCE_LEN],
) -> Result<Vec<u8>, StoreError> {
    let subkey = key.derive_doc_key(user_id, doc_id);
    let cipher = XChaCha20Poly1305::new(subkey.as_slice().into());
    let key_id = key.key_id();
    let aad = build_aad(E2EE_VERSION, &key_id, kind, user_id, doc_id, op_id);
    let ct = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|_| StoreError::Crypto("XChaCha20-Poly1305 encryption failed".to_owned()))?;
    let mut envelope = Vec::with_capacity(HEADER_LEN.saturating_add(ct.len()));
    envelope.push(E2EE_VERSION);
    envelope.extend_from_slice(&key_id);
    envelope.extend_from_slice(&nonce);
    envelope.extend_from_slice(&ct);
    Ok(envelope)
}

/// Encrypts `plaintext` with a CSPRNG 192-bit random nonce (`getrandom`).
///
/// # Errors
///
/// Returns [`StoreError::Crypto`] if CSPRNG or encryption fails.
#[cfg(not(target_arch = "wasm32"))]
pub fn encrypt(
    key: &E2eeKeyMaterial,
    user_id: &str,
    doc_id: &str,
    kind: EnvelopeKind,
    op_id: &str,
    plaintext: &[u8],
) -> Result<Vec<u8>, StoreError> {
    let mut nonce = [0_u8; NONCE_LEN];
    getrandom::fill(&mut nonce)
        .map_err(|err| StoreError::Crypto(format!("CSPRNG failed: {err}")))?;
    encrypt_with_nonce(key, user_id, doc_id, kind, op_id, plaintext, nonce)
}

/// Strictly decrypts an E2EE envelope, rejecting plaintext, wrong `key_id`, or tampered AAD.
///
/// # Errors
///
/// Returns [`StoreError::KeyMismatch`] when the envelope carries a different `key_id`, or
/// [`StoreError::Crypto`] for malformed envelopes, unsupported versions, or authentication failure.
pub fn decrypt(
    key: &E2eeKeyMaterial,
    user_id: &str,
    doc_id: &str,
    kind: EnvelopeKind,
    op_id: &str,
    envelope: &[u8],
) -> Result<Vec<u8>, StoreError> {
    let remote_id = inspect_envelope_key_id(envelope)?;
    let expected_id = key.key_id();
    if remote_id != expected_id {
        return Err(StoreError::KeyMismatch {
            expected_key_id: encode_hex(&expected_id),
            remote_key_id: encode_hex(&remote_id),
        });
    }
    let nonce_bytes = envelope
        .get(1 + KEY_ID_LEN..HEADER_LEN)
        .ok_or_else(|| StoreError::Crypto("missing E2EE nonce bytes".to_owned()))?;
    let ciphertext = envelope
        .get(HEADER_LEN..)
        .ok_or_else(|| StoreError::Crypto("missing E2EE ciphertext bytes".to_owned()))?;
    let subkey = key.derive_doc_key(user_id, doc_id);
    let cipher = XChaCha20Poly1305::new(subkey.as_slice().into());
    let aad = build_aad(E2EE_VERSION, &expected_id, kind, user_id, doc_id, op_id);
    cipher
        .decrypt(
            XNonce::from_slice(nonce_bytes),
            Payload {
                msg: ciphertext,
                aad: &aad,
            },
        )
        .map_err(|_| StoreError::Crypto("E2EE authentication or decryption failed".to_owned()))
}

/// Generates a random lowercase RFC 4122 UUID v4 string (`op_id` with zero metadata leakage).
///
/// # Errors
///
/// Returns [`StoreError::Crypto`] if the OS CSPRNG fails.
#[cfg(not(target_arch = "wasm32"))]
pub fn random_uuid_v4() -> Result<String, StoreError> {
    let mut b = [0_u8; 16];
    getrandom::fill(&mut b).map_err(|err| StoreError::Crypto(format!("CSPRNG failed: {err}")))?;
    if let Some(v) = b.get_mut(6) {
        *v = (*v & 0x0f) | 0x40;
    }
    if let Some(v) = b.get_mut(8) {
        *v = (*v & 0x3f) | 0x80;
    }
    let p1 = encode_hex(b.get(..4).unwrap_or(&[]));
    let p2 = encode_hex(b.get(4..6).unwrap_or(&[]));
    let p3 = encode_hex(b.get(6..8).unwrap_or(&[]));
    let p4 = encode_hex(b.get(8..10).unwrap_or(&[]));
    let p5 = encode_hex(b.get(10..16).unwrap_or(&[]));
    Ok(format!("{p1}-{p2}-{p3}-{p4}-{p5}"))
}

pub(crate) fn push_len_prefixed(out: &mut Vec<u8>, bytes: &[u8]) {
    let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(bytes);
}

pub(crate) fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut key_block = Zeroizing::new([0_u8; SHA256_BLOCK_LEN]);
    if key.len() > SHA256_BLOCK_LEN {
        let hashed = Sha256::digest(key);
        if let Some(dest) = key_block.get_mut(..hashed.len()) {
            dest.copy_from_slice(&hashed);
        }
    } else if let Some(dest) = key_block.get_mut(..key.len()) {
        dest.copy_from_slice(key);
    }

    let mut ipad = Zeroizing::new([0x36_u8; SHA256_BLOCK_LEN]);
    let mut opad = Zeroizing::new([0x5c_u8; SHA256_BLOCK_LEN]);
    for (idx, &k) in key_block.iter().enumerate() {
        if let Some(i) = ipad.get_mut(idx) {
            *i ^= k;
        }
        if let Some(o) = opad.get_mut(idx) {
            *o ^= k;
        }
    }

    let mut inner = Sha256::new();
    inner.update(ipad.as_slice());
    inner.update(data);
    let inner_digest = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad.as_slice());
    outer.update(inner_digest);
    let outer_digest = outer.finalize();

    let mut out = [0_u8; 32];
    out.copy_from_slice(&outer_digest);
    out
}
