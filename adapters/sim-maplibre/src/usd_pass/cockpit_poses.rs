//! Per-prim delta transform overrides for ownship 3D cockpit controls.
//!
//! Prim paths are bound to [`UsdAircraftAsset`] part indices once per asset/manifest pair
//! and reused across frames without rebuilding meshes or reallocating transform buffers.

use glam::DMat4;

use super::AssetKey;
use super::prim_binding::PrimBinding;
use crate::UsdAircraftAsset;

/// Cached ownship cockpit-control pose overrides bound to the active ownship asset.
#[derive(Default)]
pub(crate) struct OwnshipCockpitPoses {
    binding: PrimBinding,
    transforms: Vec<DMat4>,
}

impl OwnshipCockpitPoses {
    /// Clears all stored overrides and asset bindings.
    pub(crate) fn clear(&mut self) {
        self.binding.clear();
        self.transforms.clear();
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
        self.transforms.clear();
        self.transforms.extend_from_slice(transforms);
        self.binding.bind(asset, prim_paths);
    }

    /// Finds the parts again when ownship is another airframe.
    pub(crate) fn rebind(&mut self, asset: Option<(AssetKey, &UsdAircraftAsset)>) {
        self.binding.rebind(asset);
    }

    /// Returns the finite USD airframe-frame delta matrix overriding `part_index` on
    /// `asset_key`, if one is bound.
    pub(crate) fn delta_for_part(&self, asset_key: AssetKey, part_index: usize) -> Option<DMat4> {
        let pose = self.binding.entry_of(asset_key, part_index)?;
        let delta = self.transforms.get(pose).copied()?;
        delta.is_finite().then_some(delta)
    }

    /// Whether `part_index` on `asset_key` has an active cockpit pose override.
    pub(crate) fn has_override(&self, asset_key: AssetKey, part_index: usize) -> bool {
        self.binding.entry_of(asset_key, part_index).is_some()
    }
}
