//! Decode the frequency-sorted radio snapshot once. A channel then costs
//! two binary searches and visits only its co-channel transmitters.

use super::{Antenna, Facility, Glide, Station};
use sim_geo::{Geodetic, LocalFrame, geodetic_to_ecef};
use std::io::Read;
use std::sync::OnceLock;

use flate2::read::ZlibDecoder;

const DATA_ZLIB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/radios.bin.zlib"));
const BYTES: usize = 42;

fn raw_data() -> &'static [u8] {
    static RAW: OnceLock<Vec<u8>> = OnceLock::new();
    RAW.get_or_init(|| {
        let mut decoder = ZlibDecoder::new(DATA_ZLIB);
        let mut out = Vec::with_capacity(DATA_ZLIB.len().saturating_mul(2));
        if decoder.read_to_end(&mut out).is_err() {
            out.clear();
        }
        out
    })
    .as_slice()
}

fn read<const N: usize>(input: &mut &[u8]) -> Option<[u8; N]> {
    let (bytes, tail) = input.split_first_chunk::<N>()?;
    *input = tail;
    Some(*bytes)
}

fn scalar(input: &mut &[u8]) -> Option<f64> {
    Some(f64::from(f32::from_le_bytes(read(input)?)))
}

fn site(data: &mut &[u8]) -> Option<Antenna> {
    let lat = f64::from(i32::from_le_bytes(read(data)?)) * 1e-7;
    let lon = f64::from(i32::from_le_bytes(read(data)?)) * 1e-7;
    let position = Geodetic::from_degrees(lat, lon, 0.0);
    Some(Antenna {
        origin: geodetic_to_ecef(&position),
        local: LocalFrame::at(&position),
        elevation_m: scalar(data)?,
    })
}

fn decode(mut row: &[u8]) -> Option<Station> {
    let ident = read(&mut row)?;
    let [channel, kind] = read(&mut row)?;
    let site_loc = site(&mut row)?;
    let variation = scalar(&mut row)?;
    let inbound = scalar(&mut row)?;
    let facility = if kind == b'I' {
        let antenna = site(&mut row)?;
        let angle = scalar(&mut row)?;
        Facility::Localizer {
            course_deg: inbound,
            glide: (angle > 0.).then_some(Glide {
                antenna,
                angle_deg: angle,
            }),
        }
    } else {
        Facility::Vor(kind)
    };
    Some(Station {
        ident,
        khz: 108_000 + u32::from(channel) * 50,
        site: site_loc,
        variation_deg: variation,
        facility,
    })
}

pub(super) fn stations() -> &'static [Station] {
    static STATIONS: OnceLock<Vec<Station>> = OnceLock::new();
    STATIONS.get_or_init(|| {
        raw_data()
            .as_chunks::<BYTES>()
            .0
            .iter()
            .filter_map(|row| decode(row))
            .collect()
    })
}

pub(super) fn tuned(khz: u32) -> &'static [Station] {
    let all = stations();
    let first = all.partition_point(|s| s.khz < khz);
    let past = all.partition_point(|s| s.khz <= khz);
    all.get(first..past).unwrap_or_default()
}

#[test]
fn entire_snapshot_decodes_and_is_sorted() {
    let all = stations();
    assert_eq!(all.len(), 4936);
    assert_eq!(raw_data().len(), all.len() * BYTES);
    assert!(all.is_sorted_by_key(|s| s.khz));
    assert!(all.iter().all(|s| (108_000..118_000).contains(&s.khz)
        && s.site.origin.is_finite()
        && s.variation_deg.abs() < 180.));
}
