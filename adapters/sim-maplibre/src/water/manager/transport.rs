//! Async TileJSON/MVT water transport and visible `z=13` tile selection.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{self, Receiver, Sender};
#[cfg(target_arch = "wasm32")]
use std::{cell::RefCell, rc::Rc};

use glam::{DMat4, DVec3};
use maplibre::io::{resource_loader::SharedLoader, source_client::HttpClient, tile_json::TileJson};
use sim_geo::Geodetic;

use crate::{
    SharedMapRuntime,
    landcover::{LandCover, RasterGrid},
    pose::{sphere_enu_basis, unit_sphere_from_geodetic},
    towns::Town,
};

use super::super::{
    mask::WATER_TILE_ZOOM,
    mvt::decode_mvt_water_tile,
    triangulate::{DecodedWaterTile, build_water_tile_mesh, earth_radius_m, tile_uv_to_geodetic},
};

/// Bound the z13 working set in tile space. A fixed kilometre cutoff
/// otherwise exceeds the tile budget and drops *all* water near the poles.
pub(in crate::water) fn water_radius_m(radius: f64, latitude_deg: f64) -> f64 {
    let tile_m = std::f64::consts::TAU * radius * latitude_deg.to_radians().cos().abs()
        / f64::from(1_u32 << WATER_TILE_ZOOM);
    (8.0 * tile_m).min(34_000.0)
}

pub(super) struct WaterTilePayload {
    pub(super) x: u32,
    pub(super) y: u32,
    pub(super) decoded: Option<DecodedWaterTile>,
    pub(super) raw_mask: [u64; 64],
    pub(super) failed: bool,
    pub(super) land_cover: Option<LandCover>,
}

pub(super) enum WaterEvent {
    TileJson {
        generation: u64,
        result: Result<String, String>,
    },
    VectorTile {
        generation: u64,
        payload: Box<WaterTilePayload>,
    },
    Town {
        generation: u64,
        key: (u32, u32),
        result: Result<Option<Box<Town>>, ()>,
    },
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) struct EventChannel {
    tx: Sender<WaterEvent>,
    rx: Receiver<WaterEvent>,
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone)]
pub(super) struct EventChannel {
    queue: Rc<RefCell<Vec<WaterEvent>>>,
}

impl EventChannel {
    pub(super) fn new() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (tx, rx) = mpsc::channel();
            Self { tx, rx }
        }
        #[cfg(target_arch = "wasm32")]
        {
            Self {
                queue: Rc::new(RefCell::new(Vec::new())),
            }
        }
    }

    pub(super) fn drain(&self) -> Vec<WaterEvent> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut out = Vec::new();
            while let Ok(ev) = self.rx.try_recv() {
                out.push(ev);
            }
            out
        }
        #[cfg(target_arch = "wasm32")]
        {
            std::mem::take(&mut *self.queue.borrow_mut())
        }
    }
}

pub(super) fn parse_tilejson_template(bytes: &[u8]) -> Option<String> {
    let tj = TileJson::from_json_slice(bytes).ok()?;
    tj.tiles.into_iter().next()
}

pub(super) fn visible_water_tiles(stamp: &crate::ConformalFrameStamp) -> Vec<(f64, u32, u32)> {
    let radius = stamp.render_body.radius_meters;
    if !radius.is_finite() || radius <= 0.0 {
        return Vec::new();
    }
    let extent = water_radius_m(radius, stamp.anchor.lat_deg);
    let cos_lat = stamp.anchor.lat_deg.to_radians().cos().abs().max(0.01);
    // Beyond the surface shader's 38 km slant fade even a high
    // mountain lake is covered by the distant imagery pass.
    if stamp.anchor.altitude_msl_m > 45_000.0 || stamp.anchor.lat_deg.abs() > 85.051_128 {
        return Vec::new();
    }
    let d_lat_deg = (extent / radius).to_degrees();
    let d_lon_deg = (extent / (radius * cos_lat)).to_degrees();
    let (tx0, ty1) = slippy_xy(
        stamp.anchor.lat_deg - d_lat_deg,
        stamp.anchor.lon_deg - d_lon_deg,
    );
    let (tx1, ty0) = slippy_xy(
        stamp.anchor.lat_deg + d_lat_deg,
        stamp.anchor.lon_deg + d_lon_deg,
    );
    let n_tiles = 1_u32 << WATER_TILE_ZOOM;

    let [ae, an, _au] = sphere_enu_basis(stamp.anchor.lat_deg, stamp.anchor.lon_deg);
    let anchor_u = unit_sphere_from_geodetic(&Geodetic::from_degrees(
        stamp.anchor.lat_deg,
        stamp.anchor.lon_deg,
        0.0,
    ));
    let view_cols: &[[f64; 4]; 4] = stamp.external_view.view.as_ref();
    let view = DMat4::from_cols_array_2d(view_cols);
    let fwd_enu = (-view.row(2).truncate()).normalize_or(DVec3::Y);
    let fwd_horz = DVec3::new(fwd_enu.x, fwd_enu.y, 0.0).normalize_or(DVec3::Y);

    let y_min = ty0.min(ty1);
    let y_max = ty0.max(ty1);
    let x_span = if tx1 >= tx0 {
        tx1.saturating_sub(tx0)
    } else {
        n_tiles.saturating_sub(tx0).saturating_add(tx1)
    };
    let mut out = Vec::new();
    for ty in y_min..=y_max {
        for step in 0..=x_span {
            let tx = tx0.wrapping_add(step) % n_tiles;
            let center_geo = tile_uv_to_geodetic(WATER_TILE_ZOOM, tx, ty, 0.5, 0.5);
            let center_u = unit_sphere_from_geodetic(&center_geo);
            let delta = (center_u - anchor_u) * radius;
            let e = delta.dot(ae);
            let n = delta.dot(an);
            let dist_sq = e * e + n * n;
            if dist_sq > extent * extent {
                continue;
            }
            let along = e * fwd_horz.x + n * fwd_horz.y;
            let behind = (stamp.anchor.altitude_msl_m * 1.5).max(5_500.0);
            if fwd_enu.z > -0.74 && along < -behind {
                continue;
            }
            out.push((dist_sq, tx, ty));
        }
    }
    out
}

