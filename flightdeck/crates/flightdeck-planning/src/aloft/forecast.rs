//! One model forecast hour on a latitude/longitude grid.

use super::{AloftPoint, SampleAltitude};
use crate::error::AloftError;
use crate::grib2::{self, FixedSurface, Grib2Field, LatLonGrid};

const FEET_PER_METRE: f64 = 3.280_84;
const KNOTS_PER_MPS: f64 = 1.943_844;
const KELVIN_AT_0C: f64 = 273.15;

/// Winds, temperatures and heights for one valid time.
#[derive(Clone, Debug, PartialEq)]
pub struct AloftForecast {
    cycle_unix: i64,
    valid_unix: i64,
    grid: LatLonGrid,
    /// Ordered from the highest pressure up, so from the lowest height.
    levels: Vec<Level>,
    freezing_height_m: Option<Vec<f32>>,
}

#[derive(Clone, Debug, PartialEq)]
struct Level {
    pressure_pa: f64,
    height_m: Vec<f32>,
    east_mps: Vec<f32>,
    north_mps: Vec<f32>,
    temperature_k: Vec<f32>,
    humidity_pct: Option<Vec<f32>>,
}

/// Bilinear weights of the four grid points around a position.
struct Corners {
    index: [usize; 4],
    weight: [f64; 4],
}

impl Corners {
    fn read(&self, values: &[f32]) -> Option<f64> {
        self.index
            .iter()
            .zip(self.weight)
            .try_fold(0.0, |sum, (&index, weight)| {
                values
                    .get(index)
                    .map(|value| sum + f64::from(*value) * weight)
            })
    }
}

impl AloftForecast {
    /// Builds a forecast from the GRIB2 bytes of a single model hour.
    ///
    /// # Errors
    ///
    /// Returns [`AloftError`] when the bytes are not GRIB2, mix grids or times, or hold no level
    /// with height, temperature and both wind components.
    pub fn from_grib2(bytes: &[u8]) -> Result<Self, AloftError> {
        let fields = grib2::decode(bytes)?;
        let first = fields.first().ok_or(AloftError::NoWindLevels)?;
        let (grid, valid_unix, cycle_unix) = (first.grid, first.valid_unix, first.reference_unix);
        if fields
            .iter()
            .any(|f| f.grid != grid || f.valid_unix != valid_unix || f.reference_unix != cycle_unix)
        {
            return Err(AloftError::MixedFields);
        }
        let mut pressures: Vec<f64> = fields
            .iter()
            .filter_map(|f| match f.surface {
                FixedSurface::Isobaric(pa) => Some(pa),
                _ => None,
            })
            .collect();
        pressures.sort_by(|a, b| b.total_cmp(a));
        pressures.dedup();
        let levels: Vec<Level> = pressures
            .into_iter()
            .filter_map(|pressure_pa| Level::collect(&fields, pressure_pa))
            .collect();
        if levels.is_empty() {
            return Err(AloftError::NoWindLevels);
        }
        let freezing_height_m = fields
            .iter()
            .find(|f| f.surface == FixedSurface::FreezingLevel && is_height(f))
            .map(|f| f.values.clone());
        Ok(Self {
            cycle_unix,
            valid_unix,
            grid,
            levels,
            freezing_height_m,
        })
    }

    /// Model cycle in Unix seconds.
    #[must_use]
    pub const fn cycle_unix(&self) -> i64 {
        self.cycle_unix
    }

    /// Valid time in Unix seconds.
    #[must_use]
    pub const fn valid_unix(&self) -> i64 {
        self.valid_unix
    }

    pub(super) fn same_grid(&self, other: &Self) -> bool {
        self.grid == other.grid
    }

    /// Height of the 0 °C isotherm in feet MSL.
    #[must_use]
    pub fn freezing_level_ft(&self, lat_deg: f64, lon_deg: f64) -> Option<f64> {
        let corners = self.corners(lat_deg, lon_deg)?;
        let metres = corners.read(self.freezing_height_m.as_deref()?)?;
        // The model writes a surface-level height where the whole column is below freezing.
        Some((metres * FEET_PER_METRE).max(0.0))
    }

