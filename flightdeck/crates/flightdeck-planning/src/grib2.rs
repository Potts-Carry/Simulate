//! GRIB edition 2 decoding for regular latitude/longitude grids with simple packing.
//!
//! This is the form NOAA's GFS subset service returns. Any other template is refused by name
//! rather than guessed at.

mod reader;
#[cfg(test)]
mod tests;

use crate::civil_time::civil_to_unix;
use crate::error::Grib2Error;
use reader::{Reader, unpack_bits};

/// Upper bound on grid points per field, far above any route subset.
const MAX_GRID_POINTS: usize = 2_000_000;

/// Regular latitude/longitude grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LatLonGrid {
    /// Points along a parallel.
    pub columns: usize,
    /// Points along a meridian.
    pub rows: usize,
    /// Latitude of the first row in degrees.
    pub first_lat_deg: f64,
    /// Longitude of the first column in degrees, `0..360`.
    pub first_lon_deg: f64,
    /// Latitude step between rows in degrees, negative when rows run north to south.
    pub lat_step_deg: f64,
    /// Longitude step between columns in degrees.
    pub lon_step_deg: f64,
}

/// Kind of level a field is defined on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FixedSurface {
    /// Isobaric surface, pressure in pascals.
    Isobaric(f64),
    /// The 0 °C isotherm.
    FreezingLevel,
    /// Any other surface code.
    Other(u8),
}

/// One decoded field.
#[derive(Clone, Debug, PartialEq)]
pub struct Grib2Field {
    /// WMO discipline (0 is meteorological).
    pub discipline: u8,
    /// Parameter category.
    pub category: u8,
    /// Parameter number within the category.
    pub number: u8,
    /// Level the field is defined on.
    pub surface: FixedSurface,
    /// Model cycle in Unix seconds.
    pub reference_unix: i64,
    /// Time the field is valid at in Unix seconds.
    pub valid_unix: i64,
    /// Grid geometry.
    pub grid: LatLonGrid,
    /// Values in row-major order starting at the first row and column.
    pub values: Vec<f32>,
}

/// Decodes every message in `bytes`.
///
/// # Errors
///
/// Returns [`Grib2Error`] at the first message that is damaged or uses an unsupported template.
pub fn decode(bytes: &[u8]) -> Result<Vec<Grib2Field>, Grib2Error> {
    let mut fields = Vec::new();
    let mut offset = 0_usize;
    while offset < bytes.len() {
        let rest = bytes.get(offset..).unwrap_or_default();
        if !rest.starts_with(b"GRIB") {
            return Err(Grib2Error::NotGrib { offset });
        }
        let head = Reader::new(rest);
        let edition = head.u8(7)?;
        if edition != 2 {
            return Err(Grib2Error::UnsupportedEdition(edition));
        }
        let length =
            usize::try_from(head.u64(8)?).map_err(|_| Grib2Error::InvalidValue("length"))?;
        let message = rest.get(..length).ok_or(Grib2Error::Truncated {
            needed: length,
            available: rest.len(),
        })?;
        if length < 20 || !message.ends_with(b"7777") {
            return Err(Grib2Error::InvalidValue("end section"));
        }
        decode_message(message, head.u8(6)?, &mut fields)?;
        offset = offset.saturating_add(length);
    }
    Ok(fields)
}

#[derive(Default)]
struct Partial {
    reference_unix: Option<i64>,
    grid: Option<LatLonGrid>,
    product: Option<Product>,
    packing: Option<Packing>,
}

#[derive(Clone, Copy)]
struct Product {
    category: u8,
    number: u8,
    surface: FixedSurface,
    forecast_s: i64,
}

#[derive(Clone, Copy)]
struct Packing {
    points: usize,
    reference: f64,
    binary_scale: i32,
    decimal_scale: i32,
    bits: u8,
}

/// Sections repeat inside a message, so each data section uses the latest header of every kind.
fn decode_message(
    message: &[u8],
    discipline: u8,
    out: &mut Vec<Grib2Field>,
) -> Result<(), Grib2Error> {
    let mut partial = Partial::default();
    let mut at = 16_usize;
    let end = message.len().saturating_sub(4);
    while at < end {
        let rest = message.get(at..end).unwrap_or_default();
        let head = Reader::new(rest);
        let length =
            usize::try_from(head.u32(0)?).map_err(|_| Grib2Error::InvalidValue("section"))?;
        if length < 5 {
            return Err(Grib2Error::InvalidValue("section length"));
        }
        let section = rest.get(..length).ok_or(Grib2Error::Truncated {
            needed: at.saturating_add(length),
            available: message.len(),
        })?;
        let reader = Reader::new(section);
        match reader.u8(4)? {
            1 => partial.reference_unix = Some(read_reference_time(&reader)?),
            3 => partial.grid = Some(read_grid(&reader)?),
            4 => partial.product = Some(read_product(&reader)?),
            5 => partial.packing = Some(read_packing(&reader)?),
            6 => read_bitmap(&reader)?,
            7 => out.push(read_data(section, discipline, &partial)?),
            _ => {}
        }
        at = at.saturating_add(length);
    }
    Ok(())
}

