//! Multi-operator / multi-faction wrapped group key envelopes for shared E2EE CRDT docs.
//!
//! Each authorized operator receives a [`GroupKeyWrap`] encrypting the shared 32-byte operation
//! group key (`group_key`) under a pairwise key derived from their personal SMK, bound via
//! `HKDF-SHA256` and length-prefixed AEAD AAD to `(domain, op_id, recipient_id, group_key_id)`.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::{E2eeKeyMaterial, NONCE_LEN, SMK_LEN, TAG_LEN, hmac_sha256, push_len_prefixed};
use crate::error::StoreError;
use crate::sync_wire::{decode_base64, encode_base64};

/// Current group-key wrap envelope version.
pub const GROUP_KEY_WRAP_VERSION: u32 = 1;
/// Decoded byte length of a wrapped 32-byte group key (`nonce` + 32B key + `tag`).
pub const WRAPPED_GROUP_KEY_LEN: usize = NONCE_LEN + SMK_LEN + TAG_LEN;

const GROUP_WRAP_HKDF_SALT: &[u8] = b"sokoly-group-key-wrap-v1";
const GROUP_WRAP_AAD_DOMAIN: &[u8] = b"sokoly-op-group-wrap-v1";

/// Encrypted share of an operation group key addressed to one operator identity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupKeyWrap {
    /// Recipient operator/faction identifier.
    pub recipient_id: String,
    /// Public 16-char lowercase hex fingerprint of the wrapped group key.
    pub group_key_id: String,
    /// Public 16-char lowercase hex fingerprint of the recipient's personal wrapping key.
    pub recipient_key_id: String,
    /// Standard Base64 encoding of `[nonce: 24B][ciphertext: 32B][tag: 16B]`.
    pub wrapped_key_b64: String,
    /// Wrap envelope format version (`GROUP_KEY_WRAP_VERSION`).
    pub kdf_version: u32,
}

/// Collection of per-recipient [`GroupKeyWrap`] entries enabling multi-operator / multi-faction
/// E2EE sharing of an `"op:<id>"` CRDT document across key-rotation epochs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationKeyEnvelope {
    /// Operation identifier (matches the suffix of `"op:<id>"`).
    pub op_id: String,
    /// Monotonic key-rotation epoch for forward secrecy on member removal.
    pub epoch: u64,
    /// Public 16-char lowercase hex fingerprint of the active group key.
    pub group_key_id: String,
    /// Individual wrapped copies for authorized operators/factions.
    pub wraps: Vec<GroupKeyWrap>,
}

impl OperationKeyEnvelope {
    /// Finds the wrap addressed to `recipient_id`, if present.
    #[must_use]
    pub fn wrap_for(&self, recipient_id: &str) -> Option<&GroupKeyWrap> {
        self.wraps.iter().find(|w| w.recipient_id == recipient_id)
    }

    /// Inserts or replaces the wrap for `wrap.recipient_id`.
    pub fn upsert_wrap(&mut self, wrap: GroupKeyWrap) {
        if let Some(existing) = self
            .wraps
            .iter_mut()
            .find(|w| w.recipient_id == wrap.recipient_id)
        {
            *existing = wrap;
        } else {
            self.wraps.push(wrap);
        }
    }
}

impl E2eeKeyMaterial {
    /// Wraps `group_key` for `recipient_id` on operation `op_id` using `self` as the
    /// recipient's wrapping key material and an explicit 24-byte `nonce`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::Crypto`] when identifiers are empty or AEAD encryption fails.
    pub fn wrap_group_key_for(
        &self,
        group_key: &Self,
        op_id: &str,
        recipient_id: &str,
        nonce: [u8; NONCE_LEN],
    ) -> Result<GroupKeyWrap, StoreError> {
        if op_id.is_empty() || recipient_id.is_empty() {
            return Err(StoreError::Crypto(
                "op_id and recipient_id must be non-empty".to_owned(),
            ));
        }
        let group_key_id = group_key.key_id_hex();
        let recipient_key_id = self.key_id_hex();
        let kek = self.derive_group_wrap_key(op_id, recipient_id);
        let cipher = XChaCha20Poly1305::new(kek.as_slice().into());
        let aad = build_group_wrap_aad(op_id, recipient_id, &group_key_id, &recipient_key_id);
        let ct = group_key
            .with_smk_bytes(|raw| {
                cipher.encrypt(
                    XNonce::from_slice(&nonce),
                    Payload {
                        msg: raw.as_slice(),
                        aad: &aad,
                    },
                )
            })
            .map_err(|_| StoreError::Crypto("group key wrap encryption failed".to_owned()))?;
        let mut wire = Vec::with_capacity(NONCE_LEN.saturating_add(ct.len()));
        wire.extend_from_slice(&nonce);
        wire.extend_from_slice(&ct);
        Ok(GroupKeyWrap {
            recipient_id: recipient_id.to_owned(),
            group_key_id,
            recipient_key_id,
            wrapped_key_b64: encode_base64(&wire),
            kdf_version: GROUP_KEY_WRAP_VERSION,
        })
    }

