//! Where the maps' tiles come from: real tile servers, or the offline regional catalog.

#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::sync::Arc;

#[cfg(any(test, target_arch = "wasm32"))]
mod airspace;

use sim_geo::Geodetic;
use sim_maplibre::{
    BuiltinAirframe, ChartAssetStore, CockpitDeviceTier, HybridTileLoader, SceneryEndpoints,
    SharedLoader, SharedMapRuntime, TruthSceneConfig, TruthSceneMap, UsdAircraftAsset, ViewSlotId,
    truth_real_world_style,
};
use sim_scenery::{CatalogScenery, LiveDemBridge, RunwayDatum, TileId};

use super::{SENSOR_HEIGHT_PX, SENSOR_WIDTH_PX, live_ground::LiveGround};
use crate::error::AppSimError;

/// Everything the rig needs from a [`ScenerySource`] to load and draw tiles.
pub(super) struct SceneryLoader {
    /// Transport every map fetches tiles through.
    pub loader: SharedLoader,
    /// Style URLs of the source's tile servers.
    pub endpoints: SceneryEndpoints,
    /// The offline catalog, supplied to the maps synchronously.
    pub catalog: Option<CatalogScenery>,
    /// Terrarium tiles the transport fetched, waiting for the live Earth surface.
    pub live_ground: Option<LiveGround>,
}

/// Environment variable selecting the offline regional catalog instead of tile servers.
pub const OFFLINE_SCENERY_ENV: &str = "SIMULATE_OFFLINE_SCENERY";

/// Environment variable overriding the native tile cache directory.
#[cfg(not(target_arch = "wasm32"))]
pub const TILE_CACHE_ENV: &str = "SIMULATE_TILE_CACHE_DIR";

/// Tile source of every map in the rig.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScenerySource {
    /// Esri World Imagery, AWS Terrarium DEM, and OpenFreeMap vectors over HTTP.
    RealWorld {
        /// Directory keeping downloaded tiles across runs (native only).
        #[cfg(not(target_arch = "wasm32"))]
        cache_dir: Option<PathBuf>,
    },
    /// The synthetic regional catalog, served in memory with no network.
    Catalog,
}

impl ScenerySource {
    /// The offline catalog when `$SIMULATE_OFFLINE_SCENERY` is set, real-world tiles otherwise.
    #[must_use]
    pub fn from_environment() -> Self {
        if std::env::var_os(OFFLINE_SCENERY_ENV).is_some() {
            Self::Catalog
        } else {
            Self::real_world_from_environment()
        }
    }

    /// Real-world tiles, cached under `$SIMULATE_TILE_CACHE_DIR`, the workspace's
    /// `target/simulate-tile-cache`, or a writable OS cache directory fallback.
    #[must_use]
    pub fn real_world_from_environment() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            Self::RealWorld {
                cache_dir: resolve_tile_cache_dir(),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            Self::RealWorld {}
        }
    }

    /// The loader, style endpoints, offline catalog, and live DEM hand-off of this source;
    /// the loader also serves the EFB's approach plates from `charts`.
    pub(super) fn loader(
        &self,
        charts: ChartAssetStore,
        datum: &RunwayDatum,
    ) -> Result<SceneryLoader, AppSimError> {
        match self {
            Self::Catalog => {
                let scenery = crate::world_surface::stamped_regional_catalog(datum)
                    .map_err(sim_scenario::ScenarioError::from)?;
                let max_dem = scenery
                    .elevation_tiles()
                    .map(|t| t.zoom)
                    .max()
                    .unwrap_or(14);
                let max_ortho = scenery.imagery_tiles().map(|t| t.zoom).max().unwrap_or(15);
                let loader = catalog_transport(Arc::new(scenery.clone()))
                    .with_chart_store(charts)
                    .into_shared_loader();
                Ok(SceneryLoader {
                    loader,
                    endpoints: SceneryEndpoints::catalog(max_dem, max_ortho),
                    catalog: Some(scenery),
                    live_ground: None,
                })
            }
            #[cfg(not(target_arch = "wasm32"))]
            Self::RealWorld { cache_dir } => Ok(real_world_loader(
                HybridTileLoader::new(None, cache_dir.clone()).with_chart_store(charts),
                datum,
            )),
            #[cfg(target_arch = "wasm32")]
            Self::RealWorld {} => Ok(real_world_loader(
                HybridTileLoader::new(None).with_chart_store(charts),
                datum,
            )),
        }
    }
}

/// The offline catalog's transport: catalog URLs from memory and nothing over the network,
/// since the catalog's styles name no other tile server.
#[cfg(not(target_arch = "wasm32"))]
fn catalog_transport(scenery: Arc<CatalogScenery>) -> HybridTileLoader {
    HybridTileLoader::new(Some(scenery), None)
}

