//! Desktop `$HOME/hangar` (`%USERPROFILE%\hangar` on Windows) and `SIMULATE_HANGAR_DIR`
//! external aircraft package discovery.
//!
//! Supports both unpacked `<dir>/syspack.json` directories and compact `SMPK1` `*.simpack`
//! archives. Startup scanning reads only lightweight manifest metadata and defers full
//! USD/FDM/AO loading until the vehicle is previewed or selected.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use sim_pack::{SimpackArchive, SyspackManifest};
use tracing::{info, warn};

use super::{
    ENV_HANGAR_DIR, ENV_IMPORT_LIVERY, ENV_IMPORT_VARIANT, ExternalVehicleMeta, LiverySession,
};
use crate::error::AppSimError;

const BUILTIN_IDS: [&str; 6] = ["c172s", "c172p", "p38g", "x500", "wp3d", "longitude"];

/// Deferred source awaiting on-demand loading in [`LiverySession::ensure_external_loaded`].
#[derive(Debug, Clone)]
pub(super) enum PendingExternalSource {
    /// Unpacked directory containing `syspack.json`.
    Directory(PathBuf),
    /// Compact `SMPK1` `.simpack` archive file.
    Archive(PathBuf),
}

/// `hangar` in the user's home folder: the one `HOME` names, or else the one the system knows,
/// as Windows does not set `HOME`.
fn default_hangar(home: Option<OsString>) -> Option<PathBuf> {
    home.filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .or_else(std::env::home_dir)
        .map(|home| home.join("hangar"))
}

impl LiverySession {
    /// Imports the aircraft packages a program brings in `dir`, each at once and in full, as
    /// the folders named in `SIMULATE_IMPORT_VARIANT` are: `dir` itself when it is one
    /// package (a folder with `syspack.json`, or a `*.simpack` archive), else every package
    /// directly in it. Returns the ids imported; what cannot be read is passed over with a
    /// warning.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn import_package_dir(&mut self, dir: &Path) -> Vec<String> {
        let single = if dir.join("syspack.json").is_file() {
            self.import_variant_dir(dir)
        } else if dir.is_file() && dir.extension().is_some_and(|ext| ext == "simpack") {
            self.import_simpack_file(dir)
        } else {
            return self.import_hangar_dir(dir);
        };
        match single {
            Ok(id) => {
                info!(aircraft_id = %id, path = %dir.display(), "imported a package the program brings");
                vec![id]
            }
            Err(err) => {
                warn!(error = %err, path = %dir.display(), "a package the program brings could not be imported");
                Vec::new()
            }
        }
    }

    /// Scans `dir` for immediate child directories containing `syspack.json` and `*.simpack`
    /// archives, importing each non-colliding valid aircraft package eagerly in lexical order.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn import_hangar_dir(&mut self, dir: &Path) -> Vec<String> {
        let mut imported = Vec::new();
        for source in discover_hangar_sources(dir) {
            let res = match &source {
                PendingExternalSource::Directory(path) => self.import_variant_dir(path),
                PendingExternalSource::Archive(path) => self.import_simpack_file(path),
            };
            let path_text = source_path(&source).display().to_string();
            match res {
                Ok(id) => {
                    info!(aircraft_id = %id, path = %path_text, "loaded external hangar plugin");
                    imported.push(id);
                }
                Err(err) => {
                    warn!(error = %err, path = %path_text, "failed loading hangar plugin");
                }
            }
        }
        imported
    }

    /// Scans `dir` reading only manifest metadata and registering unloaded stubs so startup
    /// avoids loading multi-megabyte USD/FDM/AO assets until preview or launch.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn scan_hangar_dir_lazy(&mut self, dir: &Path) -> Vec<String> {
        let mut discovered = Vec::new();
        for source in discover_hangar_sources(dir) {
            let path_text = source_path(&source).display().to_string();
            let Some((id, name, family_title)) = read_stub_manifest(&source) else {
                warn!(path = %path_text, "skipping unreadable hangar manifest");
                continue;
            };
            if BUILTIN_IDS.contains(&id.as_str()) {
                warn!(path = %path_text, id = %id, "skipping external package colliding with built-in id");
                continue;
            }
            if self.external_slot_by_id(&id).is_some() {
                continue;
            }
            let slot = self.externals.len() as u16;
            self.externals
                .push(ExternalVehicleMeta::stub(slot, &id, &name, family_title));
            self.pending_externals.insert(id.clone(), source);
            info!(aircraft_id = %id, path = %path_text, "indexed hangar plugin (lazy)");
            discovered.push(id);
        }
        discovered
    }

    /// Imports an external SHA-256-verified `SMPK1` `.simpack` archive file.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn import_simpack_file(&mut self, path: &Path) -> Result<String, AppSimError> {
        let bytes = std::fs::read(path).map_err(|err| sim_pack::PackError::Archive {
            detail: format!("failed reading {}: {err}", path.display()),
        })?;
        let archive = SimpackArchive::from_bytes(bytes)?;
        let pack_id = archive.header().id.clone();
        sim_pack::install_runtime_pack(&pack_id, archive);
        let aircraft_id = self.hydrate_runtime_pack(&pack_id)?;
        self.pending_externals.remove(&aircraft_id);
        Ok(aircraft_id)
    }

    /// Hydrates a lazily-indexed external vehicle on first preview, livery lookup, or launch.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn ensure_external_loaded(&mut self, aircraft_id: &str) -> Result<bool, AppSimError> {
        let Some(source) = self.pending_externals.remove(aircraft_id) else {
            return Ok(false);
        };
        let res = match source {
            PendingExternalSource::Directory(ref path) => self.import_variant_dir(path),
            PendingExternalSource::Archive(ref path) => self.import_simpack_file(path),
        };
        if res.is_err() {
            self.pending_externals
                .insert(aircraft_id.to_owned(), source);
        }
        res.map(|_| true)
    }

    pub(super) fn import_environment_paths(&mut self) {
        if let Some(raw) = std::env::var_os(ENV_HANGAR_DIR) {
            for dir in std::env::split_paths(&raw) {
                let _ = self.scan_hangar_dir_lazy(&dir);
            }
        } else {
            #[cfg(not(test))]
            if let Some(hangar) =
                default_hangar(std::env::var_os("HOME")).filter(|dir| dir.is_dir())
            {
                let _ = self.scan_hangar_dir_lazy(&hangar);
            }
        }
        if let Some(var_dirs) = std::env::var_os(ENV_IMPORT_VARIANT) {
            for path in std::env::split_paths(&var_dirs) {
                let res = if path.extension().is_some_and(|e| e == "simpack") {
                    self.import_simpack_file(&path)
                } else {
                    self.import_variant_dir(&path)
                };
                match res {
                    Ok(id) => {
                        info!(aircraft_id = %id, path = %path.display(), "imported external variant pack");
                    }
                    Err(err) => {
                        warn!(error = %err, path = %path.display(), "external variant import failed");
                    }
                }
            }
        }
        if let Some(liv_paths) = std::env::var_os(ENV_IMPORT_LIVERY) {
            for path in std::env::split_paths(&liv_paths) {
                match self.import_livery_path(&path, None) {
                    Ok((id, liv)) => info!(
                        aircraft_id = %id,
                        tail = %liv.tail_code,
                        path = %path.display(),
                        "imported external aircraft livery"
                    ),
                    Err(err) => {
                        warn!(error = %err, path = %path.display(), "external livery import failed");
                    }
                }
            }
        }
    }
}