    /// Unwraps a [`GroupKeyWrap`] addressed to `wrap.recipient_id` for operation `op_id`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::KeyMismatch`] if `self` does not match `wrap.recipient_key_id` or the
    /// unwrapped group key fingerprint differs from `wrap.group_key_id`; returns
    /// [`StoreError::Crypto`] for malformed envelopes or authentication failures.
    pub fn unwrap_group_key(&self, wrap: &GroupKeyWrap, op_id: &str) -> Result<Self, StoreError> {
        let actual_recipient_id = self.key_id_hex();
        if wrap.recipient_key_id != actual_recipient_id {
            return Err(StoreError::KeyMismatch {
                expected_key_id: wrap.recipient_key_id.clone(),
                remote_key_id: actual_recipient_id,
            });
        }
        if wrap.kdf_version != GROUP_KEY_WRAP_VERSION {
            return Err(StoreError::Crypto(format!(
                "unsupported group key wrap version {}",
                wrap.kdf_version
            )));
        }
        let raw = decode_base64(&wrap.wrapped_key_b64)?;
        if raw.len() != WRAPPED_GROUP_KEY_LEN {
            return Err(StoreError::Crypto(
                "wrapped group key envelope has invalid length".to_owned(),
            ));
        }
        let nonce_bytes = raw
            .get(..NONCE_LEN)
            .ok_or_else(|| StoreError::Crypto("missing group wrap nonce".to_owned()))?;
        let ciphertext = raw
            .get(NONCE_LEN..)
            .ok_or_else(|| StoreError::Crypto("missing group wrap ciphertext".to_owned()))?;
        let kek = self.derive_group_wrap_key(op_id, &wrap.recipient_id);
        let cipher = XChaCha20Poly1305::new(kek.as_slice().into());
        let aad = build_group_wrap_aad(
            op_id,
            &wrap.recipient_id,
            &wrap.group_key_id,
            &actual_recipient_id,
        );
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
                    StoreError::Crypto("group key unwrap authentication failed".to_owned())
                })?,
        );
        let unwrapped = Self::from_slice(plain.as_slice())?;
        let actual_group_id = unwrapped.key_id_hex();
        if actual_group_id != wrap.group_key_id {
            return Err(StoreError::KeyMismatch {
                expected_key_id: wrap.group_key_id.clone(),
                remote_key_id: actual_group_id,
            });
        }
        Ok(unwrapped)
    }

    fn derive_group_wrap_key(&self, op_id: &str, recipient_id: &str) -> Zeroizing<[u8; SMK_LEN]> {
        let prk = self.with_smk_bytes(|smk| hmac_sha256(GROUP_WRAP_HKDF_SALT, smk.as_slice()));
        let mut info = Zeroizing::new(Vec::with_capacity(
            op_id
                .len()
                .saturating_add(recipient_id.len())
                .saturating_add(2),
        ));
        info.extend_from_slice(op_id.as_bytes());
        info.push(0_u8);
        info.extend_from_slice(recipient_id.as_bytes());
        info.push(1_u8);
        Zeroizing::new(hmac_sha256(&prk, info.as_slice()))
    }
}

fn build_group_wrap_aad(
    op_id: &str,
    recipient_id: &str,
    group_key_id: &str,
    recipient_key_id: &str,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(
        GROUP_WRAP_AAD_DOMAIN
            .len()
            .saturating_add(op_id.len())
            .saturating_add(recipient_id.len())
            .saturating_add(group_key_id.len())
            .saturating_add(recipient_key_id.len())
            .saturating_add(20),
    );
    push_len_prefixed(&mut out, GROUP_WRAP_AAD_DOMAIN);
    push_len_prefixed(&mut out, op_id.as_bytes());
    push_len_prefixed(&mut out, recipient_id.as_bytes());
    push_len_prefixed(&mut out, group_key_id.as_bytes());
    push_len_prefixed(&mut out, recipient_key_id.as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::OperationKeyEnvelope;
    use crate::E2eeKeyMaterial;

    #[test]
    fn multi_operator_group_key_envelope_roundtrips_and_binds_op_and_recipient() {
        let group = E2eeKeyMaterial::from_smk([0xAA; 32]);
        let op_alpha = E2eeKeyMaterial::from_smk([0x11; 32]);
        let op_bravo = E2eeKeyMaterial::from_smk([0x22; 32]);

        let wrap_a = op_alpha
            .wrap_group_key_for(&group, "op-north", "operator-alpha", [1; 24])
            .expect("wrap alpha");
        let wrap_b = op_bravo
            .wrap_group_key_for(&group, "op-north", "operator-bravo", [2; 24])
            .expect("wrap bravo");
        let mut envelope = OperationKeyEnvelope {
            op_id: "op-north".to_owned(),
            epoch: 3,
            group_key_id: group.key_id_hex(),
            wraps: vec![wrap_a],
        };
        envelope.upsert_wrap(wrap_b);

        let a_key = op_alpha
            .unwrap_group_key(envelope.wrap_for("operator-alpha").expect("a"), "op-north")
            .expect("unwrap alpha");
        let b_key = op_bravo
            .unwrap_group_key(envelope.wrap_for("operator-bravo").expect("b"), "op-north")
            .expect("unwrap bravo");
        assert_eq!(a_key.key_id(), group.key_id());
        assert_eq!(b_key.key_id(), group.key_id());

        // Cross-operator and cross-operation replay must fail.
        assert!(
            op_bravo
                .unwrap_group_key(envelope.wrap_for("operator-alpha").expect("a"), "op-north")
                .is_err()
        );
        assert!(
            op_alpha
                .unwrap_group_key(envelope.wrap_for("operator-alpha").expect("a"), "op-south")
                .is_err()
        );
    }
}
