//! FAA DO-282B / GDL-90 `0x07` UAT Ground Uplink and FIS-B APDU/product decoder.

pub mod dlac;
mod observations;
mod reception;
pub use observations::Observation;
use observations::Trace;
pub mod twgo;
pub use reception::{Reception, assembled_payload};

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use dlac::{FisBTextReport, decode_product_413_reports};
use twgo::TwgoDecodedItem;

const MAX_INCOMPLETE_FILES: usize = 64;
const MAX_SEGMENTS_PER_FILE: usize = 511;
const MAX_FILE_BYTES: usize = 212_065;

/// FIS-B product time extracted from an APDU header.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FisBProductTime {
    /// Month (`1..=12`) when carried by time format 2.
    pub month: Option<u8>,
    /// Day (`1..=31`) when carried by time format 2.
    pub day: Option<u8>,
    /// UTC hour (`0..=23`).
    pub hour: u8,
    /// UTC minute (`0..=59`).
    pub minute: u8,
    /// UTC second (`0..=59`) when carried by time format 1.
    pub second: Option<u8>,
}

/// Complete FIS-B event decoded from one UAT ground uplink (or completed segmented file).
#[derive(Clone, Debug, PartialEq)]
pub enum FisBDecodedEvent {
    /// Product 413 DLAC text weather reports (`METAR`, `SPECI`, `TAF`, `PIREP`, `WINDS`).
    TextReports {
        /// FIS-B product ID (`413`).
        product_id: u16,
        /// Ground station position `(lat_deg, lon_deg)` if valid.
        station_pos: Option<(f64, f64)>,
        /// Product header timestamp.
        time: FisBProductTime,
        /// Decoded reports.
        reports: Vec<FisBTextReport>,
    },
    /// TWGO weather advisory or aeronautical notice item (`8, 11, 12, 14, 15`).
    Twgo {
        /// FIS-B product ID.
        product_id: u16,
        /// Ground station position `(lat_deg, lon_deg)` if valid.
        station_pos: Option<(f64, f64)>,
        /// Product header timestamp.
        time: FisBProductTime,
        /// Decoded TWGO items.
        items: Vec<TwgoDecodedItem>,
    },
    /// Gridded NEXRAD / radar block product (`63` regional, `64` CONUS) metadata.
    RadarBlock {
        /// FIS-B product ID (`63` or `64`).
        product_id: u16,
        /// Product header timestamp.
        time: FisBProductTime,
        /// Raw payload length in bytes.
        payload_len: usize,
    },
}

#[derive(Clone, Debug)]
struct IncompleteFile {
    file_len: u16,
    time: FisBProductTime,
    segments: BTreeMap<u16, Vec<u8>>,
    total_bytes: usize,
}

/// Stateful UAT ground uplink & FIS-B segment assembler for GDL-90 `0x07` frames.
#[derive(Clone, Debug, Default)]
pub struct FisBUplinkDecoder {
    trace: Trace,
    incomplete: BTreeMap<(u16, u16, u64), IncompleteFile>,
    seen: BTreeMap<u16, Reception>,
    errors: BTreeMap<&'static str, u64>,
    information: BTreeMap<&'static str, u64>,
    utc: i64,
    station: u64,
    completed_products: u64,
    ignored_radar_blocks: u64,
}

