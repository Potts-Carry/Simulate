//! Taking the tiles of an area out of published tile archives, without fetching the archives.
//!
//! A region of the world is one archive of a gigabyte or more, and the corridor of a flight needs
//! a few hundred of its tiles. An archive has an index of where each tile lies, so the app reads
//! the indexes, asks for the bytes of the wanted tiles alone, and puts them behind each
//! other into an archive of its own. This module does the arithmetic; the app does the reading.

use std::collections::BTreeMap;

use flightdeck_ownship::error::FlightDeckError;
use serde::Serialize;

use super::reach::{AreaBox, Reach};
use crate::tile_archive::{
    self, DirEntry, PmTilesHeader, archive_start, binary_search_dir, maybe_gunzip, parse_directory,
    parse_pmtiles_header, pm_err, zxy_to_tile_id,
};

/// Unwanted bytes read along between two wanted tiles rather than asking a second time.
const JOIN_OVER_BYTES: u64 = 65_536;

/// Largest single request, so that one that breaks off costs little.
const LARGEST_READ_BYTES: u64 = 8 * 1_048_576;

/// Where the tiles of an archive lie.
#[derive(Clone, Debug)]
pub struct ArchiveIndex {
    header: PmTilesHeader,
    entries: Vec<DirEntry>,
}

impl ArchiveIndex {
    /// Bytes of the header at the start of every archive.
    pub const HEADER_BYTES: u64 = tile_archive::HEADER_BYTES;

    /// The two parts of an archive that hold its index, each as first byte and number of bytes,
    /// from its [header](Self::HEADER_BYTES). The second is empty for a small archive.
    ///
    /// # Errors
    ///
    /// Returns an error when `header` is not that of a tile archive.
    pub fn parts(header: &[u8]) -> Result<[(u64, u64); 2], FlightDeckError> {
        let header = parse_pmtiles_header(header)?;
        Ok([
            (header.root_dir_offset, header.root_dir_bytes),
            (header.leaf_dirs_offset, header.leaf_dirs_bytes),
        ])
    }

    /// Reads the index from the header and the two [parts](Self::parts) of an archive.
    ///
    /// # Errors
    ///
    /// Returns an error when one of them is cut short or is no index.
    pub fn read(header: &[u8], root: &[u8], leaves: &[u8]) -> Result<Self, FlightDeckError> {
        let header = parse_pmtiles_header(header)?;
        let directory =
            |raw: &[u8]| parse_directory(&maybe_gunzip(raw, header.internal_compression)?);
        let mut entries = Vec::new();
        for entry in directory(root)? {
            if entry.run_length > 0 {
                entries.push(entry);
                continue;
            }
            let from = usize::try_from(entry.offset).ok();
            let to = entry.offset.checked_add(u64::from(entry.length));
            let leaf = from
                .zip(to.and_then(|to| usize::try_from(to).ok()))
                .and_then(|(from, to)| leaves.get(from..to))
                .ok_or_else(|| pm_err("the index is cut short"))
                .and_then(directory)?;
            // A directory below a leaf is allowed by the format; no publisher here writes one.
            if leaf.iter().any(|entry| entry.run_length == 0) {
                return Err(pm_err("the index has a third level"));
            }
            entries.extend(leaf);
        }
        Ok(Self { header, entries })
    }

    fn find(&self, tile_id: u64) -> Option<DirEntry> {
        binary_search_dir(&self.entries, tile_id).filter(|entry| entry.length > 0)
    }
}

/// Bytes to read from one of the published archives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveRead {
    /// Place of the archive in the list that was given.
    pub source: usize,
    /// First byte, from the start of the archive.
    pub offset: u64,
    /// Number of bytes.
    pub length: u64,
}

/// How to make an archive of the tiles of an area: the [start](Self::start), followed by what
/// each of the [reads](Self::reads) gives, in their order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerrainCut {
    /// Header and index of the new archive.
    pub start: Vec<u8>,
    /// What to read from the published archives; empty when every tile is here already.
    pub reads: Vec<ArchiveRead>,
    /// Number of tiles in the new archive.
    pub tiles: usize,
    /// Number of bytes to read.
    pub bytes: u64,
}

