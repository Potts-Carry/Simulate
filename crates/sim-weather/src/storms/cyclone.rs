//! Tropical cyclone winds, pressure, rain bands and cloud columns.
//!
//! The spiral bands use the same phase as the volumetric renderer, so an aircraft meets
//! showers, bumps and rising air where the clouds stand and drier air in the gaps.

use glam::DVec3;
use sim_atmosphere::{CloudKind, CloudLayerSample, CloudSample, PrecipitationKind};
use sim_geo::{Geodetic, UtcTime};

use super::eval::advected_offset_m;
use super::{StormDelta, TropicalCyclone};
use crate::thermo::radar_dbz_from_precip;

/// Heaviest rain in the eyewall, mm/h.
const EYEWALL_RAIN_MM_H: f64 = 42.0;
/// Heaviest rain in a spiral band, mm/h.
const BAND_RAIN_MM_H: f64 = 17.0;
/// Height the falling ice melts at in the tropics, metres MSL.
const MELTING_LEVEL_M: f64 = 5_000.0;
/// Fall of the echo above it, dB per kilometre: a hurricane's updrafts are too weak to carry
/// large drops and ice far up, so its echo drops away steeply there (Cecil et al. 2002). The
/// rate itself is assumed.
const ECHO_FALL_DB_KM: f64 = 6.0;
/// Growth of the echo with the rain rate in hurricanes, `Z = 300 R^1.35` (Jorgensen and
/// Willis 1982).
const ECHO_PER_RAIN: f64 = 1.35;
/// How far past the outer radius the circulation dies away, as a share of that radius.
const CIRCULATION_SKIRT: f64 = 0.35;
/// Eddy dissipation rate at the radius of maximum wind, m^(2/3)/s.
const EYEWALL_EDR: f64 = 0.65;
/// Eddy dissipation rate in the core of a spiral band, m^(2/3)/s.
const BAND_EDR: f64 = 0.27;
/// Strongest eyewall updraft as a fraction of the peak wind.
const ASCENT_PER_WIND: f64 = 0.13;
/// Strongest updraft in a spiral band, m/s.
const BAND_ASCENT_M_S: f64 = 2.4;

pub(super) fn cyclone_cloud_layers(
    tc: &TropicalCyclone,
    pos: &Geodetic,
    utc: UtcTime,
) -> [Option<CloudLayerSample>; 2] {
    let (dn, de) = tc.offset_ne_m(pos, utc);
    let r = libm::hypot(dn, de);
    if r > tc.outer_radius_m {
        return [None; 2];
    }
    let wall_fraction = tc.eye_coverage(r);
    let low = tc.eye_cloud().and_then(|mut sample| {
        sample.layer.coverage *= (1.0 - wall_fraction) as f32;
        (sample.layer.coverage > 0.0).then_some(sample)
    });
    let elapsed_s = utc.unix_seconds() - tc.reference_utc_s;
    let deep = tc.deep_cover(dn, de, pos.height_m, elapsed_s);
    let cov = (wall_fraction * deep * 0.96) as f32;
    let wall = (cov > 0.05).then_some(CloudLayerSample {
        layer: CloudSample {
            coverage: cov,
            base_m: TropicalCyclone::BASE_M,
            top_m: TropicalCyclone::TOP_M,
            kind: CloudKind::Convective,
        },
        density_kg_m3: 0.001_8 * cov,
        ice_fraction: 0.45,
        precipitation_shaft: cov * 0.85,
        darkness: 0.80 * cov,
    });
    [low, wall]
}

impl TropicalCyclone {
    /// Lower edge of the eyewall cloud in metres MSL. Rain extends below it.
    pub const BASE_M: f32 = 450.0;

    /// Cloud top shared by the column model and the 3D eyewall, metres MSL.
    pub const TOP_M: f32 = 14_500.0;

    /// Warm, non-precipitating cumulus below the inversion. The sample
    /// specifies the full central cover and upper extent. The renderer and
    /// the column model taper it between 0.48 and 0.78 eyewall radii.
    #[must_use]
    pub fn eye_cloud(&self) -> Option<CloudLayerSample> {
        let coverage = self.eye_cloud_cover.clamp(0.0, 1.0);
        (coverage > 0.0).then_some(CloudLayerSample {
            layer: CloudSample {
                coverage,
                base_m: Self::BASE_M,
                top_m: 1_850.0,
                kind: CloudKind::Cumuliform,
            },
            density_kg_m3: 0.000_36,
            ice_fraction: 0.0,
            precipitation_shaft: 0.0,
            darkness: 0.0,
        })
    }

