//! Compact `SMPK1` vehicle archive format for lazy desktop `~/hangar` loading and
//! on-demand Web `dist/hangar/` streaming.
//!
//! Layout:
//! - Bytes `0..8`: ASCII magic `b"SMPK1\0\0\0"`
//! - Bytes `8..12`: `u32` little-endian header JSON length
//! - Header JSON: [`SimpackHeader`] with entry paths, byte offsets, raw/compressed lengths,
//!   compression flag (`zlib`), and expected SHA-256 hex digest per entry
//! - Payload bytes: concatenated entry payloads (each either raw or zlib-compressed)

use std::io::Write;
use std::sync::Arc;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use syspack::{MANIFEST_FILE, PackageSource, SyspackError};

use crate::PackError;
use crate::builtin::codec::inflate_zlib;

const MAGIC: &[u8; 8] = b"SMPK1\0\0\0";
const HEADER_PREFIX_LEN: usize = 12;

/// Metadata for a single file stored inside an `SMPK1` `.simpack` archive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimpackEntry {
    /// Relative POSIX path inside the package (e.g. `"syspack.json"`, `"assets/x500.usda"`).
    pub path: String,
    /// Byte offset from the start of the payload section.
    pub offset: u64,
    /// Stored byte length in the payload section.
    pub stored_len: u64,
    /// Uncompressed byte length after inflation.
    pub raw_len: u64,
    /// Whether the stored bytes are zlib-compressed (`false` for pre-compressed `AOZ2` files).
    pub compressed: bool,
    /// Lowercase hex SHA-256 digest of the uncompressed bytes.
    pub sha256: String,
}

/// JSON index stored at the start of an `SMPK1` `.simpack` archive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimpackHeader {
    /// Archive format version (`1`).
    pub version: u32,
    /// Stable vehicle package identifier (e.g. `"c172p"`, `"p38g"`, `"x500"`).
    pub id: String,
    /// Human-readable display title.
    pub name: String,
    /// Aircraft family grouping identifier.
    pub family: String,
    /// Human-readable family title.
    pub family_name: String,
    /// Ordered list of stored entries.
    pub entries: Vec<SimpackEntry>,
}

/// Verified in-memory `SMPK1` vehicle archive.
#[derive(Debug, Clone)]
pub struct SimpackArchive {
    header: SimpackHeader,
    payload: Arc<[u8]>,
}

