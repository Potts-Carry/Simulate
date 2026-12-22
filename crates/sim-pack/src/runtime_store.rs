//! Process-global store for lazily fetched or loaded `.simpack` archives.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use crate::{ArchivePackageSource, LoadedSyspack, PackError, SimpackArchive};

static RUNTIME_PACKS: Mutex<BTreeMap<String, SimpackArchive>> = Mutex::new(BTreeMap::new());

/// Installs a verified `.simpack` archive under `pack_id` (e.g. `"c172p"`, `"p38g"`, `"x500"`).
pub fn install_runtime_pack(pack_id: &str, archive: SimpackArchive) {
    let mut guard = RUNTIME_PACKS.lock().unwrap_or_else(PoisonError::into_inner);
    guard.insert(pack_id.to_owned(), archive);
}

/// Returns whether `pack_id` is currently installed in the runtime store.
#[must_use]
pub fn is_runtime_pack_installed(pack_id: &str) -> bool {
    let guard = RUNTIME_PACKS.lock().unwrap_or_else(PoisonError::into_inner);
    guard.contains_key(pack_id)
}

/// Reads and verifies `entry_path` from the installed runtime pack `pack_id`.
pub fn runtime_pack_entry(pack_id: &str, entry_path: &str) -> Result<Vec<u8>, PackError> {
    let guard = RUNTIME_PACKS.lock().unwrap_or_else(PoisonError::into_inner);
    let archive = guard
        .get(pack_id)
        .ok_or_else(|| PackError::AssetNotLoaded {
            pack_id: pack_id.to_owned(),
        })?;
    archive.read_entry(entry_path)
}

/// Returns an [`ArchivePackageSource`] for an installed runtime pack.
pub fn runtime_package_source(pack_id: &str) -> Result<ArchivePackageSource, PackError> {
    let guard = RUNTIME_PACKS.lock().unwrap_or_else(PoisonError::into_inner);
    let archive = guard
        .get(pack_id)
        .ok_or_else(|| PackError::AssetNotLoaded {
            pack_id: pack_id.to_owned(),
        })?;
    Ok(archive.clone().into_package_source())
}

/// Loads and SHA-256-verifies a [`LoadedSyspack`] from an installed runtime pack.
pub fn runtime_loaded_package(pack_id: &str) -> Result<LoadedSyspack, PackError> {
    let source = runtime_package_source(pack_id)?;
    LoadedSyspack::load(&source)
}