impl FisBUplinkDecoder {
    /// Creates an empty [`FisBUplinkDecoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            trace: Trace(None),
            incomplete: BTreeMap::new(),
            seen: BTreeMap::new(),
            errors: BTreeMap::new(),
            information: BTreeMap::new(),
            utc: 0,
            station: 0,
            completed_products: 0,
            ignored_radar_blocks: 0,
        }
    }

    /// Number of complete FIS-B products emitted.
    #[must_use]
    pub const fn completed_products(&self) -> u64 {
        self.completed_products
    }

    /// Number of gridded radar block products (`63` / `64`) observed.
    #[must_use]
    pub const fn ignored_radar_blocks(&self) -> u64 {
        self.ignored_radar_blocks
    }

    /// Consumes a 432-byte UAT ground uplink payload and returns any completed FIS-B events.
    pub fn ingest_uplink(&mut self, uplink_432: &[u8]) -> Vec<FisBDecodedEvent> {
        self.ingest_uplink_at(uplink_432, 0)
    }

    /// Decode one ground uplink and anchor its product timestamps to civil UTC.
    pub fn ingest_uplink_at(&mut self, uplink_432: &[u8], utc: i64) -> Vec<FisBDecodedEvent> {
        self.utc = utc;
        if uplink_432.len() != 432 {
            self.malformed("Invalid uplink length");
            return Vec::new();
        }
        let Some(hdr) = uplink_432.get(..8) else {
            return Vec::new();
        };
        let app_data_valid = (hdr.get(6).copied().unwrap_or(0) & 0x20) != 0;
        if !app_data_valid {
            self.malformed("Application data unavailable");
            return Vec::new();
        }
        self.station = u64::from_be_bytes(hdr.try_into().unwrap_or_default()) >> 17;
        let pos_valid = (hdr.get(5).copied().unwrap_or(0) & 0x01) != 0;
        let station_pos = pos_valid.then(|| decode_station_position(hdr));
        let Some(app_bytes) = uplink_432.get(8..432) else {
            return Vec::new();
        };
        self.decode_information_frames(app_bytes, station_pos)
    }

    fn decode_information_frames(
        &mut self,
        data: &[u8],
        station_pos: Option<(f64, f64)>,
    ) -> Vec<FisBDecodedEvent> {
        let mut out = Vec::new();
        let mut offset = 0_usize;
        while let Some(pair) = data.get(offset..offset.saturating_add(2)) {
            let b0 = pair.first().copied().unwrap_or(0);
            let b1 = pair.get(1).copied().unwrap_or(0);
            let length = (usize::from(b0) << 1) | (usize::from(b1) >> 7);
            let frame_type = b1 & 0x0f;
            if length == 0 && frame_type == 0 {
                break;
            }
            let start = offset.saturating_add(2);
            let end = start.saturating_add(length);
            let Some(payload) = data.get(start..end) else {
                self.malformed("Truncated information frame");
                break;
            };
            offset = end;
            match frame_type {
                0 => (),
                14 | 15 => {
                    self.trace.push(Observation::Information(frame_type));
                    let label = if frame_type == 14 {
                        "Current reports"
                    } else {
                        "Service status"
                    };
                    let n = self.information.entry(label).or_default();
                    *n = n.wrapping_add(1);
                }
                _ => self.malformed("Other information frame"),
            }
            if frame_type == 0
                && let Some(ev) = self.ingest_apdu(payload, station_pos)
            {
                out.push(ev);
            }
        }
        out
    }

    fn ingest_apdu(
        &mut self,
        apdu: &[u8],
        station_pos: Option<(f64, f64)>,
    ) -> Option<FisBDecodedEvent> {
        let prefix = apdu_prefix(apdu);
        if let Some((_, fmt)) = prefix {
            self.trace.push(Observation::TimeFormat(fmt));
        }
        let Some(parsed) = parse_apdu_header(apdu) else {
            self.trace.push(Observation::Rejected(
                prefix.map(|(id, _)| id),
                "Invalid header",
            ));
            self.malformed("Invalid header");
            return None;
        };
        self.trace
            .push(Observation::Header(parsed.product_id, parsed.time));
        self.observe(parsed.product_id, parsed.time);
        let seg_payload = apdu.get(parsed.payload_offset..)?;
        if let Some((file_id, file_len, apdu_num)) = parsed.segmentation {
            let complete = self.assemble_segment(
                parsed.product_id,
                file_id,
                file_len,
                apdu_num,
                parsed.time,
                seg_payload,
            )?;
            self.completed_products = self.completed_products.wrapping_add(1);
            let result =
                self.interpret_product(parsed.product_id, parsed.time, station_pos, &complete);
            self.trace.push(Observation::Assembled(
                parsed.product_id,
                file_len,
                result.is_some(),
            ));
            return result;
        }
        self.completed_products = self.completed_products.wrapping_add(1);
        self.interpret_product(parsed.product_id, parsed.time, station_pos, seg_payload)
    }

    fn assemble_segment(
        &mut self,
        product_id: u16,
        file_id: u16,
        file_len: u16,
        apdu_num: u16,
        time: FisBProductTime,
        payload: &[u8],
    ) -> Option<Vec<u8>> {
        if payload.is_empty()
            || file_len < 2
            || usize::from(file_len) > MAX_SEGMENTS_PER_FILE
            || apdu_num == 0
            || apdu_num > file_len
        {
            self.reject(product_id, "Invalid segment");
            return None;
        }
        let key = (product_id, file_id, self.station);
        if let Some(existing) = self.incomplete.get(&key)
            && (existing.file_len != file_len || existing.time != time)
        {
            self.incomplete.remove(&key);
            self.reject(product_id, "Replaced partial file");
        }
        if !self.incomplete.contains_key(&key) {
            if self.incomplete.len() >= MAX_INCOMPLETE_FILES
                && let Some(oldest_key) = self.incomplete.keys().next().copied()
            {
                self.incomplete.remove(&oldest_key);
                self.reject(oldest_key.0, "Partial file limit");
            }
            self.incomplete.insert(
                key,
                IncompleteFile {
                    file_len,
                    time,
                    segments: BTreeMap::new(),
                    total_bytes: 0,
                },
            );
        }
        let entry = self.incomplete.get_mut(&key)?;
        if let Some(old) = entry.segments.get(&apdu_num) {
            if old != payload {
                self.incomplete.remove(&key);
                self.reject(product_id, "Conflicting segment");
            }
            return None;
        } else {
            let next_total = entry.total_bytes.saturating_add(payload.len());
            if next_total > MAX_FILE_BYTES {
                self.reject(product_id, "File too large");
                self.incomplete.remove(&key);
                return None;
            }
            entry.total_bytes = next_total;
            entry.segments.insert(apdu_num, payload.to_vec());
        }
        if entry.segments.len() == usize::from(file_len) {
            let done = self.incomplete.remove(&key)?;
            return Some(reception::assemble(
                product_id,
                &done.segments,
                &mut self.trace,
            ));
        }
        None
    }

    fn interpret_product(
        &mut self,
        product_id: u16,
        time: FisBProductTime,
        station_pos: Option<(f64, f64)>,
        payload: &[u8],
    ) -> Option<FisBDecodedEvent> {
        match product_id {
            413 => {
                let reports = decode_product_413_reports(payload);
                if reports.is_empty() {
                    self.reject(product_id, "Empty text");
                }
                (!reports.is_empty()).then_some(FisBDecodedEvent::TextReports {
                    product_id,
                    station_pos,
                    time,
                    reports,
                })
            }
            8 | 11 | 12 | 14 | 15 => {
                let items = twgo::decode(product_id, payload, &mut self.trace)
                    .map_err(|why| self.reject(product_id, why))
                    .ok()?;
                (!items.is_empty()).then_some(FisBDecodedEvent::Twgo {
                    product_id,
                    station_pos,
                    time,
                    items,
                })
            }
            63 | 64 => {
                if payload.len() < 3 {
                    self.reject(product_id, "Short radar block");
                    return None;
                }
                self.trace.radar(product_id, payload);
                self.ignored_radar_blocks = self.ignored_radar_blocks.wrapping_add(1);
                Some(FisBDecodedEvent::RadarBlock {
                    product_id,
                    time,
                    payload_len: payload.len(),
                })
            }
            _ => {
                self.reject(product_id, "Unsupported product");
                None
            }
        }
    }
}