impl SimpackArchive {
    /// Parses an `SMPK1` archive from raw bytes, validating magic, header JSON, and entry bounds.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, PackError> {
        let (header, payload_offset) = parse_prefix(&bytes)?;
        let payload_len = bytes.len().saturating_sub(payload_offset) as u64;
        for entry in &header.entries {
            let end = entry
                .offset
                .checked_add(entry.stored_len)
                .ok_or_else(|| archive_err("entry offset overflow"))?;
            if end > payload_len {
                return Err(archive_err(format!(
                    "entry {:?} exceeds payload length ({end} > {payload_len})",
                    entry.path
                )));
            }
        }
        let payload_slice = bytes
            .get(payload_offset..)
            .ok_or_else(|| archive_err("truncated payload"))?;
        Ok(Self {
            header,
            payload: Arc::from(payload_slice),
        })
    }

    /// Reads the JSON header from an archive file without loading the full payload into memory.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_header_from_file(path: &std::path::Path) -> Result<SimpackHeader, PackError> {
        use std::io::Read;
        let mut file = std::fs::File::open(path).map_err(|err| archive_err(err.to_string()))?;
        let mut prefix = [0_u8; HEADER_PREFIX_LEN];
        file.read_exact(&mut prefix)
            .map_err(|err| archive_err(err.to_string()))?;
        let header_len = validate_prefix_bytes(&prefix)?;
        let mut json = vec![0_u8; header_len];
        file.read_exact(&mut json)
            .map_err(|err| archive_err(err.to_string()))?;
        parse_header_json(&json)
    }

    /// Reads and verifies a single entry from an archive file on disk without loading other entries.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_entry_from_file(
        path: &std::path::Path,
        entry_path: &str,
    ) -> Result<Vec<u8>, PackError> {
        use std::io::{Read, Seek, SeekFrom};
        let mut file = std::fs::File::open(path).map_err(|err| archive_err(err.to_string()))?;
        let mut prefix = [0_u8; HEADER_PREFIX_LEN];
        file.read_exact(&mut prefix)
            .map_err(|err| archive_err(err.to_string()))?;
        let header_len = validate_prefix_bytes(&prefix)?;
        let mut json = vec![0_u8; header_len];
        file.read_exact(&mut json)
            .map_err(|err| archive_err(err.to_string()))?;
        let header = parse_header_json(&json)?;
        let entry = header
            .entries
            .iter()
            .find(|e| e.path == entry_path)
            .ok_or_else(|| archive_err(format!("missing entry {entry_path:?}")))?;
        let payload_start = HEADER_PREFIX_LEN
            .checked_add(header_len)
            .ok_or_else(|| archive_err("header offset overflow"))?
            as u64;
        let seek_pos = payload_start
            .checked_add(entry.offset)
            .ok_or_else(|| archive_err("entry seek overflow"))?;
        file.seek(SeekFrom::Start(seek_pos))
            .map_err(|err| archive_err(err.to_string()))?;
        let mut stored = vec![0_u8; entry.stored_len as usize];
        file.read_exact(&mut stored)
            .map_err(|err| archive_err(err.to_string()))?;
        decode_and_verify_entry(entry, &stored)
    }

    /// Builds an `SMPK1` archive from raw `(path, bytes)` slices.
    pub fn build(
        id: &str,
        name: &str,
        family: &str,
        family_name: &str,
        files: &[(&str, &[u8])],
    ) -> Result<Vec<u8>, PackError> {
        let mut entries = Vec::with_capacity(files.len());
        let mut payload = Vec::new();
        for &(rel_path, raw) in files {
            let skip_compress = rel_path.ends_with(".ao") || raw.starts_with(b"AOZ2");
            let (stored, compressed) = if skip_compress {
                (raw.to_vec(), false)
            } else {
                let mut enc = ZlibEncoder::new(Vec::new(), Compression::best());
                enc.write_all(raw).map_err(|err| PackError::Compression {
                    detail: err.to_string(),
                })?;
                let z = enc.finish().map_err(|err| PackError::Compression {
                    detail: err.to_string(),
                })?;
                if z.len() < raw.len() {
                    (z, true)
                } else {
                    (raw.to_vec(), false)
                }
            };
            entries.push(SimpackEntry {
                path: rel_path.to_owned(),
                offset: payload.len() as u64,
                stored_len: stored.len() as u64,
                raw_len: raw.len() as u64,
                compressed,
                sha256: sha256_hex(raw),
            });
            payload.extend_from_slice(&stored);
        }
        let header = SimpackHeader {
            version: 1,
            id: id.to_owned(),
            name: name.to_owned(),
            family: family.to_owned(),
            family_name: family_name.to_owned(),
            entries,
        };
        let header_json =
            serde_json::to_vec(&header).map_err(|err| archive_err(err.to_string()))?;
        let header_len = u32::try_from(header_json.len())
            .map_err(|_| archive_err("header exceeds u32 length"))?;
        let mut out = Vec::with_capacity(
            HEADER_PREFIX_LEN
                .saturating_add(header_json.len())
                .saturating_add(payload.len()),
        );
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&header_len.to_le_bytes());
        out.extend_from_slice(&header_json);
        out.extend_from_slice(&payload);
        Ok(out)
    }

    /// Returns the parsed archive header.
    #[must_use]
    pub const fn header(&self) -> &SimpackHeader {
        &self.header
    }

    /// Returns whether the archive contains an entry at `entry_path`.
    #[must_use]
    pub fn contains(&self, entry_path: &str) -> bool {
        self.header.entries.iter().any(|e| e.path == entry_path)
    }

    /// Reads, inflates (if compressed), and SHA-256-verifies `entry_path`.
    pub fn read_entry(&self, entry_path: &str) -> Result<Vec<u8>, PackError> {
        let entry = self
            .header
            .entries
            .iter()
            .find(|e| e.path == entry_path)
            .ok_or_else(|| archive_err(format!("missing entry {entry_path:?}")))?;
        let start = entry.offset as usize;
        let end = start
            .checked_add(entry.stored_len as usize)
            .ok_or_else(|| archive_err("entry range overflow"))?;
        let stored = self
            .payload
            .get(start..end)
            .ok_or_else(|| archive_err("entry range out of bounds"))?;
        decode_and_verify_entry(entry, stored)
    }

    /// Wraps this archive as a [`syspack::PackageSource`].
    #[must_use]
    pub fn into_package_source(self) -> ArchivePackageSource {
        ArchivePackageSource { archive: self }
    }
}

