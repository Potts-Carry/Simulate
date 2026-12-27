//! Async OpenFreeMap / OpenMapTiles `water` MVT streaming, LRU caching, and frame tile selection.

#[cfg(test)]
mod tests;
mod towns;
mod transport;
pub(crate) use towns::Towns;
pub(super) use transport::water_radius_m;

use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
};

use sim_geo::Geodetic;
use tracing::debug;

use crate::{SharedMapRuntime, landcover::TileSet};

use super::{
    OsmWaterMask, SlotWaterFrame,
    mask::WATER_TILE_ZOOM,
    triangulate::{DecodedWaterTile, WaterPatch},
};
use transport::{
    EventChannel, WaterEvent, decode_water_event, parse_tilejson_template, spawn_fetch,
    spawn_tilejson_fetch, visible_water_tiles,
};

const MAX_RESIDENT_WATER_TILES: usize = 192;
const MAX_CONCURRENT_WATER_FETCHES: usize = 10;
const LRU_GRACE_FRAMES: u64 = 300;
const MAX_UPLOADS_PER_FRAME: usize = 8;

pub(crate) struct WaterGpuSyncBatch {
    pub(crate) clear: bool,
    pub(crate) generation: u64,
    pub(crate) evictions: Vec<u64>,
    pub(crate) uploads: Vec<(u64, DecodedWaterTile)>,
    pub(crate) drawn: Vec<DrawnWaterTile>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DrawnWaterTile {
    pub(crate) gpu_id: u64,
    pub(crate) anchor_geo: Geodetic,
    pub(crate) patch: WaterPatch,
    pub(crate) elevation_m: Option<f64>,
}

enum TileState {
    Fetching,
    Resident {
        gpu_id: u64,
        gpu_ready: bool,
        anchor_geo: Geodetic,
        patches: Vec<WaterPatch>,
        surfaces: Box<[u16]>,
        last_used_frame: u64,
    },
    Empty {
        last_used_frame: u64,
    },
    Failed {
        retry_after_frame: u64,
    },
}

/// Manages OpenMapTiles `water` polygon tiles, resident GPU meshes, and CPU water masks.
pub(crate) struct OsmWaterManager {
    tilejson_url: Option<String>,
    tile_url_template: Option<String>,
    tilejson_requested: bool,
    generation: u64,
    next_gpu_id: u64,
    frame_counter: u64,
    tiles: BTreeMap<(u32, u32), TileState>,
    mask: OsmWaterMask,
    pub(crate) land_cover: TileSet,
    pub(crate) towns: Towns,
    in_flight: usize,
    channel: EventChannel,
    drawn: Vec<DrawnWaterTile>,
    pending_clear: bool,
    pending_evictions: Vec<u64>,
    pending_uploads: VecDeque<((u32, u32), u64, DecodedWaterTile)>,
}

impl OsmWaterManager {
    pub(crate) fn new(tilejson_url: Option<String>) -> Self {
        Self {
            tilejson_url,
            tile_url_template: None,
            tilejson_requested: false,
            generation: 0,
            next_gpu_id: 1,
            frame_counter: 0,
            tiles: BTreeMap::new(),
            mask: OsmWaterMask::default(),
            land_cover: BTreeMap::new(),
            towns: Towns::default(),
            in_flight: 0,
            channel: EventChannel::new(),
            drawn: Vec::new(),
            pending_clear: false,
            pending_evictions: Vec::new(),
            pending_uploads: VecDeque::new(),
        }
    }

    pub(crate) fn set_tilejson_url(&mut self, url: Option<String>) {
        if self.tilejson_url == url {
            return;
        }
        self.generation = self.generation.wrapping_add(1);
        self.tilejson_url = url;
        self.tile_url_template = None;
        self.tilejson_requested = false;
        self.tiles.clear();
        self.land_cover.clear();
        self.towns = Towns::default();
        self.mask = OsmWaterMask::default();
        self.in_flight = 0;
        self.drawn.clear();
        self.pending_clear = true;
        self.pending_evictions.clear();
        self.pending_uploads.clear();
    }

    pub(crate) fn mask(&self) -> &OsmWaterMask {
        &self.mask
    }