    /// The air at a point, or `None` outside the grid or above the top level.
    ///
    /// Below the lowest pressure level the lowest level answers: only the first few hundred feet
    /// of a climb fall there.
    #[must_use]
    pub fn sample(
        &self,
        lat_deg: f64,
        lon_deg: f64,
        altitude: SampleAltitude,
    ) -> Option<AloftPoint> {
        let corners = self.corners(lat_deg, lon_deg)?;
        let coordinate = |level: &Level| match altitude {
            SampleAltitude::Msl(_) => corners.read(&level.height_m),
            // Wind varies close to linearly with the log of pressure.
            SampleAltitude::Pressure(_) => Some(-level.pressure_pa.ln()),
        };
        let target = match altitude {
            SampleAltitude::Msl(feet) => feet / FEET_PER_METRE,
            SampleAltitude::Pressure(feet) => -standard_pressure_pa(feet / FEET_PER_METRE).ln(),
        };
        if !target.is_finite() {
            return None;
        }
        let lowest = self.levels.first()?;
        if target <= coordinate(lowest)? {
            return lowest.at(&corners);
        }
        for pair in self.levels.windows(2) {
            let [lower, upper] = pair else { continue };
            let (from, to) = (coordinate(lower)?, coordinate(upper)?);
            if target <= to && to > from {
                let t = (target - from) / (to - from);
                return Some(AloftPoint::blend(
                    lower.at(&corners)?,
                    upper.at(&corners)?,
                    t,
                ));
            }
        }
        None
    }

    fn corners(&self, lat_deg: f64, lon_deg: f64) -> Option<Corners> {
        let grid = self.grid;
        let row = (lat_deg - grid.first_lat_deg) / grid.lat_step_deg;
        let column = (lon_deg - grid.first_lon_deg).rem_euclid(360.0) / grid.lon_step_deg;
        let last_row = grid.rows.checked_sub(1)?;
        let last_column = grid.columns.checked_sub(1)?;
        let inside = |value: f64, last: usize| value >= 0.0 && value <= last as f64;
        if !inside(row, last_row) || !inside(column, last_column) {
            return None;
        }
        // The upper edge belongs to the last cell.
        let (r0, c0) = (
            (row.floor() as usize).min(last_row.checked_sub(1)?),
            (column.floor() as usize).min(last_column.checked_sub(1)?),
        );
        let (fr, fc) = (row - r0 as f64, column - c0 as f64);
        let at = |r: usize, c: usize| r.saturating_mul(grid.columns).saturating_add(c);
        Some(Corners {
            index: [
                at(r0, c0),
                at(r0, c0.saturating_add(1)),
                at(r0.saturating_add(1), c0),
                at(r0.saturating_add(1), c0.saturating_add(1)),
            ],
            weight: [
                (1.0 - fr) * (1.0 - fc),
                (1.0 - fr) * fc,
                fr * (1.0 - fc),
                fr * fc,
            ],
        })
    }
}

impl Level {
    fn collect(fields: &[Grib2Field], pressure_pa: f64) -> Option<Self> {
        let find = |category: u8, number: u8| {
            fields
                .iter()
                .find(|f| {
                    f.discipline == 0
                        && f.category == category
                        && f.number == number
                        && f.surface == FixedSurface::Isobaric(pressure_pa)
                })
                .map(|f| f.values.clone())
        };
        Some(Self {
            pressure_pa,
            height_m: find(3, 5)?,
            east_mps: find(2, 2)?,
            north_mps: find(2, 3)?,
            temperature_k: find(0, 0)?,
            humidity_pct: find(1, 1),
        })
    }

    fn at(&self, corners: &Corners) -> Option<AloftPoint> {
        Some(AloftPoint {
            east_kt: corners.read(&self.east_mps)? * KNOTS_PER_MPS,
            north_kt: corners.read(&self.north_mps)? * KNOTS_PER_MPS,
            temperature_c: corners.read(&self.temperature_k)? - KELVIN_AT_0C,
            relative_humidity_pct: self
                .humidity_pct
                .as_deref()
                .and_then(|values| corners.read(values))
                .map(|value| value.clamp(0.0, 100.0)),
        })
    }
}

fn is_height(field: &Grib2Field) -> bool {
    field.discipline == 0 && field.category == 3 && field.number == 5
}

/// ISA pressure at a pressure altitude, troposphere and lower stratosphere.
fn standard_pressure_pa(altitude_m: f64) -> f64 {
    if altitude_m <= 11_000.0 {
        101_325.0 * (1.0 - 2.255_77e-5 * altitude_m).powf(5.255_88)
    } else {
        22_632.0 * (-(altitude_m - 11_000.0) / 6_341.62).exp()
    }
}
