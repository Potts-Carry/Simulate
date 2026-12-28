//! Which parts of an airframe a list of prim paths names.

use std::collections::HashMap;

use super::AssetKey;
use crate::UsdAircraftAsset;

/// A list of prim paths and, for each part of the airframe it was last looked up in, the
/// place in the list of the prim that the part is or lies below. The lookup is done once for
/// each list and airframe.
#[derive(Default)]
pub(super) struct PrimBinding {
    prim_paths: Vec<String>,
    bound_asset: Option<AssetKey>,
    part_to_entry: Vec<Option<usize>>,
}

impl PrimBinding {
    /// Forgets the list.
    pub(super) fn clear(&mut self) {
        self.prim_paths.clear();
        self.unbind();
    }

    fn unbind(&mut self) {
        self.bound_asset = None;
        self.part_to_entry.clear();
    }

    /// Whether the list is `prim_paths`.
    pub(super) fn lists(&self, prim_paths: &[String]) -> bool {
        self.prim_paths.as_slice() == prim_paths
    }

    /// Takes the list `prim_paths`, and looks it up in `asset` if either is new.
    pub(super) fn bind(
        &mut self,
        asset: Option<(AssetKey, &UsdAircraftAsset)>,
        prim_paths: &[String],
    ) {
        if !self.lists(prim_paths) {
            self.prim_paths.clear();
            self.prim_paths.extend_from_slice(prim_paths);
            self.bound_asset = None;
        }
        self.rebind(asset);
    }

    /// Looks the list up in `asset`, doing nothing when it already is.
    pub(super) fn rebind(&mut self, asset: Option<(AssetKey, &UsdAircraftAsset)>) {
        let Some((key, asset)) = asset.filter(|_| !self.prim_paths.is_empty()) else {
            self.unbind();
            return;
        };
        if self.bound_asset == Some(key) {
            return;
        }
        let entries = self.prim_paths.iter().enumerate();
        let lookup: HashMap<&str, usize> = entries.map(|(i, path)| (path.as_str(), i)).collect();
        let parts = asset.parts().iter();
        self.part_to_entry = parts
            .map(|part| match_prim_path(&part.prim_path, &lookup))
            .collect();
        self.bound_asset = Some(key);
    }

    /// The place in the list of the prim that `part_index` of `asset_key` belongs to.
    pub(super) fn entry_of(&self, asset_key: AssetKey, part_index: usize) -> Option<usize> {
        if self.bound_asset != Some(asset_key) {
            return None;
        }
        self.part_to_entry.get(part_index).copied().flatten()
    }
}

/// Finds the exact prim path match, else the longest ancestor prim path in `lookup`.
fn match_prim_path(prim_path: &str, lookup: &HashMap<&str, usize>) -> Option<usize> {
    let mut current = prim_path;
    loop {
        if let Some(&idx) = lookup.get(current) {
            return Some(idx);
        }
        let (parent, _) = current.rsplit_once('/')?;
        if parent.is_empty() {
            return None;
        }
        current = parent;
    }
}
