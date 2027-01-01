//! The directories of an archive, and the numbers they know the tiles by.

use std::io::Read;

use flate2::read::GzDecoder;
use flightdeck_ownship::error::FlightDeckError;

use super::{pm_err, read_varint};

/// One line of a directory: a tile, or a run of numbers with one tile, or for a run of zero
/// another directory.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DirEntry {
    pub(crate) tile_id: u64,
    pub(crate) offset: u64,
    pub(crate) length: u32,
    pub(crate) run_length: u32,
}

pub(crate) fn binary_search_dir(entries: &[DirEntry], tile_id: u64) -> Option<DirEntry> {
    if entries.is_empty() {
        return None;
    }
    let idx = entries.partition_point(|e| e.tile_id <= tile_id);
    let cand = entries.get(idx.checked_sub(1)?)?;
    if cand.run_length == 0 {
        return Some(*cand);
    }
    let end_id = cand.tile_id.saturating_add(u64::from(cand.run_length));
    if tile_id < end_id { Some(*cand) } else { None }
}

pub(crate) fn parse_directory(bytes: &[u8]) -> Result<Vec<DirEntry>, FlightDeckError> {
    let mut c = 0_usize;
    let count = usize::try_from(read_varint(bytes, &mut c)?).unwrap_or(0);
    // Every entry takes four numbers of at least one byte; a count beyond that is no directory,
    // and room for it must not be asked for.
    if count > bytes.len() / 4 {
        return Err(pm_err(format!(
            "a directory of {count} entries in {} bytes",
            bytes.len()
        )));
    }
    let mut tile_ids = Vec::with_capacity(count);
    let mut last_id = 0_u64;
    for _ in 0..count {
        last_id = last_id.saturating_add(read_varint(bytes, &mut c)?);
        tile_ids.push(last_id);
    }
    let mut run_lengths = Vec::with_capacity(count);
    for _ in 0..count {
        run_lengths.push(u32::try_from(read_varint(bytes, &mut c)?).unwrap_or(0));
    }
    let mut lengths = Vec::with_capacity(count);
    for _ in 0..count {
        lengths.push(u32::try_from(read_varint(bytes, &mut c)?).unwrap_or(0));
    }
    let mut entries = Vec::with_capacity(count);
    let mut last_off = 0_u64;
    let mut last_len = 0_u64;
    for i in 0..count {
        let raw_off = read_varint(bytes, &mut c)?;
        let offset = if raw_off == 0 {
            last_off.saturating_add(last_len)
        } else {
            raw_off.saturating_sub(1)
        };
        let length = lengths.get(i).copied().unwrap_or(0);
        let run_length = run_lengths.get(i).copied().unwrap_or(0);
        let tile_id = tile_ids.get(i).copied().unwrap_or(0);
        last_off = offset;
        last_len = u64::from(length);
        entries.push(DirEntry {
            tile_id,
            offset,
            length,
            run_length,
        });
    }
    Ok(entries)
}

pub(crate) fn maybe_gunzip(bytes: &[u8], compression: u8) -> Result<Vec<u8>, FlightDeckError> {
    if compression != 2 {
        return Ok(bytes.to_vec());
    }
    let mut dec = GzDecoder::new(bytes);
    let mut out = Vec::new();
    dec.read_to_end(&mut out)
        .map_err(|e| pm_err(e.to_string()))?;
    Ok(out)
}

pub(crate) fn zxy_to_tile_id(zoom: u8, mut x: u32, mut y: u32) -> u64 {
    let z = u32::from(zoom.min(24));
    let base = ((1_u64 << (2 * z)) - 1) / 3;
    let n = 1_u32 << z;
    let mut d = 0_u64;
    let mut s = n >> 1;
    while s > 0 {
        let rx = u32::from((x & s) > 0);
        let ry = u32::from((y & s) > 0);
        d = d.saturating_add(u64::from(s) * u64::from(s) * u64::from((3 * rx) ^ ry));
        if ry == 0 {
            if rx == 1 {
                x = (n - 1).saturating_sub(x);
                y = (n - 1).saturating_sub(y);
            }
            core::mem::swap(&mut x, &mut y);
        }
        s >>= 1;
    }
    base.saturating_add(d)
}

#[cfg(test)]
mod tests;