fn slippy_xy(lat_deg: f64, lon_deg: f64) -> (u32, u32) {
    let n = f64::from(1_u32 << WATER_TILE_ZOOM);
    let lat = lat_deg.clamp(-85.051_128, 85.051_128).to_radians();
    let lon_wrapped = (lon_deg + 180.0).rem_euclid(360.0);
    let x = (lon_wrapped / 360.0 * n).floor().clamp(0.0, n - 1.0) as u32;
    let y = ((1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / std::f64::consts::PI) * 0.5 * n)
        .floor()
        .clamp(0.0, n - 1.0) as u32;
    (x, y)
}

pub(super) fn spawn_tilejson_fetch(
    runtime: &SharedMapRuntime,
    channel: &EventChannel,
    generation: u64,
    loader: SharedLoader,
    url: String,
) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let tx = channel.tx.clone();
        runtime.spawn_detached(async move {
            let result = match loader.fetch(&url).await {
                Ok(bytes) => {
                    let _cached = crate::cache_tile_json(&url, &bytes);
                    parse_tilejson_template(&bytes)
                        .ok_or_else(|| "no vector tile template in TileJSON".to_owned())
                }
                Err(err) => Err(err.to_string()),
            };
            let _sent = tx.send(WaterEvent::TileJson { generation, result });
        });
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _unused = runtime;
        let queue = Rc::clone(&channel.queue);
        wasm_bindgen_futures::spawn_local(async move {
            let result = match loader.fetch(&url).await {
                Ok(bytes) => {
                    let _cached = crate::cache_tile_json(&url, &bytes);
                    parse_tilejson_template(&bytes)
                        .ok_or_else(|| "no vector tile template in TileJSON".to_owned())
                }
                Err(err) => Err(err.to_string()),
            };
            queue
                .borrow_mut()
                .push(WaterEvent::TileJson { generation, result });
        });
    }
}

/// Fetch `url` and decode it away from the frame. `decode` gets `None` when the fetch fails.
pub(super) fn spawn_fetch(
    runtime: &SharedMapRuntime,
    channel: &EventChannel,
    loader: SharedLoader,
    url: String,
    decode: impl Fn(Option<Vec<u8>>) -> WaterEvent + Clone + Send + 'static,
) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let tx = channel.tx.clone();
        runtime.spawn_detached(async move {
            let fetched = loader.fetch(&url).await.ok();
            let failed = decode.clone();
            let event = tokio::task::spawn_blocking(move || decode(fetched))
                .await
                .unwrap_or_else(|_| failed(None));
            let _sent = tx.send(event);
        });
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _unused = runtime;
        let queue = Rc::clone(&channel.queue);
        wasm_bindgen_futures::spawn_local(async move {
            let fetched = loader.fetch(&url).await.ok();
            queue.borrow_mut().push(decode(fetched));
        });
    }
}

fn failed_water_event(generation: u64, x: u32, y: u32) -> WaterEvent {
    WaterEvent::VectorTile {
        generation,
        payload: Box::new(WaterTilePayload {
            x,
            y,
            decoded: None,
            raw_mask: [0; 64],
            failed: true,
            land_cover: None,
        }),
    }
}

pub(super) fn decode_water_event(
    generation: u64,
    x: u32,
    y: u32,
    radius_m: f64,
    bytes: Option<Vec<u8>>,
) -> WaterEvent {
    let Some(raw) = bytes else {
        return failed_water_event(generation, x, y);
    };
    let tile = decode_mvt_water_tile(&raw);
    let r = if radius_m > 0.0 {
        radius_m
    } else {
        earth_radius_m()
    };
    // Reuse the same response for the land cover, including dry tiles.
    let land_cover = LandCover::from_areas(
        &tile.wood,
        [&tile.rock, &tile.ice, &tile.sand, &tile.grass],
        |mask, grid: RasterGrid| {
            for poly in &tile.polygons {
                grid.fill(
                    mask,
                    false,
                    poly.extent,
                    std::iter::once(&poly.exterior).chain(&poly.holes),
                );
            }
        },
    );
    let decoded = (!tile.polygons.is_empty())
        .then(|| build_water_tile_mesh(WATER_TILE_ZOOM, x, y, &tile, r))
        .flatten();
    let raw_mask = decoded.as_ref().map_or([0; 64], |d| d.mask_64);
    WaterEvent::VectorTile {
        generation,
        payload: Box::new(WaterTilePayload {
            x,
            y,
            decoded,
            raw_mask,
            failed: false,
            land_cover,
        }),
    }
}
