//! How rain and ice scatter and absorb the beam.

use core::ops::RangeInclusive;

use sim_atmosphere::{AtmosphereSample, PrecipitationKind};

#[cfg(test)]
mod tests;

/// Water freezes, kelvin.
const FREEZING_K: f64 = 273.15;
/// Span below freezing over which rain drops finish turning to ice, kelvin.
const GLACIATION_SPAN_K: f64 = 5.0;
/// Echo of ice relative to the same mass of rain: the ratio of dielectric
/// factors for sizes given as melted diameters (Smith 1984).
const ICE_ECHO_RATIO: f64 = 0.224;
/// Below this rate, mm/h, a gate holds no precipitation.
const TRACE_RATE_MM_H: f64 = 0.01;

/// Air density the fall speed of rain is referred to, kg/m^3.
const SEA_LEVEL_DENSITY_KG_M3: f64 = 1.225;
/// Fall speed of snow and ice crystals, m/s. Assumed: a round figure for
/// aggregates.
pub const ICE_FALL_M_S: f64 = 1.0;

/// Rows of ITU-R P.838-3 table 5 that span the C and X bands: frequency in
/// GHz, then `k` and `alpha` for horizontal polarisation.
const ATTENUATION_ROWS: [(f64, f64, f64); 9] = [
    (4.0, 0.000_107_1, 1.6009),
    (4.5, 0.000_134_0, 1.6948),
    (5.0, 0.000_216_2, 1.6969),
    (5.5, 0.000_390_9, 1.6499),
    (6.0, 0.000_705_6, 1.5900),
    (7.0, 0.001_915, 1.4810),
    (8.0, 0.004_115, 1.3905),
    (9.0, 0.007_535, 1.3155),
    (10.0, 0.012_17, 1.2571),
];

/// Frequencies [`RainLoss`] covers, hertz.
pub(crate) fn attenuation_band_hz() -> RangeInclusive<f64> {
    4.0e9..=10.0e9
}

/// A power law `Z = coefficient * R^exponent` from rain rate in mm/h to
/// reflectivity in `mm^6/m^3`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RainReflectivity {
    /// Reflectivity of rain at 1 mm/h.
    pub coefficient: f64,
    /// Growth with rain rate.
    pub exponent: f64,
}

impl RainReflectivity {
    /// Hurricane rain, `Z = 300 R^1.35` (Jorgensen and Willis 1982).
    pub const HURRICANE: Self = Self {
        coefficient: 300.0,
        exponent: 1.35,
    };

    /// Reflectivity of rain at `rate_mm_h`, `mm^6/m^3`.
    #[must_use]
    pub fn of_rate(&self, rate_mm_h: f64) -> f64 {
        if rate_mm_h <= TRACE_RATE_MM_H {
            return 0.0;
        }
        self.coefficient * libm::pow(rate_mm_h, self.exponent)
    }
}

/// One-way loss through rain as a power law of its rate: ITU-R P.838-3 with
/// horizontal polarisation, 4 to 10 GHz.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RainLoss {
    k: f64,
    alpha: f64,
}

impl RainLoss {
    /// The law at `frequency_hz`, clamped to the table's band. `k` is
    /// interpolated by its logarithm and `alpha` linearly, both over the
    /// logarithm of frequency.
    #[must_use]
    pub fn at(frequency_hz: f64) -> Self {
        let ghz = (frequency_hz * 1.0e-9).clamp(4.0, 10.0);
        ATTENUATION_ROWS
            .iter()
            .zip(ATTENUATION_ROWS.iter().skip(1))
            .find(|((low, ..), (high, ..))| ghz >= *low && ghz <= *high)
            .map_or(
                Self { k: 0.0, alpha: 1.0 },
                |(&(f0, k0, a0), &(f1, k1, a1))| {
                    let t = (libm::log(ghz / f0) / libm::log(f1 / f0)).clamp(0.0, 1.0);
                    Self {
                        k: k0 * libm::pow(k1 / k0, t),
                        alpha: a0 + (a1 - a0) * t,
                    }
                },
            )
    }

