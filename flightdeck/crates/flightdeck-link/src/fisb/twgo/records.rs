//! Decode complete files atomically. A record count, byte count or vertex count
//! mismatch must never turn a prefix into an apparently complete restriction.
use super::{
    FisBAltitudeDatum, FisBGraphicalAdvisory as Graphic, ReportKey, TwgoDecodedItem as Item,
    decode_dlac_text, parse_vertices,
};
use crate::fisb::{Observation, Trace};
use great_circle::{LatLon, Sphere};

type Stamp = (u8, u8, u8, u8);
const ABSENT: Stamp = (0, 0, 0, 0);
const INVALID: &str = "Invalid TWGO";
const SHAPE: &str = "Shape incomplete";

pub(in crate::fisb) fn decode(
    id: u16,
    bytes: &[u8],
    trace: &mut Trace,
) -> Result<Vec<Item>, &'static str> {
    let [format, count, a, b, c, _, mut_tail @ ..] = bytes else {
        return Err(INVALID);
    };
    let location = decode_dlac_text(&[*a, *b, *c])
        .chars()
        .take(3)
        .collect::<String>();
    let location = location.trim_matches(['\x03', ' ']);
    if !location.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err("Invalid report location");
    }
    trace.push(Observation::Location(location.is_empty()));
    let mut pending = None;
    let mut rest = mut_tail;
    let mut result = Vec::new();
    for _ in 0..count >> 4 {
        let [a, b, ..] = rest else { return Err(SHAPE) };
        let size = match format >> 4 {
            2 => usize::from(u16::from_be_bytes([*a, *b])),
            8 => usize::from(*a) * 4 + usize::from(*b >> 6),
            _ => return Err("Unsupported TWGO format"),
        };
        let (record, tail) = rest.split_at_checked(size).ok_or(SHAPE)?;
        rest = tail;
        if format >> 4 == 2 {
            result.push(text(id, location, record).ok_or(INVALID)?);
        } else {
            graphics(id, location, record, &mut pending, &mut result, trace)?;
        }
    }
    if pending.is_some() {
        return Err(SHAPE);
    }
    finish(result, rest)
}

fn finish(items: Vec<Item>, rest: &[u8]) -> Result<Vec<Item>, &'static str> {
    if !rest.is_empty() || items.is_empty() {
        return Err(INVALID);
    }
    for item in &items {
        if let Item::Graphical(g) = item
            && !g.cancelled
            && g.product_id == 8
        {
            if !g.is_polygon
                || g.positions.len() < 3
                || g.positions.iter().any(|(lat, _)| lat.abs() > 90.)
            {
                return Err(SHAPE);
            }
            if g.positions.first() != g.positions.last() {
                return Err(SHAPE);
            }
            let area = g
                .positions
                .array_windows::<2>()
                .map(|[(a, b), (c, d)]| a * d - b * c)
                .sum::<f64>();
            if area.abs() < 1e-12 {
                return Err(SHAPE);
            }
        }
    }
    Ok(items)
}

fn text(id: u16, location: &str, bytes: &[u8]) -> Option<Item> {
    let [_, _, high, low, flags, dlac @ ..] = bytes else {
        return None;
    };
    let num = (u16::from(*high) << 6) | u16::from(low >> 2);
    let year = ((low & 3) << 5) | (flags >> 3);
    let key = ReportKey {
        year,
        number: num,
        location: location.into(),
    };
    if flags & 4 == 0 {
        return Some(cancel(id, key));
    }
    let text = decode_dlac_text(dlac)
        .trim_matches(['\x03', '\x1e', ' '])
        .to_owned();
    Some(Item::Text {
        product_id: id,
        report_id: key.id(id),
        key,
        text,
    })
}

fn cancel(product_id: u16, key: ReportKey) -> Item {
    Item::Graphical(Graphic {
        advisory_id: key.id(product_id),
        key,
        year_offsets: (0, 0),
        radius_nm: None,
        product_id,
        cancelled: true,
        is_polygon: false,
        positions: Vec::new(),
        datum: FisBAltitudeDatum::MeanSeaLevel,
        base_ft: 0,
        top_ft: 0,
        start_mdhm: ABSENT,
        end_mdhm: ABSENT,
    })
}

struct OpenRing {
    graphic: Graphic,
    bytes: Vec<u8>,
}

