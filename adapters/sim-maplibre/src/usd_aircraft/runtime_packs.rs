//! Runtime `.simpack` lookups for offloaded pre-baked ambient occlusion tables and USD stages
//! when the `web-lazy-hangar` feature is enabled.

use crate::MapAdapterError;

/// Returns the pre-baked ambient occlusion bytes for `pack_id` (e.g. `"c172p"`, `"p38g"`,
/// `"x500"`) from the installed runtime `.simpack` archive at `ao_path`.
#[cfg(feature = "web-lazy-hangar")]
pub(super) fn runtime_ao_bytes(pack_id: &str, ao_path: &str) -> Result<Vec<u8>, MapAdapterError> {
    sim_pack::runtime_pack_entry(pack_id, ao_path).map_err(|err| match err {
        sim_pack::PackError::AssetNotLoaded { pack_id } => {
            MapAdapterError::AssetNotLoaded { pack_id }
        }
        other => MapAdapterError::OpenUsd {
            detail: other.to_string(),
        },
    })
}

/// Returns `raketa`'s OpenUSD stage bytes, propagating `AssetNotLoaded` when unloaded.
pub(super) fn raketa_usd_bytes() -> Result<Vec<u8>, MapAdapterError> {
    #[cfg(not(feature = "web-lazy-hangar"))]
    {
        Ok(sim_raketa::raketa_usd_bytes().to_vec())
    }
    #[cfg(feature = "web-lazy-hangar")]
    {
        let bytes = sim_pack::runtime_pack_entry("raketa", "assets/retro_rocket_v4.usd").map_err(
            |err| match err {
                sim_pack::PackError::AssetNotLoaded { pack_id } => {
                    MapAdapterError::AssetNotLoaded { pack_id }
                }
                other => MapAdapterError::OpenUsd {
                    detail: other.to_string(),
                },
            },
        )?;
        sim_raketa::install_raketa_usd_bytes(bytes.clone());
        Ok(bytes)
    }
}
