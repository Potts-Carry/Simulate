//! The station lists, decoded once. `data/README.md` describes both files.

use std::collections::BTreeMap;
use std::io::Read;
use std::sync::OnceLock;

use flate2::read::ZlibDecoder;

use crate::beacon::{Dme, Marker, MarkerKind, Ndb};
use crate::ils::{Glide, Localizer};
use crate::station::Site;

#[cfg(test)]
mod tests;

const RADIOS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/radios.bin.zlib"));
const BEACONS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/beacons.bin.zlib"));
const RADIO_BYTES: usize = 42;
const BEACON_BYTES: usize = 29;
const KHZ_PER_CHANNEL: u32 = 50;
/// Half course width of a localizer with none listed, degrees.
const USUAL_HALF_WIDTH_DEG: f64 = 2.0;

/// What a VHF navigation transmitter is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Facility {
    /// A VHF omnidirectional range of an FAA service class.
    Vor(u8),
    Localizer(Localizer),
}

/// One transmitter on a VHF navigation channel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Station {
    pub(crate) site: Site,
    pub(crate) khz: u32,
    pub(crate) ident: [u8; 4],
    /// East-positive angle from true north to the station's own magnetic north, degrees.
    pub(crate) variation_deg: f64,
    pub(crate) facility: Facility,
}

/// Every beacon outside the VHF navigation band, or paired with it.
#[derive(Debug, Default)]
pub(crate) struct Beacons {
    /// Sorted by paired channel.
    pub(crate) dmes: Vec<Dme>,
    /// Sorted by frequency.
    pub(crate) ndbs: Vec<Ndb>,
    pub(crate) markers: Vec<Marker>,
    /// Half course widths, degrees, by channel and identifier.
    widths: BTreeMap<(u32, [u8; 4]), f64>,
}

fn inflate(packed: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(packed.len().saturating_mul(2));
    if ZlibDecoder::new(packed).read_to_end(&mut raw).is_err() {
        raw.clear();
    }
    raw
}

fn take<const N: usize>(row: &mut &[u8]) -> Option<[u8; N]> {
    let (bytes, tail) = row.split_first_chunk::<N>()?;
    *row = tail;
    Some(*bytes)
}

fn number(row: &mut &[u8]) -> Option<f64> {
    Some(f64::from(f32::from_le_bytes(take(row)?)))
}

fn site(row: &mut &[u8]) -> Option<Site> {
    let lat = f64::from(i32::from_le_bytes(take(row)?)) * 1.0e-7;
    let lon = f64::from(i32::from_le_bytes(take(row)?)) * 1.0e-7;
    Some(Site::new(lat, lon, number(row)?))
}

fn station(mut row: &[u8]) -> Option<Station> {
    let ident = take(&mut row)?;
    let [channel, kind] = take(&mut row)?;
    let khz = 108_000 + u32::from(channel) * KHZ_PER_CHANNEL;
    let place = site(&mut row)?;
    let variation_deg = number(&mut row)?;
    let course_deg = number(&mut row)?;
    let facility = if matches!(kind, b'I' | b'B') {
        let glide_site = site(&mut row)?;
        let angle_deg = number(&mut row)?;
        let width_deg = beacons().widths.get(&(khz, ident));
        Facility::Localizer(Localizer {
            magnetic_course_deg: course_deg,
            true_course_rad: (course_deg + variation_deg).to_radians(),
            half_width_rad: width_deg.unwrap_or(&USUAL_HALF_WIDTH_DEG).to_radians(),
            back_course: kind == b'B',
            glide: (angle_deg > 0.0).then_some(Glide {
                site: glide_site,
                angle_rad: angle_deg.to_radians(),
            }),
        })
    } else {
        Facility::Vor(kind)
    };
    Some(Station {
        site: place,
        khz,
        ident,
        variation_deg,
        facility,
    })
}

fn add_beacon(all: &mut Beacons, mut row: &[u8]) -> Option<()> {
    let [kind] = take(&mut row)?;
    let ident = take(&mut row)?;
    let khz = u32::from_le_bytes(take(&mut row)?) / 1_000;
    let site = site(&mut row)?;
    let (first, second) = (number(&mut row)?, number(&mut row)?);
    let marker = match kind {
        b'O' => MarkerKind::Outer,
        b'M' => MarkerKind::Middle,
        b'I' => MarkerKind::Inner,
        _ => {
            match kind {
                b'D' => all.dmes.push(Dme {
                    site,
                    khz,
                    ident,
                    reach_nm: first,
                }),
                b'N' => all.ndbs.push(Ndb {
                    site,
                    khz,
                    ident,
                    reach_nm: first,
                }),
                b'W' => {
                    all.widths.insert((khz, ident), first);
                }
                _ => return None,
            }
            return Some(());
        }
    };
    all.markers.push(Marker {
        site,
        kind: marker,
        true_course_rad: first.to_radians(),
        path_height_m: second,
    });
    Some(())
}

pub(crate) fn beacons() -> &'static Beacons {
    static ALL: OnceLock<Beacons> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all = Beacons::default();
        let raw = inflate(BEACONS);
        for row in raw.as_chunks::<BEACON_BYTES>().0 {
            add_beacon(&mut all, row);
        }
        all
    })
}

/// Every VHF transmitter, sorted by channel.
pub(crate) fn stations() -> &'static [Station] {
    static ALL: OnceLock<Vec<Station>> = OnceLock::new();
    ALL.get_or_init(|| {
        let raw = inflate(RADIOS);
        let rows = raw.as_chunks::<RADIO_BYTES>().0.iter();
        rows.filter_map(|row| station(row)).collect()
    })
}

/// The part of `all`, sorted by `channel`, on one channel.
pub(crate) fn on<T>(all: &[T], khz: u32, channel: impl Fn(&T) -> u32) -> &[T] {
    let first = all.partition_point(|item| channel(item) < khz);
    let past = all.partition_point(|item| channel(item) <= khz);
    all.get(first..past).unwrap_or_default()
}

/// The VHF transmitters on `khz`.
pub(crate) fn tuned(khz: u32) -> &'static [Station] {
    on(stations(), khz, |station| station.khz)
}
