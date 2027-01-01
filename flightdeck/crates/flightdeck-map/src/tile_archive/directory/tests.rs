use super::*;

#[test]
fn a_count_that_cannot_be_is_refused_before_room_is_made() {
    let mut huge = vec![0xff; 8];
    huge.push(0x7f);
    assert!(parse_directory(&huge).is_err());
    assert!(parse_directory(&[2, 1, 1, 1, 1]).is_err());
    assert_eq!(parse_directory(&[0]).unwrap().len(), 0);
}

#[test]
fn an_entry_without_an_offset_follows_the_one_before() {
    // Two tiles of 5 and 7 bytes: the numbers, the runs, the lengths, the offsets.
    let entries = parse_directory(&[2, 4, 1, 1, 1, 5, 7, 11, 0]).unwrap();
    let places: Vec<_> = entries
        .iter()
        .map(|entry| (entry.tile_id, entry.offset, entry.length))
        .collect();
    assert_eq!(places, [(4, 10, 5), (5, 15, 7)]);
}
