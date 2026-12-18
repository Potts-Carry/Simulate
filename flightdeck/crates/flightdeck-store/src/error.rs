//! Error types returned by [`crate::CacheStore`] and [`crate::UserStore`].

use thiserror::Error;

/// Unified storage error for native `redb` and WASM snapshot backends.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum StoreError {
    /// Filesystem or I/O failure opening or creating a database file.
    #[error("store I/O error: {0}")]
    Io(String),
    /// Embedded storage engine transaction or read failure.
    #[error("store backend error: {0}")]
    Backend(String),
    /// Snapshot payload failed magic/version/bounds validation.
    #[error("corrupt snapshot payload: {0}")]
    CorruptSnapshot(String),
    /// Persisted user database schema version does not match the running binary.
    #[error("user store schema mismatch: found v{found}, expected v{expected}")]
    SchemaMismatch {
        /// Version found on disk.
        found: u32,
        /// Version expected by this build.
        expected: u32,
    },
    /// JSON or binary key/value serialization error.
    #[error("store encoding error: {0}")]
    Encode(String),
}
