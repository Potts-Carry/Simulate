//! TWGO is a file, not independently publishable record prefixes.
use flightdeck_link::fisb::dlac::encode_dlac_text;
use flightdeck_link::fisb::twgo::{TwgoDecodedItem, decode_twgo_product};

#[test]
fn record_header_and_status_only_withdrawal() {
    let mut t = vec![0x21, 16, 0, 0, 0, 0, 0, 8, 1, 12, 52];
    t.extend(encode_dlac_text("TEST"));
    assert!(matches!(decode_twgo_product(8,&t).as_slice(),
        [TwgoDecodedItem::Text { report_id,text,.. }] if report_id=="fisb-8-06-67" && text=="TEST"));
    let cancel = [0x81, 16, 0, 0, 0, 0, 2, 64, 67, 12, 0, 0, 0, 0, 13];
    assert!(matches!(decode_twgo_product(8,&cancel).as_slice(),
        [TwgoDecodedItem::Graphical(g)] if g.cancelled && g.advisory_id=="fisb-8-06-67"));
}

fn polygon() -> Vec<u8> {
    let mut file = vec![0x81, 16, 0, 0, 0, 0, 8, 192, 77, 10, 0, 0, 0, 0, 15, 3, 3];
    for v in [50_u64, (61 << 29) | 50, (72 << 10) | 50, 50] {
        file.extend(v.to_be_bytes().into_iter().skip(2));
    }
    file
}
#[test]
fn never_publish_a_truncated_file_prefix() {
    let mut file = polygon();
    assert_eq!(decode_twgo_product(8, &file).len(), 1);
    if let Some(count) = file.get_mut(1) {
        *count = 32;
    }
    assert!(decode_twgo_product(8, &file).is_empty());
}
#[test]
fn unknown_and_degenerate_graphics_are_not_complete() {
    let mut file = polygon();
    if let Some(coords) = file.get_mut(17..) {
        coords.fill(0);
    }
    assert!(decode_twgo_product(8, &file).is_empty());
}

#[test]
fn invented_per_record_layout_is_rejected() {
    let mut file = vec![0, 26, 0, 0, 0, 1, 0, 8, 32, 0, 1, 0, 0, 0];
    file.extend(encode_dlac_text("TEST"));
    assert!(decode_twgo_product(8, &file).is_empty());
}
