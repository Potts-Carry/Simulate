//! How the lamps on the panel of ownship are lit, which avionics decide.

use super::AssetKey;
use super::prim_binding::PrimBinding;
use crate::UsdAircraftAsset;

/// The light of ownship's panel lamps, bound to the parts of its airframe.
#[derive(Default)]
pub(crate) struct OwnshipLamps {
    binding: PrimBinding,
    light: Vec<[f32; 3]>,
}

impl OwnshipLamps {
    /// Has the parts at `prim_paths` glow in `light`, each by its share of what its material
    /// gives off, in linear red, green and blue, and all others not.
    pub(crate) fn set(
        &mut self,
        asset: Option<(AssetKey, &UsdAircraftAsset)>,
        prim_paths: &[String],
        light: &[[f32; 3]],
    ) {
        self.binding.bind(asset, prim_paths);
        self.light.clear();
        self.light.extend_from_slice(light);
    }

    /// Finds the parts again when ownship is another airframe.
    pub(crate) fn rebind(&mut self, asset: Option<(AssetKey, &UsdAircraftAsset)>) {
        self.binding.rebind(asset);
    }

    /// The light of `part_index` on `asset_key`, if it is a lamp that is told of.
    pub(crate) fn of_part(&self, asset_key: AssetKey, part_index: usize) -> Option<[f32; 3]> {
        let lamp = self.binding.entry_of(asset_key, part_index)?;
        self.light.get(lamp).copied()
    }
}