/// Adapts a [`SimpackArchive`] to [`syspack::PackageSource`].
#[derive(Debug, Clone)]
pub struct ArchivePackageSource {
    archive: SimpackArchive,
}

impl PackageSource for ArchivePackageSource {
    fn read_manifest_bytes(&self) -> Result<Vec<u8>, SyspackError> {
        self.archive
            .read_entry(MANIFEST_FILE)
            .map_err(|err| SyspackError::AssetMissing {
                path: format!("{MANIFEST_FILE} ({err})"),
            })
    }

    fn read_asset_bytes(&self, rel_path: &str) -> Result<Vec<u8>, SyspackError> {
        self.archive
            .read_entry(rel_path)
            .map_err(|err| SyspackError::AssetMissing {
                path: format!("{rel_path} ({err})"),
            })
    }
}

fn validate_prefix_bytes(prefix: &[u8]) -> Result<usize, PackError> {
    if prefix.get(..8) != Some(MAGIC.as_slice()) {
        return Err(archive_err("invalid SMPK1 magic"));
    }
    let len_bytes: [u8; 4] = prefix
        .get(8..12)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| archive_err("missing header length"))?;
    let header_len = u32::from_le_bytes(len_bytes) as usize;
    if header_len == 0 || header_len > 16 * 1024 * 1024 {
        return Err(archive_err("header length out of range"));
    }
    Ok(header_len)
}

fn parse_header_json(json: &[u8]) -> Result<SimpackHeader, PackError> {
    let header: SimpackHeader =
        serde_json::from_slice(json).map_err(|err| archive_err(err.to_string()))?;
    if header.version != 1 {
        return Err(archive_err(format!(
            "unsupported SMPK1 version {}",
            header.version
        )));
    }
    Ok(header)
}

fn parse_prefix(bytes: &[u8]) -> Result<(SimpackHeader, usize), PackError> {
    let prefix = bytes
        .get(..HEADER_PREFIX_LEN)
        .ok_or_else(|| archive_err("archive shorter than 12-byte header"))?;
    let header_len = validate_prefix_bytes(prefix)?;
    let header_end = HEADER_PREFIX_LEN
        .checked_add(header_len)
        .ok_or_else(|| archive_err("header length overflow"))?;
    let header_bytes = bytes
        .get(HEADER_PREFIX_LEN..header_end)
        .ok_or_else(|| archive_err("truncated header JSON"))?;
    Ok((parse_header_json(header_bytes)?, header_end))
}

fn decode_and_verify_entry(entry: &SimpackEntry, stored: &[u8]) -> Result<Vec<u8>, PackError> {
    let raw = if entry.compressed {
        inflate_zlib(stored)?
    } else {
        stored.to_vec()
    };
    if raw.len() as u64 != entry.raw_len {
        return Err(archive_err(format!(
            "entry {:?} size mismatch: expected {}, got {}",
            entry.path,
            entry.raw_len,
            raw.len()
        )));
    }
    let digest = sha256_hex(&raw);
    if digest != entry.sha256 {
        return Err(archive_err(format!(
            "entry {:?} SHA-256 mismatch: expected {}, got {digest}",
            entry.path, entry.sha256
        )));
    }
    Ok(raw)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        if write!(&mut out, "{b:02x}").is_err() {
            return String::new();
        }
    }
    out
}

fn archive_err(detail: impl Into<String>) -> PackError {
    PackError::Archive {
        detail: detail.into(),
    }
}
