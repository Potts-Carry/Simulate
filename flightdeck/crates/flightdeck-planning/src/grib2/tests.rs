use super::*;

const GFS: &[u8] = include_bytes!("../../fixtures/gfs_0p25_2026122300_f012_nyc.grib2");

#[test]
fn a_real_gfs_subset_decodes_with_its_published_geometry_and_times() {
    let fields = decode(GFS).unwrap();
    assert_eq!(fields.len(), 42);
    let first = &fields[0];
    assert_eq!((first.grid.columns, first.grid.rows), (17, 13));
    assert_eq!(first.grid.first_lon_deg, 284.0);
    assert!((first.grid.lat_step_deg.abs() - 0.25).abs() < 1e-9);
    // Cycle 2026-12-23 00Z, forecast hour 12.
    assert_eq!(first.reference_unix, 1_797_984_000);
    assert_eq!(first.valid_unix, 1_797_984_000 + 12 * 3_600);
    assert!(fields.iter().all(|f| f.values.len() == 17 * 13));
}

#[test]
fn every_decoded_value_is_physical() {
    for field in decode(GFS).unwrap() {
        let range = match (field.category, field.number) {
            (0, 0) => 180.0..330.0,
            (1, 1) => 0.0..101.0,
            (2, _) => -120.0..120.0,
            (3, 5) => -500.0..13_000.0,
            other => panic!("unexpected parameter {other:?}"),
        };
        for value in &field.values {
            assert!(range.contains(value), "{:?} {value}", field.surface);
        }
    }
}

#[test]
fn damaged_input_is_an_error_at_every_length() {
    for cut in [1, 15, 40, 200, GFS.len() - 1] {
        assert!(decode(&GFS[..cut]).is_err(), "cut at {cut}");
    }
    assert_eq!(
        decode(b"<!doctype html><title>not here</title>"),
        Err(Grib2Error::NotGrib { offset: 0 })
    );
}

#[test]
fn an_unsupported_packing_is_named() {
    let mut bytes = GFS.to_vec();
    let section5 = find_section(&bytes, 5);
    bytes[section5 + 9..section5 + 11].copy_from_slice(&3_u16.to_be_bytes());
    assert_eq!(
        decode(&bytes),
        Err(Grib2Error::UnsupportedTemplate {
            section: "packing",
            template: 3
        })
    );
}

#[test]
fn negative_scale_factors_are_sign_and_magnitude() {
    let reader = Reader::new(&[0x80, 0x03, 0x00, 0x03, 0x82]);
    assert_eq!(reader.i16(0), Ok(-3));
    assert_eq!(reader.i16(2), Ok(3));
    assert_eq!(reader.i8(4), Ok(-2));
}

#[test]
fn bit_unpacking_crosses_byte_boundaries() {
    // 9-bit values 1, 256, 511 packed without padding.
    let packed = [0b0000_0000, 0b1100_0000, 0b0011_1111, 0b1110_0000];
    let values = unpack_bits(&packed, 9, 3, |raw| raw as f32).unwrap();
    assert_eq!(values, vec![1.0, 256.0, 511.0]);
    assert!(unpack_bits(&packed, 9, 4, |raw| raw as f32).is_err());
}

fn find_section(bytes: &[u8], wanted: u8) -> usize {
    let mut at = 16;
    loop {
        if bytes[at + 4] == wanted {
            return at;
        }
        let length = u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
        at += length as usize;
    }
}
