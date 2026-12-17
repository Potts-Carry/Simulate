use super::decode_mvt_airspace_tile;
use flightbag_core::AirspaceVolume;

fn decode_sector(tags: &[u8]) -> AirspaceVolume {
    // One triangular MVT feature. Each tag pair indexes the key and value tables separately.
    let mut layer = b"\x78\x02\x0a\x08airspace".to_vec();
    layer.extend(b"\x1a\x0flower_exclusive\x1a\x0fupper_exclusive");
    layer.extend(b"\x1a\x0fsector_upper_ft\x1a\x0fdisplay_upper_m");
    // Value table: false, true, 7,000 ft, 3,048 m. All field lengths fit one byte.
    layer.extend([0x22, 2, 0x38, 0, 0x22, 2, 0x38, 1]);
    layer.extend([0x22, 3, 0x20, 0xd8, 0x36, 0x22, 3, 0x20, 0xe8, 0x17]);
    let mut feature = vec![0x12, tags.len() as u8];
    feature.extend_from_slice(tags);
    feature.extend([0x18, 3, 0x22, 9, 9, 0, 0, 18, 20, 0, 0, 20, 15]);
    layer.extend([0x12, feature.len() as u8]);
    layer.extend(feature);
    let mut tile = vec![0x1a, layer.len() as u8];
    tile.extend(layer);

    let mut volumes = decode_mvt_airspace_tile(&tile, 0, 0, 0).unwrap();
    assert_eq!(volumes.len(), 1);
    volumes.pop().unwrap()
}

#[test]
fn airspace_tiles_preserve_independent_exclusive_limits() {
    for (tags, lower, upper) in [
        (&[][..], false, false),
        (&[0, 1, 1, 0], true, false),
        (&[1, 1, 0, 0], false, true),
        (&[0, 1, 1, 1], true, true),
    ] {
        let volume = decode_sector(tags);
        assert_eq!(volume.lower.exclusive, lower);
        assert_eq!(volume.upper.exclusive, upper);
    }
}

#[test]
fn sector_ceiling_applies_when_no_display_height_is_given() {
    assert_eq!(decode_sector(&[]).upper.value_ft, 5_000);
    assert_eq!(decode_sector(&[2, 2]).upper.value_ft, 7_000);
    assert_eq!(decode_sector(&[3, 3, 2, 2]).upper.value_ft, 10_000);
}