/// Header of an FIS-B application data unit, including unknown products.
pub struct ParsedApduHeader {
    /// Eleven-bit product number.
    pub product_id: u16,
    /// UTC product time.
    pub time: FisBProductTime,
    /// File identifier, segment count and one-based segment index.
    pub segmentation: Option<(u16, u16, u16)>,
    /// First byte after the header.
    pub payload_offset: usize,
}

/// Parse an FIS-B header without interpreting its product.
#[must_use]
pub fn parse_apdu_header(data: &[u8]) -> Option<ParsedApduHeader> {
    if data.len() < 4 {
        return None;
    }
    let (product_id, time_fmt) = apdu_prefix(data)?;
    let segmented = data.get(1)? & 2 != 0;
    let (time, time_end_bit) = decode_time(data, time_fmt)?;
    let (segmentation, header_end_bit) = if segmented {
        let end = time_end_bit.saturating_add(28);
        if data.len() < end.div_ceil(8) {
            return None;
        }
        let file_id = read_bits(data, time_end_bit, 10) as u16;
        let file_len = read_bits(data, time_end_bit.saturating_add(10), 9) as u16;
        let apdu_num = read_bits(data, time_end_bit.saturating_add(19), 9) as u16;
        (Some((file_id, file_len, apdu_num)), end)
    } else {
        (None, time_end_bit)
    };
    Some(ParsedApduHeader {
        product_id,
        time,
        segmentation,
        payload_offset: header_end_bit.div_ceil(8),
    })
}