fn graphics(
    id: u16,
    location: &str,
    rec: &[u8],
    pending: &mut Option<OpenRing>,
    out: &mut Vec<Item>,
    trace: &mut Trace,
) -> Result<(), &'static str> {
    let [_, a, b, y, label, rest @ ..] = rec else {
        return Err(SHAPE);
    };
    let num = (u16::from(a & 63) << 8) | u16::from(*b);
    let key = ReportKey {
        year: y >> 1,
        number: num,
        location: location.into(),
    };
    let year_offsets = (((y & 1) << 1) | (label >> 7), (label >> 5) & 3);
    // Bits 4..1 are the overlay ID minus one, independent of the label.
    let off = if label & 1 == 0 { 2 } else { 9 };
    let [flags, status, body @ ..] = rest.get(off..).ok_or(SHAPE)? else {
        return Err(SHAPE);
    };
    if off == 9 {
        trace.push(Observation::Label);
    }
    trace.push(Observation::Years(year_offsets.0, year_offsets.1));
    match status & 15 {
        13 if pending.is_none() => {
            out.push(cancel(id, key));
            return Ok(());
        }
        13 => return Err(SHAPE),
        15 => {}
        _ => return Err("Unknown object status"),
    }
    if flags & 0x20 != 0 {
        return Err("Unsupported object parameters");
    }
    let skip = if id == 14 && flags & 0x40 != 0 { 3 } else { 0 };
    let [timing, vertices, mut_body @ ..] = body.get(skip..).ok_or(SHAPE)? else {
        return Err(SHAPE);
    };
    if skip == 3 {
        trace.push(Observation::Qualifier);
    }
    if vertices >> 6 != 0 {
        return Err("Unsupported overlay operator");
    }
    let mut data = mut_body;
    let start = stamp(*timing, 0x40, &mut data)?;
    let end = stamp(*timing, 0x80, &mut data)?;
    let count = usize::from(vertices & 63) + 1;
    let kind = timing & 15;
    let datum = if matches!(kind, 4 | 8 | 12) {
        FisBAltitudeDatum::AboveGroundLevel
    } else {
        FisBAltitudeDatum::MeanSeaLevel
    };
    let g = Graphic {
        advisory_id: key.id(id),
        key,
        year_offsets,
        radius_nm: None,
        product_id: id,
        cancelled: false,
        is_polygon: matches!(kind, 3 | 4 | 7 | 8),
        positions: Vec::new(),
        datum,
        base_ft: 0,
        top_ft: 0,
        start_mdhm: start,
        end_mdhm: end,
    };
    vertices_for(g, kind, data, count, pending, out, trace)
}

fn vertices_for(
    mut g: Graphic,
    kind: u8,
    data: &[u8],
    count: usize,
    pending: &mut Option<OpenRing>,
    out: &mut Vec<Item>,
    trace: &mut Trace,
) -> Result<(), &'static str> {
    if pending.is_some() && !matches!(kind, 3 | 4) {
        return Err(SHAPE);
    }
    match kind {
        3 | 4 if data.len() == 6 * count => {
            let continued = pending.is_some();
            let mut ring = pending.take().unwrap_or_else(|| OpenRing {
                graphic: g.clone(),
                bytes: Vec::new(),
            });
            if ring.graphic.key != g.key || ring.graphic.datum != g.datum {
                return Err(SHAPE);
            }
            if !ring.bytes.is_empty() && ring.bytes.last_chunk::<6>() == data.first_chunk::<6>() {
                ring.bytes.extend(data.get(6..).ok_or(SHAPE)?);
            } else {
                ring.bytes.extend(data);
            }
            let bytes = &ring.bytes;
            let (points, lo, hi) = parse_vertices(bytes).ok_or(SHAPE)?;
            if points.len() < 4
                || points.first() != points.last()
                || (g.product_id == 8 && lo != hi && !lower_complete(bytes))
            {
                *pending = Some(ring);
                return Ok(());
            }
            if continued {
                trace.push(Observation::ContinuedRing);
            }
            g = ring.graphic;
            if g.product_id == 8 {
                if lo == hi
                    && let Some(Item::Graphical(previous)) = out.last_mut()
                    && paired(previous, &g, &points, hi)
                {
                    trace.push(Observation::AltitudePair);
                    previous.base_ft = hi;
                    return Ok(());
                }
                g.positions = boundary(points, bytes, lo, hi)?;
                if lo != hi {
                    trace.push(Observation::AltitudePair);
                }
                g.base_ft = if lo == hi { 0 } else { lo };
            } else {
                g.positions = points;
                g.base_ft = lo;
            }
            g.top_ft = hi;
            out.push(Item::Graphical(g));
        }
        11 | 12 if data.len() == 6 * count => {
            (g.positions, g.base_ft, g.top_ft) = parse_vertices(data).ok_or(SHAPE)?;
            out.push(Item::Graphical(g));
        }
        7 | 8 if data.len() == 14 * count => {
            for chunk in data.as_chunks::<14>().0 {
                out.push(circle(g.clone(), chunk, trace)?);
            }
        }
        3 | 4 | 7 | 8 | 11 | 12 => return Err(SHAPE),
        _ => return Err("Unsupported geometry"),
    }
    Ok(())
}

