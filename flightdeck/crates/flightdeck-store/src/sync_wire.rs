//! Wire DTOs and zero-dependency RFC 4648 Base64 codec matching `sokoly-cloud/crates/doc-sync`.

use serde::{Deserialize, Serialize};

use crate::e2ee::{encode_hex, inspect_envelope_key_id};
use crate::error::StoreError;

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// One encrypted client operation sent in `POST /v1/sync/docs/{doc_id}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocSyncWireOp {
    /// Random UUID v4 operation identifier (never contains user metadata).
    pub op_id: String,
    /// Standard Base64 encoding of the E2EE envelope (`[ver][key_id][nonce][ct+tag]`).
    pub payload_b64: String,
}

/// Request JSON body sent to `POST /v1/sync/docs/{doc_id}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocSyncWirePush {
    /// Target document ID (`"profile"`, `"fleet"`, `"plans"`, `"logbook:YYYY"`).
    pub doc_id: String,
    /// Last confirmed server sequence number.
    pub since_seq: u64,
    /// Pending encrypted client operations.
    pub ops: Vec<DocSyncWireOp>,
    /// Optional Base64-encoded E2EE envelope of the compacted Loro snapshot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compact_snapshot_b64: Option<String>,
}

/// One sequenced encrypted operation returned by `POST /v1/sync/docs/{doc_id}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocSyncWireServerOp {
    /// Server-assigned monotonic sequence number.
    pub server_seq: u64,
    /// Original client op ID.
    pub op_id: String,
    /// Standard Base64 encoding of the E2EE envelope.
    pub payload_b64: String,
}

/// Response JSON body returned by `POST /v1/sync/docs/{doc_id}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocSyncWirePull {
    /// Target document ID.
    pub doc_id: String,
    /// Highest server sequence committed for `(user_id, doc_id)`.
    pub server_seq: u64,
    /// Optional Base64-encoded E2EE compacted snapshot envelope (present when `since_seq == 0`).
    #[serde(default)]
    pub snapshot_b64: Option<String>,
    /// New remote encrypted operations ordered by ascending `server_seq`.
    #[serde(default)]
    pub ops: Vec<DocSyncWireServerOp>,
    /// Weak `ETag` echoed in the JSON body alongside the `ETag` response header.
    #[serde(default)]
    pub etag: Option<String>,
}

impl DocSyncWirePull {
    /// Inspects the remote snapshot or first op envelope header and returns its 8-byte hex `key_id`.
    ///
    /// Used during anti-split-brain bootstrap probing before a device has loaded an SMK.
    #[must_use]
    pub fn probe_remote_key_id_hex(&self) -> Option<String> {
        let candidate_b64 = self
            .snapshot_b64
            .as_deref()
            .filter(|s| !s.is_empty())
            .or_else(|| self.ops.first().map(|op| op.payload_b64.as_str()))?;
        let raw = decode_base64(candidate_b64).ok()?;
        let id = inspect_envelope_key_id(&raw).ok()?;
        Some(encode_hex(&id))
    }
}

/// Encodes `input` using RFC 4648 standard Base64 with `=` padding (panic-free, zero indexing).
#[must_use]
pub fn encode_base64(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3).saturating_mul(4));
    let (chunks, rem) = input.as_chunks::<3>();
    for &[b0, b1, b2] in chunks {
        let n = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        push_b64_char(&mut out, (n >> 18) & 0x3f);
        push_b64_char(&mut out, (n >> 12) & 0x3f);
        push_b64_char(&mut out, (n >> 6) & 0x3f);
        push_b64_char(&mut out, n & 0x3f);
    }
    match (rem.first().copied(), rem.get(1).copied()) {
        (Some(b0), None) => {
            let n = u32::from(b0) << 16;
            push_b64_char(&mut out, (n >> 18) & 0x3f);
            push_b64_char(&mut out, (n >> 12) & 0x3f);
            out.push_str("==");
        }
        (Some(b0), Some(b1)) => {
            let n = (u32::from(b0) << 16) | (u32::from(b1) << 8);
            push_b64_char(&mut out, (n >> 18) & 0x3f);
            push_b64_char(&mut out, (n >> 12) & 0x3f);
            push_b64_char(&mut out, (n >> 6) & 0x3f);
            out.push('=');
        }
        _ => {}
    }
    out
}

/// Decodes RFC 4648 standard Base64 with `=` padding (ignoring ASCII whitespace).
///
/// # Errors
///
/// Returns [`StoreError::Encode`] on invalid characters or malformed padding length.
pub fn decode_base64(input: &str) -> Result<Vec<u8>, StoreError> {
    let filtered: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if filtered.is_empty() {
        return Ok(Vec::new());
    }
    if !filtered.len().is_multiple_of(4) {
        return Err(StoreError::Encode("invalid base64 length".to_owned()));
    }
    let mut out = Vec::with_capacity((filtered.len() / 4).saturating_mul(3));
    let (chunks, _) = filtered.as_chunks::<4>();
    let num_chunks = chunks.len();
    for (idx, &[c0, c1, c2, c3]) in chunks.iter().enumerate() {
        let is_last = idx.saturating_add(1) == num_chunks;
        let v0 = b64_val(c0)?;
        let v1 = b64_val(c1)?;
        let pad2 = c2 == b'=';
        let pad3 = c3 == b'=';
        if (pad2 || pad3) && !is_last {
            return Err(StoreError::Encode("misplaced base64 padding".to_owned()));
        }
        if pad2 && !pad3 {
            return Err(StoreError::Encode("malformed base64 padding".to_owned()));
        }
        out.push((v0 << 2) | (v1 >> 4));
        if !pad2 {
            let v2 = b64_val(c2)?;
            out.push(((v1 & 0x0f) << 4) | (v2 >> 2));
            if !pad3 {
                let v3 = b64_val(c3)?;
                out.push(((v2 & 0x03) << 6) | v3);
            }
        }
    }
    Ok(out)
}

fn push_b64_char(out: &mut String, idx: u32) {
    if let Ok(i) = usize::try_from(idx)
        && let Some(&ch) = B64_TABLE.get(i)
    {
        out.push(char::from(ch));
    }
}

fn b64_val(b: u8) -> Result<u8, StoreError> {
    match b {
        b'A'..=b'Z' => Ok(b - b'A'),
        b'a'..=b'z' => Ok(b - b'a' + 26),
        b'0'..=b'9' => Ok(b - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(StoreError::Encode("invalid base64 character".to_owned())),
    }
}