fn apdu_prefix(data: &[u8]) -> Option<(u16, u8)> {
    let [a, b, c, ..] = data else { return None };
    Some((
        (u16::from(a & 31) << 6) | u16::from(b >> 2),
        ((b & 1) << 1) | (c >> 7),
    ))
}

fn decode_time(data: &[u8], fmt: u8) -> Option<(FisBProductTime, usize)> {
    let end_bit = match fmt {
        0 => 28_usize,
        1 => 34_usize,
        2 => 37_usize,
        _ => return None,
    };
    if data.len() < end_bit.div_ceil(8) {
        return None;
    }
    let time = match fmt {
        0 => FisBProductTime {
            month: None,
            day: None,
            hour: read_bits(data, 17, 5) as u8,
            minute: read_bits(data, 22, 6) as u8,
            second: None,
        },
        1 => FisBProductTime {
            month: None,
            day: None,
            hour: read_bits(data, 17, 5) as u8,
            minute: read_bits(data, 22, 6) as u8,
            second: Some(read_bits(data, 28, 6) as u8),
        },
        2 => FisBProductTime {
            month: Some(read_bits(data, 17, 4) as u8),
            day: Some(read_bits(data, 21, 5) as u8),
            hour: read_bits(data, 26, 5) as u8,
            minute: read_bits(data, 31, 6) as u8,
            second: None,
        },
        _ => return None,
    };
    Some((time, end_bit))
}

fn read_bits(bytes: &[u8], start: usize, length: usize) -> u32 {
    (start..start.saturating_add(length)).fold(0_u32, |acc, bit| {
        let byte = bytes.get(bit / 8).copied().unwrap_or(0);
        let shift = 7 - (bit % 8);
        (acc << 1) | u32::from((byte >> shift) & 1)
    })
}

/// Decode station coordinates from a position-valid ground uplink header.
#[must_use]
pub fn decode_station_position(hdr: &[u8]) -> (f64, f64) {
    let b0 = u32::from(hdr.first().copied().unwrap_or(0));
    let b1 = u32::from(hdr.get(1).copied().unwrap_or(0));
    let b2 = u32::from(hdr.get(2).copied().unwrap_or(0));
    let b3 = u32::from(hdr.get(3).copied().unwrap_or(0));
    let b4 = u32::from(hdr.get(4).copied().unwrap_or(0));
    let b5 = u32::from(hdr.get(5).copied().unwrap_or(0));
    let raw_lat = (b0 << 15) | (b1 << 7) | (b2 >> 1);
    let raw_lon = ((b2 & 1) << 23) | (b3 << 15) | (b4 << 7) | (b5 >> 1);
    let mut lat = f64::from(raw_lat) * 360.0 / 16_777_216.0;
    let mut lon = f64::from(raw_lon) * 360.0 / 16_777_216.0;
    if lat > 90.0 {
        lat -= 180.0;
    }
    if lon > 180.0 {
        lon -= 360.0;
    }
    (lat, lon)
}
