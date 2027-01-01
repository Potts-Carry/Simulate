//! Fetches the tiles with single buildings around the eye, over the connection of the water
//! tiles. Nothing is fetched unless the last frame could have drawn buildings.

use super::transport::{EventChannel, WaterEvent, spawn_fetch};
use crate::{
    ConformalFrameStamp, SharedMapRuntime,
    towns::{RANGE_M, TOWN_ZOOM, Town, TownSet},
    water::mvt,
};
use maplibre::io::resource_loader::SharedLoader;
use std::{cell::Cell, collections::BTreeMap, sync::Arc};

const MAX_TILES: usize = 72;
const MAX_FETCHES: usize = 4;
const RETRY_FRAMES: u64 = 600;

enum Tile {
    Fetching,
    Ready { used: u64 },
    Failed { retry: u64 },
}

/// The buildings that have arrived and the state of each tile.
#[derive(Default)]
pub(crate) struct Towns {
    set: TownSet,
    tiles: BTreeMap<(u32, u32), Tile>,
    wanted: Cell<bool>,
    fetching: usize,
    frame: u64,
}

impl Towns {
    /// The buildings for a frame that can draw them. Without this call the next step fetches
    /// none.
    pub(crate) fn wanted(&self) -> &TownSet {
        self.wanted.set(true);
        &self.set
    }

    pub(super) const fn is_fetching(&self) -> bool {
        self.fetching > 0
    }

    /// Ask for the tiles in range that are missing, the nearest first.
    pub(super) fn step(
        &mut self,
        runtime: &SharedMapRuntime,
        channel: &EventChannel,
        generation: u64,
        template: &str,
        stamp: &ConformalFrameStamp,
    ) {
        self.frame = self.frame.wrapping_add(1);
        if !self.wanted.take() {
            return;
        }
        let Some(loader) = runtime.shared_assets().loader().cloned() else {
            return;
        };
        let anchor = stamp.anchor;
        let radius = stamp.render_body.radius_meters;
        for (_, key) in around(anchor.lat_deg, anchor.lon_deg, radius) {
            match self.tiles.get_mut(&key) {
                Some(Tile::Ready { used }) => {
                    *used = self.frame;
                    continue;
                }
                Some(Tile::Fetching) => continue,
                Some(Tile::Failed { retry }) if self.frame < *retry => continue,
                Some(Tile::Failed { .. }) | None => {}
            }
            if self.fetching < MAX_FETCHES {
                self.fetching = self.fetching.wrapping_add(1);
                self.tiles.insert(key, Tile::Fetching);
                fetch(
                    runtime,
                    channel,
                    loader.clone(),
                    generation,
                    template,
                    key,
                    radius,
                );
            }
        }
        self.evict();
    }

    pub(super) fn arrive(&mut self, key: (u32, u32), result: Result<Option<Box<Town>>, ()>) {
        self.fetching = self.fetching.saturating_sub(1);
        let state = match result {
            Ok(town) => {
                if let Some(town) = town {
                    self.set.insert(key, Arc::from(town));
                }
                Tile::Ready { used: self.frame }
            }
            Err(()) => Tile::Failed {
                retry: self.frame.wrapping_add(RETRY_FRAMES),
            },
        };
        self.tiles.insert(key, state);
    }

    fn evict(&mut self) {
        while self.tiles.len() > MAX_TILES {
            let oldest = self
                .tiles
                .iter()
                .filter_map(|(&key, tile)| match tile {
                    Tile::Ready { used } if *used != self.frame => Some((*used, key)),
                    Tile::Failed { retry } => Some((*retry, key)),
                    _ => None,
                })
                .min();
            let Some((_, key)) = oldest else {
                return;
            };
            self.tiles.remove(&key);
            self.set.remove(&key);
        }
    }
}

fn fetch(
    runtime: &SharedMapRuntime,
    channel: &EventChannel,
    loader: SharedLoader,
    generation: u64,
    template: &str,
    (x, y): (u32, u32),
    radius_m: f64,
) {
    let url = template
        .replace("{z}", &TOWN_ZOOM.to_string())
        .replace("{x}", &x.to_string())
        .replace("{y}", &y.to_string());
    spawn_fetch(runtime, channel, loader, url, move |bytes| {
        WaterEvent::Town {
            generation,
            key: (x, y),
            result: bytes.ok_or(()).map(|bytes| {
                Town::build(&mvt::buildings::decode(&bytes), side_m(y, radius_m)).map(Box::new)
            }),
        }
    });
}

/// Length of the side of a tile in metres.
fn side_m(y: u32, radius_m: f64) -> f64 {
    let world = f64::from(1_u32 << TOWN_ZOOM);
    let mercator = std::f64::consts::PI * (1.0 - 2.0 * (f64::from(y) + 0.5) / world);
    std::f64::consts::TAU * radius_m / world / mercator.cosh()
}

/// Tiles that reach into the range, with the distance of their nearest point, nearest first.
fn around(lat_deg: f64, lon_deg: f64, radius_m: f64) -> Vec<(f64, (u32, u32))> {
    let world = f64::from(1_u32 << TOWN_ZOOM);
    let lat = lat_deg.to_radians();
    let x = (lon_deg / 360.0 + 0.5).rem_euclid(1.0) * world;
    let y = (0.5 - lat.tan().asinh() / std::f64::consts::TAU) * world;
    if !(lat_deg.abs() < 80.0 && x.is_finite() && radius_m > 0.0) {
        return Vec::new();
    }
    let side = side_m(y as u32, radius_m);
    let reach = (RANGE_M / side).ceil() as i64;
    let mut out = Vec::new();
    for ty in y as i64 - reach..=y as i64 + reach {
        for tx in x as i64 - reach..=x as i64 + reach {
            let gap = |start: i64, eye: f64| {
                let start = start as f64;
                (start - eye).max(eye - start - 1.0).max(0.0)
            };
            let distance = gap(tx, x).hypot(gap(ty, y)) * side;
            let (Ok(kx), Ok(ky)) = (
                u32::try_from(tx.rem_euclid(1 << TOWN_ZOOM)),
                u32::try_from(ty),
            ) else {
                continue;
            };
            if distance < RANGE_M && ky < 1 << TOWN_ZOOM {
                out.push((distance, (kx, ky)));
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_in_range_start_with_the_one_below_and_fit_the_budget() {
        for (lat, lon) in [(0.0, 0.0), (46.7, 7.9), (-60.0, 179.999), (79.0, -120.0)] {
            let tiles = around(lat, lon, 6_371_000.0);
            assert_eq!(tiles.first().map(|t| t.0), Some(0.0));
            assert!(
                lat.abs() > 61.0 || tiles.len() < MAX_TILES,
                "{lat} {}",
                tiles.len()
            );
            let keys: std::collections::BTreeSet<_> = tiles.iter().map(|t| t.1).collect();
            assert_eq!(keys.len(), tiles.len());
        }
        assert!(around(85.0, 0.0, 6_371_000.0).is_empty());
    }

    #[test]
    fn a_failed_tile_waits_and_an_empty_one_is_not_asked_again() {
        let mut towns = Towns {
            fetching: 2,
            ..Towns::default()
        };
        towns.arrive((1, 1), Ok(None));
        towns.arrive((2, 2), Err(()));
        assert!(!towns.is_fetching() && towns.set.is_empty());
        assert!(matches!(towns.tiles.get(&(1, 1)), Some(Tile::Ready { .. })));
        assert!(matches!(
            towns.tiles.get(&(2, 2)),
            Some(Tile::Failed {
                retry: RETRY_FRAMES
            })
        ));
    }
}