    /// Loss at `rate_mm_h`, dB per kilometre.
    #[must_use]
    pub fn db_km(&self, rate_mm_h: f64) -> f64 {
        if rate_mm_h <= TRACE_RATE_MM_H {
            0.0
        } else {
            self.k * libm::pow(rate_mm_h, self.alpha)
        }
    }
}

/// Share of the precipitation in `air` that is liquid, or `None` where nothing
/// a radar sees is falling.
fn liquid_share(air: &AtmosphereSample) -> Option<f64> {
    match air.weather.precip_kind {
        PrecipitationKind::None | PrecipitationKind::Dust => None,
        PrecipitationKind::Snow
        | PrecipitationKind::SnowPellets
        | PrecipitationKind::IcePellets => Some(0.0),
        PrecipitationKind::Drizzle
        | PrecipitationKind::Rain
        | PrecipitationKind::FreezingDrizzle
        | PrecipitationKind::FreezingRain
        | PrecipitationKind::Hail => {
            Some((1.0 + (air.temperature_k - FREEZING_K) / GLACIATION_SPAN_K).clamp(0.0, 1.0))
        }
    }
}

/// Speed at which rain of `reflectivity`, `mm^6/m^3`, falls through air of
/// `density_kg_m3`: `2.6 Z^0.107` of Joss and Waldvogel (1970), good to about
/// 1 m/s, sped up in thin air after Foote and du Toit (1969).
#[must_use]
pub fn rain_fall_m_s(reflectivity: f64, density_kg_m3: f64) -> f64 {
    let thin = libm::pow(SEA_LEVEL_DENSITY_KG_M3 / density_kg_m3.max(0.05), 0.4);
    2.6 * libm::pow(reflectivity.max(0.0), 0.107) * thin
}

/// Speed at which the precipitation in `air`, echoing as `reflectivity`,
/// falls through it.
#[must_use]
pub fn fall_speed_m_s(air: &AtmosphereSample, reflectivity: f64) -> f64 {
    let liquid = liquid_share(air).unwrap_or(0.0);
    let rain = if liquid > 0.0 {
        rain_fall_m_s(reflectivity, air.density_kg_m3)
    } else {
        0.0
    };
    liquid * rain + (1.0 - liquid) * ICE_FALL_M_S
}

/// What the beam meets at one point.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Scatter {
    /// Equivalent reflectivity, `mm^6/m^3`.
    pub reflectivity: f64,
    /// One-way loss, dB per kilometre.
    pub loss_db_km: f64,
}

impl Scatter {
    /// Scatter of the precipitation in `air`. Ice echoes weakly and takes
    /// almost nothing out of the beam at these wavelengths, so only the liquid
    /// part attenuates.
    #[must_use]
    pub fn of_air(air: &AtmosphereSample, rain: &RainReflectivity, loss: &RainLoss) -> Self {
        let rate = air.weather.precip_rate_mm_h;
        let Some(liquid) = liquid_share(air) else {
            return Self::default();
        };
        if rate.is_nan() || rate <= TRACE_RATE_MM_H {
            return Self::default();
        }
        Self {
            reflectivity: rain.of_rate(rate) * (liquid + (1.0 - liquid) * ICE_ECHO_RATIO),
            loss_db_km: liquid * loss.db_km(rate),
        }
    }

    /// Between `self` and `other`, `t` of the way up from one to the other.
    /// Echo thins out by so many dB a kilometre, so its reflectivity runs
    /// straight in dB wherever both ends hold rain.
    #[must_use]
    pub fn toward(self, other: Self, t: f64) -> Self {
        let straight = |a: f64, b: f64| a + (b - a) * t;
        let (low, high) = (self.reflectivity, other.reflectivity);
        Self {
            reflectivity: if low > 0.0 && high > 0.0 && low != high {
                low * libm::pow(high / low, t)
            } else {
                straight(low, high)
            },
            loss_db_km: straight(self.loss_db_km, other.loss_db_km),
        }
    }
}
