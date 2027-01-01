//! `PMTiles` v3 archives: the header, the directories that say where each tile lies, the
//! numbering of tiles, and the start of a new archive.

mod directory;
mod wire;
mod write;

pub(crate) use directory::{
    DirEntry, binary_search_dir, maybe_gunzip, parse_directory, zxy_to_tile_id,
};
pub(crate) use wire::{
    PmResult, pm_err, read_fixed, read_len_bytes, read_packed_varints, read_varint, skip_field,
};
pub use wire::{PmTilesHeader, parse_pmtiles_header};
#[cfg(test)]
pub(crate) use write::write_directory;
pub(crate) use write::{HEADER_BYTES, archive_start};
