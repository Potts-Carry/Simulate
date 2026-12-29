use great_circle::LatLon;

use super::*;
use crate::tile_archive::write_directory;

const NEWARK: LatLon = LatLon::new(40.6925, -74.1687);

/// A published archive of the zooms `zooms` with every tile of `reach`, and what it holds.
fn publish(reach: &Reach, zooms: (u8, u8), mark: u8) -> (Vec<u8>, BTreeMap<u64, Vec<u8>>) {
    let mut tiles = BTreeMap::new();
    for_each_tile(reach, zooms.1, &mut |zoom, tile_id| {
        if zoom >= zooms.0 {
            let length = 900 + (tile_id % 700) as usize;
            let mut body = vec![mark; length];
            body[..8].copy_from_slice(&tile_id.to_le_bytes());
            tiles.insert(tile_id, body);
        }
    });
    let mut entries = Vec::new();
    let mut data: Vec<u8> = Vec::new();
    for (tile_id, body) in &tiles {
        entries.push(DirEntry {
            tile_id: *tile_id,
            offset: data.len() as u64,
            length: body.len() as u32,
            run_length: 1,
        });
        data.extend(body);
    }
    let kind = PmTilesHeader {
        tile_type: 4,
        tile_compression: 1,
        ..parse_pmtiles_header(&archive_start(&EMPTY, &[], zooms, 0)).unwrap()
    };
    let mut archive = archive_start(&kind, &entries, zooms, data.len() as u64);
    archive.extend(data);
    (archive, tiles)
}

const EMPTY: PmTilesHeader = PmTilesHeader {
    root_dir_offset: 0,
    root_dir_bytes: 0,
    metadata_offset: 0,
    metadata_bytes: 0,
    leaf_dirs_offset: 0,
    leaf_dirs_bytes: 0,
    tile_data_offset: 0,
    tile_data_bytes: 0,
    internal_compression: 1,
    tile_compression: 1,
    tile_type: 4,
    min_zoom: 0,
    max_zoom: 0,
    addressed_tiles_count: 0,
    bounds_deg: [0.0; 4],
};

fn index(archive: &[u8]) -> ArchiveIndex {
    read_index(archive).unwrap()
}

fn read_index(archive: &[u8]) -> Result<ArchiveIndex, FlightDeckError> {
    let [root, leaves] = ArchiveIndex::parts(archive)?.map(|(offset, length)| {
        let from = offset as usize;
        archive
            .get(from..from + length as usize)
            .unwrap_or_default()
    });
    ArchiveIndex::read(&archive[..127], root, leaves)
}

fn carry_out(cut: &TerrainCut, published: &[&[u8]]) -> Vec<u8> {
    let mut archive = cut.start.clone();
    for read in &cut.reads {
        let from = read.offset as usize;
        archive.extend(&published[read.source][from..from + read.length as usize]);
    }
    archive
}

fn tile(archive: &[u8], tile_id: u64) -> Option<Vec<u8>> {
    let index = index(archive);
    let entry = index.find(tile_id)?;
    let from = (index.header.tile_data_offset + entry.offset) as usize;
    Some(archive[from..from + entry.length as usize].to_vec())
}

#[test]
fn a_cut_holds_exactly_the_tiles_of_the_area_as_they_were_published() {
    let (region, tiles) = publish(&Reach::around(NEWARK, 400.0), (6, 9), 7);
    let area = Reach::around(NEWARK, 60.0);
    let cut = cut_terrain(&area, &[index(&region)], &[]).unwrap();
    let archive = carry_out(&cut, &[&region]);
    assert_eq!(archive.len() as u64, cut.start.len() as u64 + cut.bytes);
    let mut inside = 0;
    for_each_tile(&area, 9, &mut |zoom, tile_id| {
        if zoom >= 6 {
            inside += 1;
            assert_eq!(tile(&archive, tile_id).as_ref(), tiles.get(&tile_id));
        }
    });
    assert_eq!(cut.tiles, inside);
    assert!(cut.tiles < tiles.len() / 4 && cut.reads.len() < cut.tiles);
}

#[test]
fn tiles_of_two_archives_come_from_the_first_that_has_them() {
    let area = Reach::around(NEWARK, 60.0);
    let (world, world_tiles) = publish(&Reach::around(NEWARK, 900.0), (0, 5), 1);
    let (region, region_tiles) = publish(&Reach::around(NEWARK, 400.0), (5, 8), 2);
    let cut = cut_terrain(&area, &[index(&region), index(&world)], &[]).unwrap();
    let archive = carry_out(&cut, &[&region, &world]);
    for_each_tile(&area, 8, &mut |_, tile_id| {
        let published = region_tiles.get(&tile_id).or(world_tiles.get(&tile_id));
        assert_eq!(tile(&archive, tile_id).as_ref(), published);
    });
}

