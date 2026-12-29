//! Writing the header and the directory of a new archive.

use super::{DirEntry, PmTilesHeader};

/// Bytes of the header at the start of every archive.
pub(crate) const HEADER_BYTES: u64 = 127;

/// Header and directory of an archive of `tile_bytes` bytes of tiles that follow at once. The
/// tiles are of the same kind as those of the archive with the header `kind`. The directory is
/// not packed, so that its length does not depend on a library.
pub(crate) fn archive_start(
    kind: &PmTilesHeader,
    entries: &[DirEntry],
    zooms: (u8, u8),
    tile_bytes: u64,
) -> Vec<u8> {
    let directory = write_directory(entries);
    let length = directory.len() as u64;
    let tiles_at = HEADER_BYTES.saturating_add(length);
    let count = entries.len() as u64;
    let mut start = b"PMTiles\x03".to_vec();
    for number in [
        HEADER_BYTES,
        length,
        tiles_at,
        0,
        tiles_at,
        0,
        tiles_at,
        tile_bytes,
        count,
        count,
        count,
    ] {
        start.extend(number.to_le_bytes());
    }
    // The tiles are not promised to lie in the order of their numbers.
    start.extend([
        0,
        1,
        kind.tile_compression,
        kind.tile_type,
        zooms.0,
        zooms.1,
    ]);
    for degrees in [-180.0_f64, -85.0, 180.0, 85.0] {
        start.extend(((degrees * 1e7) as i32).to_le_bytes());
    }
    start.push(zooms.0);
    start.extend([0; 8]);
    start.extend(directory);
    start
}

/// One directory, not packed, of `entries` in the order of their numbers.
pub(crate) fn write_directory(entries: &[DirEntry]) -> Vec<u8> {
    let mut out = Vec::new();
    write_varint(&mut out, entries.len() as u64);
    let mut before = 0;
    for entry in entries {
        write_varint(&mut out, entry.tile_id.saturating_sub(before));
        before = entry.tile_id;
    }
    for entry in entries {
        write_varint(&mut out, u64::from(entry.run_length));
    }
    for entry in entries {
        write_varint(&mut out, u64::from(entry.length));
    }
    for entry in entries {
        write_varint(&mut out, entry.offset.saturating_add(1));
    }
    out
}

fn write_varint(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push((value & 0x7f) as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}
