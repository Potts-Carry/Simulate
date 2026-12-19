//! Passkey PRF KEK-wrap / unwrap primitives for zero-manual-key cross-device E2EE sync.
//!
//! `KEK = HKDF-SHA256(ikm = prf_secret, salt = "sokoly-smk-kek-v1", info = user_id || "\0" || credential_id)`
//! `AAD = len_prefixed("sokoly-smk-wrap-v1", user_id, credential_id, key_id_hex_lower)`
//! `wrapped_smk_b64 = base64([nonce: 24B][XChaCha20-Poly1305(SMK, nonce, AAD) + tag: 16B])`

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::{E2eeKeyMaterial, NONCE_LEN, SMK_LEN, TAG_LEN, hmac_sha256, push_len_prefixed};
use crate::error::StoreError;
use crate::sync_wire::{decode_base64, encode_base64};

/// Current Passkey PRF key-wrap KDF and envelope version.
pub const PRF_KDF_VERSION: u32 = 1;
/// Required byte length of the PRF evaluation salt.
pub const PRF_SALT_LEN: usize = 32;
/// Required byte length of the PRF output secret (`first`).
pub const PRF_SECRET_LEN: usize = 32;
/// Minimum decoded byte length of `wrapped_smk_b64` (`nonce` + 32B SMK + `tag`).
pub const WRAPPED_SMK_LEN: usize = NONCE_LEN + SMK_LEN + TAG_LEN;

const GLOBAL_PRF_EVAL_DOMAIN: &[u8] = b"sokoly-doc-sync-prf-eval-v1";
const USER_PRF_SALT_DOMAIN: &[u8] = b"sokoly-doc-sync-prf-salt-v1:";
const KEK_HKDF_SALT: &[u8] = b"sokoly-smk-kek-v1";
const WRAP_AAD_DOMAIN: &[u8] = b"sokoly-smk-wrap-v1";

/// Serializable encrypted key-wrap envelope stored at `PUT /v1/sync/keywraps/{credential_id}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WrappedSmk {
    /// Public 16-char lowercase hex fingerprint of the wrapped SMK.
    pub key_id: String,
    /// Standard Base64 encoding of the 32-byte PRF evaluation salt used with the authenticator.
    pub prf_salt_b64: String,
    /// Standard Base64 encoding of `[nonce: 24B][ciphertext: 32B][tag: 16B]`.
    pub wrapped_smk_b64: String,
    /// KDF/wrap envelope version (`1`).
    pub kdf_version: u32,
}

/// Deterministic application-wide 32-byte WebAuthn PRF evaluation input (`eval.first`).
///
/// Used when Passkey assertion runs before `user_sub` is known; tenant and credential isolation
/// are strictly enforced via HKDF `info` and AEAD AAD inside [`wrap_smk_with_prf_and_nonce`].
#[must_use]
pub fn global_prf_eval_salt() -> [u8; PRF_SALT_LEN] {
    let digest = Sha256::digest(GLOBAL_PRF_EVAL_DOMAIN);
    let mut out = [0_u8; PRF_SALT_LEN];
    out.copy_from_slice(&digest);
    out
}

/// Deterministic per-user 32-byte WebAuthn PRF salt (`SHA-256("sokoly-doc-sync-prf-salt-v1:" || user_id)`).
#[must_use]
pub fn derive_prf_salt(user_id: &str) -> [u8; PRF_SALT_LEN] {
    let mut hasher = Sha256::new();
    hasher.update(USER_PRF_SALT_DOMAIN);
    hasher.update(user_id.as_bytes());
    let digest = hasher.finalize();
    let mut out = [0_u8; PRF_SALT_LEN];
    out.copy_from_slice(&digest);
    out
}

/// Derives the zeroizing 32-byte KEK from `prf_secret`, `user_id`, and `credential_id`.
fn derive_kek(
    prf_secret: &[u8; PRF_SECRET_LEN],
    user_id: &str,
    credential_id: &str,
) -> Zeroizing<[u8; SMK_LEN]> {
    let prk = hmac_sha256(KEK_HKDF_SALT, prf_secret);
    let cap = user_id
        .len()
        .saturating_add(1)
        .saturating_add(credential_id.len())
        .saturating_add(1);
    let mut info = Zeroizing::new(Vec::with_capacity(cap));
    info.extend_from_slice(user_id.as_bytes());
    info.push(0_u8);
    info.extend_from_slice(credential_id.as_bytes());
    info.push(1_u8);
    Zeroizing::new(hmac_sha256(&prk, info.as_slice()))
}

fn build_wrap_aad(user_id: &str, credential_id: &str, key_id_hex_lower: &str) -> Vec<u8> {
    let cap = WRAP_AAD_DOMAIN
        .len()
        .saturating_add(user_id.len())
        .saturating_add(credential_id.len())
        .saturating_add(key_id_hex_lower.len())
        .saturating_add(16);
    let mut out = Vec::with_capacity(cap);
    push_len_prefixed(&mut out, WRAP_AAD_DOMAIN);
    push_len_prefixed(&mut out, user_id.as_bytes());
    push_len_prefixed(&mut out, credential_id.as_bytes());
    push_len_prefixed(&mut out, key_id_hex_lower.as_bytes());
    out
}