// The first vertex of the lower ring can have the same horizontal position
// as the last upper vertex. Count closure within the new height separately.
fn lower_complete(bytes: &[u8]) -> bool {
    let vertices = bytes.as_chunks::<6>().0;
    let altitude = |[_, _, _, _, a, b]: &[u8; 6]| u16::from_be_bytes([*a, *b]) & 1023;
    let Some(first) = vertices.first() else {
        return false;
    };
    let mut lower = vertices
        .iter()
        .skip_while(|v| altitude(v) == altitude(first));
    let Some(start) = lower.next() else {
        return false;
    };
    lower.count() >= 3 && Some(start) == vertices.last()
}

// A record boundary can fall exactly between the upper and lower rings.
// Distinct footprints, schedules or ascending bands stay separate.
fn paired(previous: &Graphic, g: &Graphic, points: &[(f64, f64)], height: u32) -> bool {
    previous.key == g.key
        && previous.radius_nm.is_none()
        && previous.is_polygon
        && previous.datum == g.datum
        && previous.year_offsets == g.year_offsets
        && previous.start_mdhm == g.start_mdhm
        && previous.end_mdhm == g.end_mdhm
        && previous.base_ft == 0
        && previous.top_ft > height
        && previous.positions == points
}

fn stamp(timing: u8, mask: u8, data: &mut &[u8]) -> Result<Stamp, &'static str> {
    if timing & mask == 0 {
        return Ok(ABSENT);
    }
    let length = match (timing >> 4) & 3 {
        1 => 4,
        2 => 3,
        3 => 2,
        _ => return Err("Unsupported validity format"),
    };
    let (bytes, tail) = data.split_at_checked(length).ok_or(SHAPE)?;
    *data = tail;
    // Do not manufacture a calendar date for partial times.
    Ok(match bytes {
        [m, d, h, min] => (*m, *d, *h, *min),
        _ => ABSENT,
    })
}

fn circle(mut g: Graphic, bytes: &[u8], trace: &mut Trace) -> Result<Item, &'static str> {
    let bits = bytes
        .iter()
        .fold(0_u128, |acc, b| (acc << 8) | u128::from(*b));
    let field = |shift: u32, mask: u128| ((bits >> shift) & mask) as u32;
    let angle = |shift| super::angular_deg(field(shift, 0x3ffff) << 1);
    let (lon, lat) = (angle(94), angle(76));
    trace.push(Observation::Prism(
        field(17, 511),
        field(8, 511),
        field(0, 255),
    ));
    if field(0, 255) != 0 {
        return Err("Unsupported prism alpha");
    }
    let radius = field(17, 511);
    let radius_nm = f64::from(radius) * 0.2;
    g.radius_nm = Some(radius_nm);
    g.base_ft = 500 * field(33, 127);
    g.top_ft = 500 * field(26, 127);
    if lon != angle(58)
        || lat != angle(40)
        || radius == 0
        || radius != field(8, 511)
        || lat.abs() > 90.
        || g.base_ft >= g.top_ft
    {
        return Err("Invalid or non-circular prism");
    }
    g.positions = Sphere::EARTH
        .circle(LatLon::new(lat, lon), radius_nm * 1852., 72)
        .into_iter()
        .map(|[x, y]| (y, x))
        .collect();
    Ok(Item::Graphical(g))
}

// An altitude pair repeats the footprint, upper limit first. Drawing both
// traversals as one polygon breaks even-odd containment.
fn boundary(
    mut points: Vec<(f64, f64)>,
    bytes: &[u8],
    lo: u32,
    hi: u32,
) -> Result<Vec<(f64, f64)>, &'static str> {
    if hi == 0 || points.first() != points.last() {
        return Err(SHAPE);
    }
    if lo != hi {
        let half = points.len() / 2;
        let (a, b) = points.split_at_checked(half).ok_or(SHAPE)?;
        if a != b || a.first() != a.last() {
            return Err("Mismatched altitude boundaries");
        }
        for (ring, expected) in bytes.as_chunks::<6>().0.chunks(half.max(1)).zip([hi, lo]) {
            let mut heights = ring
                .iter()
                .map(|[_, _, _, _, a, b]| u16::from_be_bytes([*a, *b]) & 1023);
            let first = heights.next().ok_or(SHAPE)?;
            if u32::from(first) * 100 != expected || heights.any(|h| h != first) {
                return Err("Mixed vertex heights");
            }
        }
        points.truncate(half);
    }
    Ok(points)
}
