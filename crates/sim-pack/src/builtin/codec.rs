//! Zlib inflation helpers for compile-time-compressed built-in assets and `.simpack` archives.

use std::io::Read;
use std::sync::OnceLock;

use flate2::read::ZlibDecoder;

use crate::PackError;

/// Decompresses a zlib stream into an owned byte buffer.
pub fn inflate_zlib(compressed: &[u8]) -> Result<Vec<u8>, PackError> {
    let mut decoder = ZlibDecoder::new(compressed);
    let mut out = Vec::with_capacity(compressed.len().saturating_mul(3));
    decoder
        .read_to_end(&mut out)
        .map_err(|err| PackError::Compression {
            detail: err.to_string(),
        })?;
    Ok(out)
}

/// Decompresses `compressed` once on first access and caches it for the process lifetime.
pub(crate) fn inflate_cached(cell: &'static OnceLock<Vec<u8>>, compressed: &[u8]) -> &'static [u8] {
    cell.get_or_init(|| inflate_zlib(compressed).unwrap_or_default())
        .as_slice()
}

/// A built-in asset cell that inflates from compile-time zlib bytes on first access.
#[allow(dead_code)]
pub(crate) struct LazyZlibAsset {
    cell: OnceLock<Vec<u8>>,
    compressed: &'static [u8],
}

#[allow(dead_code)]
impl LazyZlibAsset {
    /// Creates a new lazily-inflated asset backed by `compressed` zlib bytes.
    pub const fn new(compressed: &'static [u8]) -> Self {
        Self {
            cell: OnceLock::new(),
            compressed,
        }
    }

    /// Returns the inflated bytes, decompressing on the first call.
    pub fn bytes(&self) -> Result<&[u8], PackError> {
        if let Some(cached) = self.cell.get() {
            return Ok(cached.as_slice());
        }
        let inflated = inflate_zlib(self.compressed)?;
        Ok(self.cell.get_or_init(|| inflated).as_slice())
    }
}