#[test]
fn what_is_here_already_is_not_read_again() {
    let (region, _) = publish(&Reach::around(NEWARK, 400.0), (6, 9), 7);
    let near = Reach::around(NEWARK, 60.0);
    let held = carry_out(
        &cut_terrain(&near, &[index(&region)], &[]).unwrap(),
        &[&region],
    );
    let again = cut_terrain(&near, &[index(&region)], &[index(&held)]).unwrap();
    assert_eq!((again.reads.len(), again.tiles, again.bytes), (0, 0, 0));
    let wide = Reach::around(NEWARK, 120.0);
    let all = cut_terrain(&wide, &[index(&region)], &[]).unwrap();
    let rest = cut_terrain(&wide, &[index(&region)], &[index(&held)]).unwrap();
    let near_tiles = index(&held).entries.len();
    assert_eq!(rest.tiles, all.tiles - near_tiles);
}

#[test]
fn no_single_read_is_large_and_gaps_are_not_bridged_far() {
    let (region, _) = publish(&Reach::around(NEWARK, 1_500.0), (6, 11), 7);
    let cut = cut_terrain(&Reach::around(NEWARK, 1_400.0), &[index(&region)], &[]).unwrap();
    assert!(cut.bytes > 2 * LARGEST_READ_BYTES);
    assert!(
        cut.reads
            .iter()
            .all(|read| read.length <= LARGEST_READ_BYTES)
    );
    let entries: u64 = cut.reads.iter().map(|read| read.length).sum();
    assert_eq!(entries, cut.bytes);
}

#[test]
fn nothing_published_there_makes_no_archive() {
    let (region, _) = publish(&Reach::around(NEWARK, 100.0), (6, 9), 7);
    let lisbon = Reach::around(LatLon::new(38.77, -9.13), 50.0);
    let cut = cut_terrain(&lisbon, &[index(&region)], &[]).unwrap();
    assert_eq!((cut.tiles, cut.reads.len()), (0, 0));
    assert_eq!(
        cut_terrain(&lisbon, &[], &[]).unwrap(),
        TerrainCut::default()
    );
}

#[test]
fn a_broken_index_is_refused() {
    let (region, _) = publish(&Reach::around(NEWARK, 100.0), (6, 9), 7);
    let [(from, length), _] = ArchiveIndex::parts(&region).unwrap();
    let root = &region[from as usize..(from + length) as usize];
    assert!(ArchiveIndex::read(&region[..127], &root[..root.len() - 1], &[]).is_err());
    assert!(ArchiveIndex::parts(b"<html>404</html>").is_err());
    let mut other_kind = region.clone();
    other_kind[99] = 2;
    let kinds = [index(&region), index(&other_kind)];
    assert!(cut_terrain(&Reach::around(NEWARK, 50.0), &kinds, &[]).is_err());
}

#[test]
fn the_index_of_a_large_archive_is_found_behind_its_tiles() {
    let area = Reach::around(NEWARK, 60.0);
    let (region, tiles) = publish(&Reach::around(NEWARK, 200.0), (6, 9), 7);
    let small = index(&region);
    // The same tiles, with the directory in two leaves at the end as large archives have it.
    let (near, far) = small.entries.split_at(small.entries.len() / 2);
    let leaves = [write_directory(near), write_directory(far)];
    let mut at = 0;
    let root: Vec<DirEntry> = leaves
        .iter()
        .zip([near, far])
        .map(|(leaf, entries)| {
            let offset = at;
            at += leaf.len() as u64;
            DirEntry {
                tile_id: entries[0].tile_id,
                offset,
                length: leaf.len() as u32,
                run_length: 0,
            }
        })
        .collect();
    let data = &region[small.header.tile_data_offset as usize..];
    let mut large = archive_start(&small.header, &root, (6, 9), data.len() as u64);
    large.extend(data);
    let leaves_at = large.len() as u64;
    large[40..48].copy_from_slice(&leaves_at.to_le_bytes());
    large[48..56].copy_from_slice(&at.to_le_bytes());
    large.extend(leaves.concat());
    let cut = cut_terrain(&area, &[index(&large)], &[]).unwrap();
    let archive = carry_out(&cut, &[&large]);
    for_each_tile(&area, 9, &mut |_, tile_id| {
        assert_eq!(tile(&archive, tile_id).as_ref(), tiles.get(&tile_id));
    });
}