    fn eye_coverage(&self, radius_m: f64) -> f64 {
        let x = radius_m / self.radius_max_wind_m.max(1_000.0);
        let u = ((x - 0.48) / 0.30).clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    }

    /// Observer offset from the moving eye, in metres north and east.
    #[must_use]
    pub fn offset_ne_m(&self, pos: &Geodetic, utc: UtcTime) -> (f64, f64) {
        let [lat, lon] = self.eye_lat_lon;
        advected_offset_m(
            pos,
            lat,
            lon,
            self.reference_utc_s,
            self.motion_ned_m_s,
            utc,
        )
    }
}

pub(super) fn smoothstep(low: f64, high: f64, value: f64) -> f64 {
    let u = ((value - low) / (high - low)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

impl TropicalCyclone {
    /// Strength of the spiral rain bands (0 to 1) at an offset north and east of the eye.
    /// The two arms wind inwards and turn at 18% of the peak angular wind speed.
    fn band_strength(&self, north_m: f64, east_m: f64, height_m: f64, elapsed_s: f64) -> f64 {
        let rmw = self.radius_max_wind_m.max(1_000.0);
        let r = libm::hypot(north_m, east_m);
        let x = r / rmw;
        let outer =
            smoothstep(1.15, 1.75, x) * (1.0 - smoothstep(0.62, 0.94, r / self.outer_radius_m));
        if outer <= 0.0 {
            return 0.0;
        }
        let depth = f64::from(Self::TOP_M - Self::BASE_M);
        let h = ((height_m - f64::from(Self::BASE_M)) / depth).clamp(0.0, 1.0);
        let turn = 0.30 + 0.16 / x.max(1.98) * h * h;
        let turned = 0.18 * self.peak_wind_m_s / rmw * elapsed_s + turn;
        let sense = if self.northern_hemisphere { 1.0 } else { -1.0 };
        let theta = libm::atan2(north_m, east_m) * sense - turned;
        let spiral = theta + 3.4 * libm::log(x.max(0.5));
        let phase = spiral + 0.23 * libm::sin(theta - 0.5) + 0.36 * smoothstep(2.0, 4.7, x);
        let primary = smoothstep(-0.23, 0.96, libm::sin(phase));
        let secondary = smoothstep(0.08, 0.93, -libm::sin(phase + 0.72 * libm::sin(spiral)));
        outer * primary.max(0.77 * secondary)
    }

    /// Share of the sky (0 to 1) the deep cloud closes outside the eye: all of it under the
    /// eyewall and in a band, and in the gaps the high shield, thinning to the storm's edge.
    fn deep_cover(&self, north_m: f64, east_m: f64, height_m: f64, elapsed_s: f64) -> f64 {
        let r = libm::hypot(north_m, east_m);
        let x = r / self.radius_max_wind_m.max(1_000.0);
        let shield = (1.0 - r / self.outer_radius_m).clamp(0.0, 1.0);
        let wall = 1.0 - smoothstep(1.8, 2.6, x);
        let band = self.band_strength(north_m, east_m, height_m, elapsed_s);
        shield.max(wall).max(smoothstep(0.10, 0.60, band))
    }

    /// Vertical air speed (positive upwards) from the eyewall's convective cells and the
    /// bands. Cells a few kilometres apart leave sinking air between the updraft cores.
    fn ascent_m_s(&self, r: f64, theta: f64, eyewall: f64, band: f64) -> f64 {
        let cells =
            0.60 * libm::sin(r / 1_150.0 + 4.0 * theta) + 0.40 * libm::sin(r / 430.0 - 7.0 * theta);
        let wall = ASCENT_PER_WIND * self.peak_wind_m_s * eyewall * (0.28 + 0.72 * cells);
        wall + BAND_ASCENT_M_S * band * (0.45 + 0.55 * cells)
    }
}

/// Share of the surface rain that falls at `height_m`: all of it up to the melting level,
/// then ever less.
fn rain_aloft(height_m: f64) -> f64 {
    let above_km = (height_m - MELTING_LEVEL_M).max(0.0) * 1.0e-3;
    libm::pow(10.0, -0.1 * ECHO_FALL_DB_KM * above_km / ECHO_PER_RAIN)
}

/// Holland gradient wind and pressure, and the mass field aloft.
pub(super) fn apply_cyclone(
    tc: &TropicalCyclone,
    pos: &Geodetic,
    utc: UtcTime,
    out: &mut StormDelta,
) {
    let (dn, de) = tc.offset_ne_m(pos, utc);
    let r = libm::hypot(dn, de);
    // The circulation has no edge of its own: past the storm's radius it blends into the
    // air around it.
    let edge = tc.outer_radius_m;
    let within = 1.0 - smoothstep(edge, edge * (1.0 + CIRCULATION_SKIRT), r);
    if within <= 0.0 || pos.height_m > 18_000.0 {
        return;
    }
    let rmw = tc.radius_max_wind_m.max(1_000.0);
    let ratio = (rmw / r.max(100.0)).powf(tc.holland_b);
    let exp_term = libm::exp(-ratio);
    let dp = -tc.pressure_drop_pa * (1.0 - exp_term) * within;
    let alt_decay = (1.0 - pos.height_m / 18_000.0).clamp(0.0, 1.0);
    let v_tan = tc.peak_wind_m_s
        * libm::sqrt((ratio * exp_term * std::f64::consts::E).clamp(0.0, 1.5))
        * (0.75 + 0.25 * alt_decay)
        * within;
    let dir_sign = if tc.northern_hemisphere { 1.0 } else { -1.0 };
    let (ur, er) = if r > 1.0 {
        (dn / r, de / r)
    } else {
        (0.0, 0.0)
    };
    // Viewed from above, a northern cyclone blows north at its eastern edge.
    let t_n = er * dir_sign;
    let t_e = -ur * dir_sign;
    let inflow = 0.25 * (1.0 - (pos.height_m / 1_500.0).clamp(0.0, 1.0));
    out.wind_ned_m_s += DVec3::new(
        (t_n - ur * inflow) * v_tan,
        (t_e - er * inflow) * v_tan,
        0.0,
    );
    out.pressure_delta_pa += dp * alt_decay;
    out.temp_delta_k += 6.0 * (1.0 - exp_term) * alt_decay * within;
    if r <= edge {
        apply_convection(tc, pos, (dn, de), utc, out);
    }
}

/// Rain, turbulence, vertical motion and radar return of the eyewall and spiral bands.
fn apply_convection(
    tc: &TropicalCyclone,
    pos: &Geodetic,
    (dn, de): (f64, f64),
    utc: UtcTime,
    out: &mut StormDelta,
) {
    // The pressure field and circulation extend above the cloud deck.
    // Taper the precipitation, radar return and convective turbulence
    // over the last 10% of the tower, leaving the wind intact aloft.
    let top = f64::from(TropicalCyclone::TOP_M);
    if pos.height_m >= top {
        return;
    }
    let r = libm::hypot(dn, de);
    let rmw = tc.radius_max_wind_m.max(1_000.0);
    let cap = ((top - pos.height_m) / (0.1 * top)).clamp(0.0, 1.0);
    let eyewall = libm::exp(-((r - rmw) / (0.6 * rmw)).powi(2)) * tc.eye_coverage(r) * cap;
    let elapsed_s = utc.unix_seconds() - tc.reference_utc_s;
    let band = tc.band_strength(dn, de, pos.height_m, elapsed_s) * cap;
    out.turbulence_edr = out
        .turbulence_edr
        .max(EYEWALL_EDR * eyewall)
        .max(BAND_EDR * band);
    // Vertical motion vanishes at the sea surface.
    let clear_of_sea = (pos.height_m / 1_000.0).clamp(0.0, 1.0);
    out.wind_ned_m_s.z -= tc.ascent_m_s(r, libm::atan2(dn, de), eyewall, band) * clear_of_sea;
    // Showers fall from the core of a band and thin to drizzle at its edges.
    // The eyewall leans outwards, so its rain stops where the wall's foot meets the eye.
    let foot = smoothstep(0.58, 0.74, r / rmw);
    let rain = (EYEWALL_RAIN_MM_H * eyewall * foot)
        .max(BAND_RAIN_MM_H * smoothstep(0.35, 1.0, band))
        * rain_aloft(pos.height_m);
    if rain > out.precip_rate_mm_h {
        out.precip_rate_mm_h = rain;
        out.precip_kind = PrecipitationKind::Rain;
    }
    out.radar_dbz = out.radar_dbz.max(radar_dbz_from_precip(
        PrecipitationKind::Rain,
        rain,
        0.0014 * rain / EYEWALL_RAIN_MM_H,
        0.0,
    ));
}