#[cfg(not(target_arch = "wasm32"))]
fn resolve_tile_cache_dir() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os(TILE_CACHE_ENV) {
        if explicit.is_empty() {
            return None;
        }
        return ensure_writable_cache_dir(PathBuf::from(explicit));
    }
    let workspace_target = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target");
    if workspace_target.is_dir()
        && let Some(dir) = ensure_writable_cache_dir(workspace_target.join("simulate-tile-cache"))
    {
        return Some(dir);
    }
    for candidate in fallback_cache_candidates() {
        if let Some(dir) = ensure_writable_cache_dir(candidate) {
            return Some(dir);
        }
    }
    tracing::warn!("no writable tile cache directory available; running without disk tile cache");
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn fallback_cache_candidates() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()) {
        dirs.push(PathBuf::from(xdg).join("simulate-tile-cache"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
        dirs.push(PathBuf::from(local).join("Simulate").join("tile-cache"));
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        let home = PathBuf::from(home);
        #[cfg(target_os = "macos")]
        dirs.push(home.join("Library/Caches/Simulate/tile-cache"));
        #[cfg(not(target_os = "macos"))]
        dirs.push(home.join(".cache/simulate-tile-cache"));
    }
    dirs.push(std::env::temp_dir().join("simulate-tile-cache"));
    dirs
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn ensure_writable_cache_dir(dir: PathBuf) -> Option<PathBuf> {
    if let Err(error) = std::fs::create_dir_all(&dir) {
        tracing::warn!(path = %dir.display(), %error, "tile cache directory unavailable");
        return None;
    }
    let probe = dir.join(format!(".sim-cache-probe-{}", std::process::id()));
    match std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&probe)
    {
        Ok(_) => {
            let _removed = std::fs::remove_file(&probe);
            Some(dir)
        }
        Err(error) => {
            tracing::warn!(path = %dir.display(), %error, "tile cache directory is not writable");
            None
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn catalog_transport(scenery: Arc<CatalogScenery>) -> HybridTileLoader {
    HybridTileLoader::new(Some(scenery))
}

fn real_world_loader(transport: HybridTileLoader, datum: &RunwayDatum) -> SceneryLoader {
    let bridge = LiveDemBridge::new();
    let endpoints = SceneryEndpoints::real_world();
    #[cfg(target_arch = "wasm32")]
    let endpoints = SceneryEndpoints {
        nasr_airspace: airspace::bundled_source(),
        ..endpoints
    };
    let transport = transport
        .with_ocean_drape(endpoints.vector_tilejson.clone())
        .with_runway_datum(datum.clone())
        .with_live_dem_bridge(bridge.clone());
    let live_ground = LiveGround::new(bridge, Some(transport.clone()), endpoints.dem_tiles.clone());
    SceneryLoader {
        loader: transport.into_shared_loader(),
        endpoints,
        catalog: None,
        live_ground: Some(live_ground),
    }
}

/// Slippy-map tile containing `position` at `zoom`.
pub(super) fn tile_at(position: &Geodetic, zoom: u8) -> TileId {
    let n = f64::from(1_u32 << zoom.min(30));
    let lat = position.lat_rad.clamp(-1.484_4, 1.484_4);
    let x = ((position.lon_rad.to_degrees() + 180.0) / 360.0 * n).floor();
    let y = ((1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / std::f64::consts::PI) * 0.5 * n).floor();
    TileId {
        zoom,
        x: x.clamp(0.0, n - 1.0) as u32,
        y: y.clamp(0.0, n - 1.0) as u32,
    }
}

/// Assembles the physical scene map, optional aux sensor slot, and synchronous catalog data.
pub(super) fn build_truth_scene(
    runtime: &SharedMapRuntime,
    endpoints: &SceneryEndpoints,
    catalog: Option<&CatalogScenery>,
    window_px: [u32; 2],
    register_aux_sensor: bool,
) -> Result<(TruthSceneMap, Option<ViewSlotId>), AppSimError> {
    let handheld = runtime.device_tier() == CockpitDeviceTier::Handheld;
    let otw_size = crate::app::surface_scale::capped_otw_size(window_px, handheld);
    let asset = UsdAircraftAsset::builtin(BuiltinAirframe::C172)?;
    let mut truth = TruthSceneMap::new(
        runtime,
        truth_real_world_style(endpoints)?,
        TruthSceneConfig {
            otw_size,
            stereo_otw: false,
            otw_depth_readout: true,
            sensor_size: if handheld {
                [64, 64]
            } else {
                [SENSOR_WIDTH_PX, SENSOR_HEIGHT_PX]
            },
            request_overscan: 1.22,
        },
        asset,
    )?;
    let aux_virtual_camera_slot = (register_aux_sensor && !handheld)
        .then(|| truth.register_virtual_camera(SENSOR_WIDTH_PX, SENSOR_HEIGHT_PX, true))
        .transpose()?;
    truth.set_water_tilejson_url(endpoints.vector_tilejson.clone());
    if let Some(scenery) = catalog {
        let _supplied = truth.supply_dem_synchronously(scenery)?;
        let _supplied_ortho = truth.supply_ortho_synchronously(scenery)?;
    }
    Ok((truth, aux_virtual_camera_slot))
}