fn read_reference_time(section: &Reader<'_>) -> Result<i64, Grib2Error> {
    civil_to_unix(
        i64::from(section.u16(12)?),
        section.u8(14)?,
        section.u8(15)?,
        section.u8(16)?,
        section.u8(17)?,
        section.u8(18)?,
    )
    .ok_or(Grib2Error::InvalidValue("reference time"))
}

fn read_grid(section: &Reader<'_>) -> Result<LatLonGrid, Grib2Error> {
    let template = section.u16(12)?;
    if template != 0 {
        return Err(Grib2Error::UnsupportedTemplate {
            section: "grid",
            template,
        });
    }
    // Only +i scanning by rows is read; the row direction comes from the corner latitudes.
    let scan = section.u8(71)?;
    if scan & 0b1011_0000 != 0 {
        return Err(Grib2Error::UnsupportedTemplate {
            section: "scan mode",
            template: u16::from(scan),
        });
    }
    let columns = usize::try_from(section.u32(30)?).unwrap_or(usize::MAX);
    let rows = usize::try_from(section.u32(34)?).unwrap_or(usize::MAX);
    if columns < 2 || rows < 2 || columns.saturating_mul(rows) > MAX_GRID_POINTS {
        return Err(Grib2Error::InvalidValue("grid size"));
    }
    let micro = |offset| section.i32(offset).map(|v| f64::from(v) / 1.0e6);
    let (first_lat_deg, last_lat_deg) = (micro(46)?, micro(55)?);
    let lon_step_deg = micro(63)?;
    let lat_step_deg = (last_lat_deg - first_lat_deg) / (rows.saturating_sub(1) as f64);
    if lon_step_deg <= 0.0 || lat_step_deg == 0.0 || first_lat_deg.abs() > 90.0 {
        return Err(Grib2Error::InvalidValue("grid spacing"));
    }
    Ok(LatLonGrid {
        columns,
        rows,
        first_lat_deg,
        first_lon_deg: micro(50)?.rem_euclid(360.0),
        lat_step_deg,
        lon_step_deg,
    })
}

fn read_product(section: &Reader<'_>) -> Result<Product, Grib2Error> {
    let template = section.u16(7)?;
    if template != 0 {
        return Err(Grib2Error::UnsupportedTemplate {
            section: "product",
            template,
        });
    }
    let unit_s = match section.u8(17)? {
        0 => 60,
        1 => 3_600,
        2 => 86_400,
        10 => 10_800,
        11 => 21_600,
        12 => 43_200,
        13 => 1,
        _ => return Err(Grib2Error::InvalidValue("forecast time unit")),
    };
    let surface = match section.u8(22)? {
        4 => FixedSurface::FreezingLevel,
        100 => {
            let scale = i32::from(section.i8(23)?);
            FixedSurface::Isobaric(f64::from(section.u32(24)?) / 10_f64.powi(scale))
        }
        other => FixedSurface::Other(other),
    };
    Ok(Product {
        category: section.u8(9)?,
        number: section.u8(10)?,
        surface,
        forecast_s: i64::from(section.u32(18)?).saturating_mul(unit_s),
    })
}

fn read_packing(section: &Reader<'_>) -> Result<Packing, Grib2Error> {
    let template = section.u16(9)?;
    if template != 0 {
        return Err(Grib2Error::UnsupportedTemplate {
            section: "packing",
            template,
        });
    }
    let bits = section.u8(19)?;
    if bits > 32 {
        return Err(Grib2Error::InvalidValue("bits per value"));
    }
    Ok(Packing {
        points: usize::try_from(section.u32(5)?).unwrap_or(usize::MAX),
        reference: f64::from(f32::from_bits(section.u32(11)?)),
        binary_scale: i32::from(section.i16(15)?),
        decimal_scale: i32::from(section.i16(17)?),
        bits,
    })
}

fn read_bitmap(section: &Reader<'_>) -> Result<(), Grib2Error> {
    match section.u8(5)? {
        255 => Ok(()),
        other => Err(Grib2Error::UnsupportedTemplate {
            section: "bitmap",
            template: u16::from(other),
        }),
    }
}

fn read_data(section: &[u8], discipline: u8, partial: &Partial) -> Result<Grib2Field, Grib2Error> {
    let (Some(reference_unix), Some(grid), Some(product), Some(packing)) = (
        partial.reference_unix,
        partial.grid,
        partial.product,
        partial.packing,
    ) else {
        return Err(Grib2Error::InvalidValue("section order"));
    };
    let points = grid.columns.saturating_mul(grid.rows);
    if packing.points != points {
        return Err(Grib2Error::PointCount {
            grid: points,
            packed: packing.points,
        });
    }
    let binary = 2_f64.powi(packing.binary_scale);
    let decimal = 10_f64.powi(-packing.decimal_scale);
    let values = unpack_bits(
        section.get(5..).unwrap_or_default(),
        packing.bits,
        points,
        |raw| ((packing.reference + raw * binary) * decimal) as f32,
    )?;
    Ok(Grib2Field {
        discipline,
        category: product.category,
        number: product.number,
        surface: product.surface,
        reference_unix,
        valid_unix: reference_unix.saturating_add(product.forecast_s),
        grid,
        values,
    })
}
