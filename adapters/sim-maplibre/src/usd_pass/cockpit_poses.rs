//! Per-prim delta transform overrides for ownship 3D cockpit controls.
//!
//! Prim paths are bound to [`UsdAircraftAsset`] part indices once per asset/manifest pair
//! and reused across frames without rebuilding meshes or reallocating transform buffers.

use std::collections::HashMap;

use glam::DMat4;

use super::AssetKey;
use crate::UsdAircraftAsset;

/// Cached ownship cockpit-control pose overrides bound to the active ownship asset.
#[derive(Default)]
pub(crate) struct OwnshipCockpitPoses {
    prim_paths: Vec<String>,
    transforms: Vec<DMat4>,
    bound_asset: Option<AssetKey>,
    part_to_pose: Vec<Option<usize>>,
}

impl OwnshipCockpitPoses {
    /// Clears all stored overrides and asset bindings.
    pub(crate) fn clear(&mut self) {
        self.prim_paths.clear();
        self.transforms.clear();
        self.bound_asset = None;
        self.part_to_pose.clear();
    }

    /// Replaces the active ownship pose overrides, rebinding part indices only when
    /// `prim_paths` or the active ownship `asset` key changes.
    pub(crate) fn set_poses(
        &mut self,
        asset: Option<(AssetKey, &UsdAircraftAsset)>,
        prim_paths: &[String],
        transforms: &[DMat4],
    ) {
        if prim_paths.is_empty() || transforms.is_empty() {
            self.clear();
            return;
        }
        if self.prim_paths.as_slice() != prim_paths {
            self.prim_paths.clear();
            self.prim_paths.extend_from_slice(prim_paths);
            self.bound_asset = None;
        }
        self.transforms.clear();
        self.transforms.extend_from_slice(transforms);
        self.rebind(asset);
    }

    /// Ensures `part_to_pose` matches `asset`, doing nothing when already bound to it.
    pub(crate) fn rebind(&mut self, asset: Option<(AssetKey, &UsdAircraftAsset)>) {
        if self.prim_paths.is_empty() {
            self.bound_asset = None;
            self.part_to_pose.clear();
            return;
        }
        let Some((key, asset)) = asset else {
            self.bound_asset = None;
            self.part_to_pose.clear();
            return;
        };
        if self.bound_asset == Some(key) {
            return;
        }
        let lookup: HashMap<&str, usize> = self
            .prim_paths
            .iter()
            .enumerate()
            .map(|(idx, path)| (path.as_str(), idx))
            .collect();
        self.part_to_pose.clear();
        self.part_to_pose.reserve(asset.parts().len());
        for part in asset.parts() {
            self.part_to_pose
                .push(match_prim_path(&part.prim_path, &lookup));
        }
        self.bound_asset = Some(key);
    }

    /// Returns the finite USD airframe-frame delta matrix overriding `part_index` on
    /// `asset_key`, if one is bound.
    pub(crate) fn delta_for_part(&self, asset_key: AssetKey, part_index: usize) -> Option<DMat4> {
        if self.bound_asset != Some(asset_key) {
            return None;
        }
        let pose_idx = self.part_to_pose.get(part_index).copied().flatten()?;
        let delta = self.transforms.get(pose_idx).copied()?;
        delta.is_finite().then_some(delta)
    }

    /// Whether `part_index` on `asset_key` has an active cockpit pose override.
    pub(crate) fn has_override(&self, asset_key: AssetKey, part_index: usize) -> bool {
        self.bound_asset == Some(asset_key)
            && self
                .part_to_pose
                .get(part_index)
                .copied()
                .flatten()
                .is_some()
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