/// Plans the archive of the tiles that `reach` covers, out of `published`. Tiles that one of the
/// archives in `held` has are left out, and of two published archives with a tile the first gives
/// it. The published archives have to hold tiles of one kind.
///
/// # Errors
///
/// Returns an error when the archives hold different kinds of tiles.
pub fn cut_terrain(
    reach: &Reach,
    published: &[ArchiveIndex],
    held: &[ArchiveIndex],
) -> Result<TerrainCut, FlightDeckError> {
    let Some(first) = published.first() else {
        return Ok(TerrainCut::default());
    };
    let kind = |index: &ArchiveIndex| (index.header.tile_type, index.header.tile_compression);
    if published.iter().any(|index| kind(index) != kind(first)) {
        return Err(pm_err("the archives hold different kinds of tiles"));
    }
    let zooms = published
        .iter()
        .map(|index| (index.header.min_zoom, index.header.max_zoom))
        .fold((u8::MAX, 0), |all, own| {
            (all.0.min(own.0), all.1.max(own.1))
        });
    let mut wanted = BTreeMap::new();
    for_each_tile(reach, zooms.1, &mut |zoom, tile_id| {
        if zoom < zooms.0 || held.iter().any(|index| index.find(tile_id).is_some()) {
            return;
        }
        let found = published
            .iter()
            .enumerate()
            .find_map(|(source, index)| Some((source, index.find(tile_id)?)));
        if let Some(found) = found {
            wanted.insert(tile_id, found);
        }
    });
    Ok(lay_out(published, &wanted, zooms))
}

/// Calls `visit` with the zoom and the number of every tile that `reach` covers.
fn for_each_tile(reach: &Reach, max_zoom: u8, visit: &mut impl FnMut(u8, u64)) {
    let mut open = vec![(0_u8, 0_u32, 0_u32)];
    while let Some((zoom, x, y)) = open.pop() {
        if !reach.touches(&tile_box(zoom, x, y)) {
            continue;
        }
        visit(zoom, zxy_to_tile_id(zoom, x, y));
        if zoom < max_zoom {
            for (east, south) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                open.push((zoom.saturating_add(1), x * 2 + east, y * 2 + south));
            }
        }
    }
}

/// The ground a tile of the web map covers.
fn tile_box(zoom: u8, x: u32, y: u32) -> AreaBox {
    let side = f64::from(1_u32 << zoom.min(24));
    let lon = |x: u32| f64::from(x) / side * 360.0 - 180.0;
    let lat = |y: u32| {
        let north = core::f64::consts::PI * (1.0 - 2.0 * f64::from(y) / side);
        libm::atan(libm::sinh(north)).to_degrees()
    };
    AreaBox {
        west: lon(x),
        south: lat(y.saturating_add(1)),
        east: lon(x.saturating_add(1)),
        north: lat(y),
    }
}

/// The wanted tiles by number, each with the archive that gives it.
type Wanted = BTreeMap<u64, (usize, DirEntry)>;

/// Says where each tile lies once the answers of the reads stand behind each other.
fn lay_out(published: &[ArchiveIndex], wanted: &Wanted, zooms: (u8, u8)) -> TerrainCut {
    let reads = order_reads(published, wanted);
    // Where each read starts in the new archive, by source and first byte.
    let mut placed = BTreeMap::new();
    let mut bytes = 0_u64;
    for read in &reads {
        placed.insert((read.source, read.offset), bytes);
        bytes = bytes.saturating_add(read.length);
    }
    let entries: Vec<DirEntry> = wanted
        .iter()
        .filter_map(|(tile_id, (source, entry))| {
            let (from, _) = span(published, *source, entry)?;
            let ((_, read_from), new_from) = placed.range(..=(*source, from)).next_back()?;
            Some(DirEntry {
                tile_id: *tile_id,
                offset: new_from.saturating_add(from.saturating_sub(*read_from)),
                length: entry.length,
                run_length: 1,
            })
        })
        .collect();
    let start = published
        .first()
        .map(|index| archive_start(&index.header, &entries, zooms, bytes))
        .unwrap_or_default();
    TerrainCut {
        start,
        reads,
        tiles: entries.len(),
        bytes,
    }
}

/// The reads that bring the wanted tiles, by archive and place in it. Tiles that lie close to
/// each other come in one read.
fn order_reads(published: &[ArchiveIndex], wanted: &Wanted) -> Vec<ArchiveRead> {
    let mut spans: Vec<(usize, u64, u64)> = wanted
        .values()
        .filter_map(|(source, entry)| {
            let (from, to) = span(published, *source, entry)?;
            Some((*source, from, to))
        })
        .collect();
    spans.sort_unstable();
    let mut reads: Vec<ArchiveRead> = Vec::new();
    for (source, from, to) in spans {
        if let Some(last) = reads.last_mut().filter(|last| last.source == source) {
            let end = last.offset.saturating_add(last.length);
            let joined = to.saturating_sub(last.offset);
            if to <= end {
                continue;
            }
            if from <= end.saturating_add(JOIN_OVER_BYTES) && joined <= LARGEST_READ_BYTES {
                last.length = joined;
                continue;
            }
        }
        reads.push(ArchiveRead {
            source,
            offset: from,
            length: to.saturating_sub(from),
        });
    }
    reads
}

/// First byte of a tile in its archive, and the first one behind it.
fn span(published: &[ArchiveIndex], source: usize, entry: &DirEntry) -> Option<(u64, u64)> {
    let tiles_at = published.get(source)?.header.tile_data_offset;
    let from = tiles_at.checked_add(entry.offset)?;
    Some((from, from.checked_add(u64::from(entry.length))?))
}

#[cfg(test)]
mod tests;