    /// Select the mesh patch that owns the local reflection point.
    pub(super) fn surface_at<'a>(
        &self,
        drawn: &'a [DrawnWaterTile],
        lat: f64,
        lon: f64,
    ) -> Option<&'a DrawnWaterTile> {
        let (key, cell) = self.mask.nearest_surface(lat, lon)?;
        let TileState::Resident {
            gpu_id,
            patches,
            surfaces,
            ..
        } = self.tiles.get(&key)?
        else {
            return None;
        };
        let index = surfaces.get(cell).copied().unwrap_or_default();
        let patch = patches.get(usize::from(index))?;
        drawn
            .iter()
            .find(|d| d.gpu_id == *gpu_id && d.patch.start == patch.start)
    }

    pub(crate) fn has_pending_work(&self) -> bool {
        self.tilejson_url.is_some()
            && (self.in_flight > 0
                || self.towns.is_fetching()
                || !self.pending_uploads.is_empty()
                || !self.pending_evictions.is_empty()
                || self.pending_clear)
    }

    pub(crate) fn step(&mut self, runtime: &SharedMapRuntime, frame: &SlotWaterFrame) {
        self.frame_counter = self.frame_counter.wrapping_add(1);
        self.drain_events();

        let Some(tj_url) = self.tilejson_url.clone() else {
            self.drawn.clear();
            return;
        };
        if self.tile_url_template.is_none() && !self.tilejson_requested {
            self.start_tilejson(runtime, &tj_url);
        }

        let candidates = visible_water_tiles(&frame.stamp);
        self.drawn.clear();
        let mut to_fetch = Vec::new();
        for (dist_sq, tx, ty) in candidates {
            match self.tiles.get_mut(&(tx, ty)) {
                Some(TileState::Resident {
                    gpu_id,
                    gpu_ready,
                    anchor_geo,
                    patches,
                    last_used_frame,
                    ..
                }) => {
                    *last_used_frame = self.frame_counter;
                    if *gpu_ready {
                        self.drawn
                            .extend(patches.iter().map(|&patch| DrawnWaterTile {
                                gpu_id: *gpu_id,
                                anchor_geo: *anchor_geo,
                                patch,
                                elevation_m: None,
                            }));
                    }
                }
                Some(TileState::Empty { last_used_frame }) => {
                    *last_used_frame = self.frame_counter;
                }
                Some(TileState::Fetching) => {}
                Some(TileState::Failed { retry_after_frame }) => {
                    if self.frame_counter >= *retry_after_frame {
                        to_fetch.push((dist_sq, tx, ty));
                    }
                }
                None => to_fetch.push((dist_sq, tx, ty)),
            }
        }

        self.dispatch_tile_fetches(runtime, frame.stamp.render_body.radius_meters, to_fetch);
        self.evict_lru();
        if let Some(template) = &self.tile_url_template {
            let (channel, generation) = (&self.channel, self.generation);
            self.towns
                .step(runtime, channel, generation, template, &frame.stamp);
        }
    }

    fn start_tilejson(&mut self, runtime: &SharedMapRuntime, tj_url: &str) {
        if let Some(bytes) = crate::runtime::tile_json::cached_tile_json_bytes(tj_url)
            && let Some(template) = parse_tilejson_template(&bytes)
        {
            self.tile_url_template = Some(template);
            self.tilejson_requested = true;
        } else if let Some(loader) = runtime.shared_assets().loader().cloned() {
            self.tilejson_requested = true;
            self.in_flight = self.in_flight.wrapping_add(1);
            spawn_tilejson_fetch(
                runtime,
                &self.channel,
                self.generation,
                loader,
                tj_url.to_owned(),
            );
        }
    }

    fn dispatch_tile_fetches(
        &mut self,
        runtime: &SharedMapRuntime,
        radius_m: f64,
        mut to_fetch: Vec<(f64, u32, u32)>,
    ) {
        let Some(template) = self.tile_url_template.clone() else {
            return;
        };
        let Some(loader) = runtime.shared_assets().loader().cloned() else {
            return;
        };
        to_fetch.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, tx, ty) in to_fetch {
            if self.in_flight >= MAX_CONCURRENT_WATER_FETCHES {
                break;
            }
            let url = template
                .replace("{z}", &WATER_TILE_ZOOM.to_string())
                .replace("{x}", &tx.to_string())
                .replace("{y}", &ty.to_string());
            self.tiles.insert((tx, ty), TileState::Fetching);
            self.in_flight = self.in_flight.wrapping_add(1);
            let generation = self.generation;
            spawn_fetch(runtime, &self.channel, loader.clone(), url, move |bytes| {
                decode_water_event(generation, tx, ty, radius_m, bytes)
            });
        }
    }

    pub(crate) fn take_gpu_sync(&mut self, draw_water: bool) -> WaterGpuSyncBatch {
        let budget = MAX_UPLOADS_PER_FRAME.min(self.pending_uploads.len());
        let mut uploads = Vec::with_capacity(budget);
        for _ in 0..budget {
            let Some((key, gpu_id, decoded)) = self.pending_uploads.pop_front() else {
                break;
            };
            if let Some(TileState::Resident { gpu_ready, .. }) = self.tiles.get_mut(&key) {
                *gpu_ready = true;
            }
            uploads.push((gpu_id, decoded));
        }
        WaterGpuSyncBatch {
            clear: std::mem::take(&mut self.pending_clear),
            generation: self.generation,
            evictions: std::mem::take(&mut self.pending_evictions),
            uploads,
            drawn: if draw_water {
                self.drawn.clone()
            } else {
                Vec::new()
            },
        }
    }

    fn drain_events(&mut self) {
        for ev in self.channel.drain() {
            match ev {
                WaterEvent::TileJson { generation, result } if generation == self.generation => {
                    self.in_flight = self.in_flight.saturating_sub(1);
                    match result {
                        Ok(template) => {
                            debug!(template = %template, "resolved OSM water vector TileJSON");
                            self.tile_url_template = Some(template);
                        }
                        Err(err) => {
                            debug!(error = %err, "OSM water TileJSON unavailable");
                        }
                    }
                }
                WaterEvent::VectorTile {
                    generation,
                    payload,
                } if generation == self.generation => {
                    let transport::WaterTilePayload {
                        x,
                        y,
                        decoded,
                        raw_mask,
                        land_cover,
                        failed,
                    } = *payload;
                    self.in_flight = self.in_flight.saturating_sub(1);
                    if failed {
                        self.tiles.insert(
                            (x, y),
                            TileState::Failed {
                                retry_after_frame: self.frame_counter.saturating_add(180),
                            },
                        );
                        continue;
                    }
                    if let Some(cover) = land_cover {
                        self.land_cover.insert((x, y), Arc::new(cover));
                    }
                    self.mask.insert_tile(WATER_TILE_ZOOM, x, y, raw_mask);
                    if let Some(tile) = decoded {
                        self.queue_upload((x, y), tile);
                    } else {
                        self.tiles.insert(
                            (x, y),
                            TileState::Empty {
                                last_used_frame: self.frame_counter,
                            },
                        );
                    }
                }
                WaterEvent::Town {
                    generation,
                    key,
                    result,
                } if generation == self.generation => self.towns.arrive(key, result),
                _ => {}
            }
        }
    }

    fn queue_upload(&mut self, key: (u32, u32), mut tile: DecodedWaterTile) {
        let gpu_id = self.next_gpu_id;
        self.next_gpu_id = self.next_gpu_id.wrapping_add(1);
        self.tiles.insert(
            key,
            TileState::Resident {
                gpu_id,
                gpu_ready: false,
                anchor_geo: tile.anchor_geo,
                patches: std::mem::take(&mut tile.patches),
                surfaces: std::mem::take(&mut tile.surfaces),
                last_used_frame: self.frame_counter,
            },
        );
        self.pending_uploads.push_back((key, gpu_id, tile));
    }

    fn evict_lru(&mut self) {
        if self.tiles.len() <= MAX_RESIDENT_WATER_TILES {
            return;
        }
        let mut candidates: Vec<(u64, (u32, u32))> = self
            .tiles
            .iter()
            .filter_map(|(&key, state)| match state {
                TileState::Resident {
                    gpu_ready: true,
                    last_used_frame,
                    ..
                }
                | TileState::Empty { last_used_frame }
                    if self.frame_counter.saturating_sub(*last_used_frame) > LRU_GRACE_FRAMES =>
                {
                    Some((*last_used_frame, key))
                }
                _ => None,
            })
            .collect();
        candidates.sort_by_key(|&(used, _)| used);
        let to_evict = self.tiles.len().saturating_sub(MAX_RESIDENT_WATER_TILES);
        for &(_, key) in candidates.iter().take(to_evict) {
            if let Some(removed) = self.tiles.remove(&key) {
                self.mask.remove_tile(WATER_TILE_ZOOM, key.0, key.1);
                self.land_cover.remove(&key);
                if let TileState::Resident { gpu_id, .. } = removed {
                    self.pending_evictions.push(gpu_id);
                }
            }
        }
    }
}
