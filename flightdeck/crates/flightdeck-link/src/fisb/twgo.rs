//! Text and Weather Graphical Overlay (TWGO) decoder for FIS-B Products 8, 11, 12, 14, and 15.

mod records;
mod report;
pub use report::{NoticeKind, ReportKey};

use super::dlac::decode_dlac_text;

/// Altitude datum for a decoded TWGO graphical advisory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FisBAltitudeDatum {
    /// Height above mean sea level (`feet`).
    MeanSeaLevel,
    /// Height above ground level (`feet`).
    AboveGroundLevel,
}

/// Decoded graphical weather/airspace advisory record from a TWGO file.
#[derive(Clone, Debug, PartialEq)]
pub struct FisBGraphicalAdvisory {
    /// Identity shared with text and withdrawals.
    pub key: ReportKey,
    /// Start and end years relative to the report year.
    pub year_offsets: (u8, u8),
    /// Radius of a simple cylinder in nautical miles.
    pub radius_nm: Option<f64>,
    /// Stable advisory ID including the location when present.
    pub advisory_id: String,
    /// FIS-B product ID (`8`, `11`, `12`, `14`, `15`).
    pub product_id: u16,
    /// Whether the advisory was cancelled (`object_status == 13`).
    pub cancelled: bool,
    /// Polygon (`true`) vs polyline (`false`).
    pub is_polygon: bool,
    /// Vertices as `(latitude_deg, longitude_deg)`.
    pub positions: Vec<(f64, f64)>,
    /// Altitude datum (`MSL` or `AGL`).
    pub datum: FisBAltitudeDatum,
    /// Minimum vertex altitude in feet.
    pub base_ft: u32,
    /// Maximum vertex altitude in feet.
    pub top_ft: u32,
    /// Start validity `(month, day, hour, minute)` if present.
    pub start_mdhm: (u8, u8, u8, u8),
    /// End validity `(month, day, hour, minute)` if present.
    pub end_mdhm: (u8, u8, u8, u8),
}

/// Decoded record from a TWGO product payload (`8`, `11`, `12`, `14`, `15`).
#[derive(Clone, Debug, PartialEq)]
pub enum TwgoDecodedItem {
    /// Graphical polygon/polyline advisory.
    Graphical(FisBGraphicalAdvisory),
    /// Textual advisory or NOTAM record.
    Text {
        /// Product ID (`8`, `11`, `12`, `14`, `15`).
        product_id: u16,
        /// Identity shared with graphics and withdrawals.
        key: ReportKey,
        /// Advisory or report identifier.
        report_id: String,
        /// Decoded DLAC text. An empty active record renews the report.
        text: String,
    },
}

/// Decodes a complete TWGO payload (`product_id` in `8, 11, 12, 14, 15`).
#[must_use]
pub fn decode_twgo_product(product_id: u16, payload: &[u8]) -> Vec<TwgoDecodedItem> {
    records::decode(product_id, payload, &mut super::Trace::default()).unwrap_or_default()
}

pub(super) use records::decode;

#[allow(clippy::type_complexity)]
fn parse_vertices(v_bytes: &[u8]) -> Option<(Vec<(f64, f64)>, u32, u32)> {
    if v_bytes.is_empty() || !v_bytes.len().is_multiple_of(6) {
        return None;
    }
    let mut positions = Vec::with_capacity(v_bytes.len() / 6);
    let mut base_ft = u32::MAX;
    let mut top_ft = 0_u32;
    let (chunks, _) = v_bytes.as_chunks::<6>();
    for chunk in chunks {
        let encoded = chunk
            .iter()
            .fold(0_u64, |acc, &b| (acc << 8) | u64::from(b));
        let lon_raw = ((encoded >> 29) & 0x7_ffff) as u32;
        let lat_raw = ((encoded >> 10) & 0x7_ffff) as u32;
        let alt_ft = ((encoded & 0x3ff) as u32).saturating_mul(100);
        positions.push((angular_deg(lat_raw), angular_deg(lon_raw)));
        base_ft = base_ft.min(alt_ft);
        top_ft = top_ft.max(alt_ft);
    }
    if positions.is_empty() {
        return None;
    }
    Some((positions, base_ft, top_ft))
}

fn angular_deg(encoded: u32) -> f64 {
    let signed = if (encoded & 0x4_0000) == 0 {
        i64::from(encoded)
    } else {
        i64::from(encoded) - 0x8_0000
    };
    (signed as f64) * 360.0 / 524_288.0
}