/// Wraps a 32-byte SMK with an explicit PRF salt and 24-byte nonce (deterministic tests & WASM).
///
/// # Errors
///
/// Returns [`StoreError::Crypto`] if `user_id`/`credential_id` is empty or AEAD encryption fails.
pub fn wrap_smk_with_prf_and_nonce(
    smk: &[u8; SMK_LEN],
    prf_secret: &[u8; PRF_SECRET_LEN],
    prf_salt: &[u8; PRF_SALT_LEN],
    user_id: &str,
    credential_id: &str,
    nonce: [u8; NONCE_LEN],
) -> Result<WrappedSmk, StoreError> {
    if user_id.is_empty() || credential_id.is_empty() {
        return Err(StoreError::Crypto(
            "user_id and credential_id must be non-empty".to_owned(),
        ));
    }
    let key_id = E2eeKeyMaterial::from_smk(*smk).key_id_hex();
    let kek = derive_kek(prf_secret, user_id, credential_id);
    let cipher = XChaCha20Poly1305::new(kek.as_slice().into());
    let aad = build_wrap_aad(user_id, credential_id, &key_id);
    let ct = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: smk,
                aad: &aad,
            },
        )
        .map_err(|_| StoreError::Crypto("SMK key-wrap encryption failed".to_owned()))?;
    let mut wire = Vec::with_capacity(NONCE_LEN.saturating_add(ct.len()));
    wire.extend_from_slice(&nonce);
    wire.extend_from_slice(&ct);
    Ok(WrappedSmk {
        key_id,
        prf_salt_b64: encode_base64(prf_salt),
        wrapped_smk_b64: encode_base64(&wire),
        kdf_version: PRF_KDF_VERSION,
    })
}

/// Wraps a 32-byte SMK using the per-user deterministic PRF salt and an OS CSPRNG nonce.
///
/// # Errors
///
/// Returns [`StoreError::Crypto`] if CSPRNG, input validation, or encryption fails.
#[cfg(not(target_arch = "wasm32"))]
pub fn wrap_smk_with_prf(
    smk: &[u8; SMK_LEN],
    prf_secret: &[u8; PRF_SECRET_LEN],
    user_id: &str,
    credential_id: &str,
) -> Result<WrappedSmk, StoreError> {
    let salt = derive_prf_salt(user_id);
    wrap_smk_with_prf_salt(smk, prf_secret, &salt, user_id, credential_id)
}

/// Wraps a 32-byte SMK recording an explicit PRF salt and using an OS CSPRNG nonce.
///
/// # Errors
///
/// Returns [`StoreError::Crypto`] if CSPRNG, input validation, or encryption fails.
#[cfg(not(target_arch = "wasm32"))]
pub fn wrap_smk_with_prf_salt(
    smk: &[u8; SMK_LEN],
    prf_secret: &[u8; PRF_SECRET_LEN],
    prf_salt: &[u8; PRF_SALT_LEN],
    user_id: &str,
    credential_id: &str,
) -> Result<WrappedSmk, StoreError> {
    let mut nonce = [0_u8; NONCE_LEN];
    getrandom::fill(&mut nonce)
        .map_err(|err| StoreError::Crypto(format!("CSPRNG failed: {err}")))?;
    wrap_smk_with_prf_and_nonce(smk, prf_secret, prf_salt, user_id, credential_id, nonce)
}

/// Unwraps a Base64-encoded PRF key-wrap envelope and verifies `key_id(smk) == expected_key_id`.
///
/// # Errors
///
/// Returns [`StoreError::KeyMismatch`] when the decrypted SMK fingerprint differs from
/// `expected_key_id`, or [`StoreError::Crypto`] for invalid inputs or authentication failure.
pub fn unwrap_smk_with_prf(
    wrapped_smk_b64: &str,
    prf_secret: &[u8; PRF_SECRET_LEN],
    user_id: &str,
    credential_id: &str,
    expected_key_id: &str,
) -> Result<[u8; SMK_LEN], StoreError> {
    let expected_lower = expected_key_id.to_ascii_lowercase();
    if expected_lower.len() != super::KEY_ID_LEN * 2
        || !expected_lower.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(StoreError::Crypto("invalid expected_key_id".to_owned()));
    }
    if user_id.is_empty() || credential_id.is_empty() {
        return Err(StoreError::Crypto(
            "user_id and credential_id must be non-empty".to_owned(),
        ));
    }
    let raw = decode_base64(wrapped_smk_b64)?;
    if raw.len() != WRAPPED_SMK_LEN {
        return Err(StoreError::Crypto(
            "wrapped SMK envelope has invalid length".to_owned(),
        ));
    }
    let nonce_bytes = raw
        .get(..NONCE_LEN)
        .ok_or_else(|| StoreError::Crypto("missing key-wrap nonce".to_owned()))?;
    let ciphertext = raw
        .get(NONCE_LEN..)
        .ok_or_else(|| StoreError::Crypto("missing key-wrap ciphertext".to_owned()))?;
    let kek = derive_kek(prf_secret, user_id, credential_id);
    let cipher = XChaCha20Poly1305::new(kek.as_slice().into());
    let aad = build_wrap_aad(user_id, credential_id, &expected_lower);
    let plain = Zeroizing::new(
        cipher
            .decrypt(
                XNonce::from_slice(nonce_bytes),
                Payload {
                    msg: ciphertext,
                    aad: &aad,
                },
            )
            .map_err(|_| {
                StoreError::Crypto("SMK key-wrap authentication or decryption failed".to_owned())
            })?,
    );
    let smk: [u8; SMK_LEN] = plain
        .as_slice()
        .try_into()
        .map_err(|_| StoreError::Crypto("unwrapped SMK must be 32 bytes".to_owned()))?;
    let actual_id = E2eeKeyMaterial::from_smk(smk).key_id_hex();
    if actual_id != expected_lower {
        return Err(StoreError::KeyMismatch {
            expected_key_id: expected_lower,
            remote_key_id: actual_id,
        });
    }
    Ok(smk)
}