fn source_path(source: &PendingExternalSource) -> &Path {
    match source {
        PendingExternalSource::Directory(path) | PendingExternalSource::Archive(path) => path,
    }
}

fn discover_hangar_sources(dir: &Path) -> Vec<PendingExternalSource> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    paths.sort();
    let mut out = Vec::new();
    for path in paths {
        let stem_or_name = path
            .file_stem()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if BUILTIN_IDS.contains(&stem_or_name) {
            warn!(path = %path.display(), "skipping external package colliding with built-in id");
            continue;
        }
        if path.is_dir() && path.join("syspack.json").is_file() {
            out.push(PendingExternalSource::Directory(path));
        } else if path.is_file() && path.extension().is_some_and(|ext| ext == "simpack") {
            out.push(PendingExternalSource::Archive(path));
        }
    }
    out
}

fn read_stub_manifest(source: &PendingExternalSource) -> Option<(String, String, Option<String>)> {
    match source {
        PendingExternalSource::Directory(dir) => {
            let raw = std::fs::read(dir.join("syspack.json")).ok()?;
            let manifest: SyspackManifest = serde_json::from_slice(&raw).ok()?;
            Some((manifest.id, manifest.name, None))
        }
        PendingExternalSource::Archive(file) => {
            let header = SimpackArchive::read_header_from_file(file).ok()?;
            let family_title = (!header.family_name.is_empty()
                && header.family_name != header.name)
                .then_some(header.family_name);
            Some((header.id, header.name, family_title))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PathBuf, default_hangar};

    #[test]
    fn the_hangar_is_found_without_the_home_variable() {
        let named = default_hangar(Some("pilot".into()));
        assert_eq!(named, Some(PathBuf::from("pilot").join("hangar")));
        let system = std::env::home_dir().map(|home| home.join("hangar"));
        assert!(system.is_some());
        assert_eq!(default_hangar(None), system);
        assert_eq!(default_hangar(Some("".into())), system);
    }
}
