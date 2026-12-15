use glam::DVec3;
use sim_atmosphere::{CloudKind, CloudLayerSample, CloudSample, PrecipitationKind};
use sim_geo::{Geodetic, UtcTime};

use super::{
    ConvectiveCell, DustStorm, Microburst, SquallLine, StormDelta, StormLifecycle, TropicalCyclone,
    WeatherPhenomenon,
};
use crate::thermo::radar_dbz_from_precip;

/// Evaluates all `phenomena` at `(pos, utc, ambient_temp_k)`.
#[must_use]
pub fn evaluate_phenomena(
    phenomena: &[WeatherPhenomenon],
    pos: &Geodetic,
    utc: UtcTime,
    ambient_temp_k: f64,
) -> StormDelta {
    let mut out = StormDelta::default();
    for p in phenomena {
        match p {
            WeatherPhenomenon::ConvectiveCell(c) => {
                apply_convective_cell(c, pos, utc, ambient_temp_k, &mut out);
            }
            WeatherPhenomenon::SquallLine(s) => {
                apply_squall_line(s, pos, utc, ambient_temp_k, &mut out);
            }
            WeatherPhenomenon::Microburst(m) => {
                apply_microburst(m, pos, utc, &mut out);
            }
            WeatherPhenomenon::TropicalCyclone(tc) => {
                apply_cyclone(tc, pos, utc, &mut out);
            }
            WeatherPhenomenon::DustStorm(d) => {
                apply_dust_storm(d, pos, utc, &mut out);
            }
        }
    }
    out
}

impl WeatherPhenomenon {
    /// The feature's most extensive local cloud layer.
    #[must_use]
    pub fn cloud_layer(&self, pos: &Geodetic, utc: UtcTime) -> Option<CloudLayerSample> {
        self.cloud_layers(pos, utc)
            .max_by(|a, b| a.layer.coverage.total_cmp(&b.layer.coverage))
    }

    /// Local column contributions, including both low cumulus and deep
    /// convection where the moving eye meets its wall.
    pub fn cloud_layers(
        &self,
        pos: &Geodetic,
        utc: UtcTime,
    ) -> impl Iterator<Item = CloudLayerSample> {
        match self {
            Self::ConvectiveCell(c) => [cell_cloud_layer(c, pos, utc), None],
            Self::SquallLine(s) => [squall_cloud_layer(s, pos, utc), None],
            Self::TropicalCyclone(tc) => cyclone_cloud_layers(tc, pos, utc),
            Self::Microburst(_) | Self::DustStorm(_) => [None; 2],
        }
        .into_iter()
        .flatten()
    }
}

fn cell_cloud_layer(c: &ConvectiveCell, pos: &Geodetic, utc: UtcTime) -> Option<CloudLayerSample> {
    let (dn, de) = c.offset_ne_m(pos, utc);
    let r = libm::hypot(dn, de);
    if r > c.core_radius_m * 2.5 {
        return None;
    }
    let cov = libm::exp(-(r / (c.core_radius_m * 1.4)).powi(2)) as f32;
    Some(CloudLayerSample {
        layer: CloudSample {
            coverage: cov.clamp(0.1, 1.0),
            base_m: c.base_m as f32,
            top_m: c.top_m as f32,
            kind: CloudKind::Convective,
        },
        density_kg_m3: (c.peak_lwc_kg_m3 as f32) * cov,
        ice_fraction: 0.55,
        precipitation_shaft: cov,
        darkness: 0.85 * cov,
    })
}

fn squall_cloud_layer(s: &SquallLine, pos: &Geodetic, utc: UtcTime) -> Option<CloudLayerSample> {
    let dist = squall_distance_m(s, pos, utc);
    if dist > s.half_width_m * 3.0 {
        return None;
    }
    let cov = libm::exp(-(dist / (s.half_width_m * 1.5)).powi(2)) as f32;
    Some(CloudLayerSample {
        layer: CloudSample {
            coverage: cov.clamp(0.15, 1.0),
            base_m: s.base_m as f32,
            top_m: s.top_m as f32,
            kind: CloudKind::Convective,
        },
        density_kg_m3: 0.001_6 * cov,
        ice_fraction: 0.5,
        precipitation_shaft: cov,
        darkness: 0.82 * cov,
    })
}

fn cyclone_cloud_layers(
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
    let outer_fade = (1.0 - r / tc.outer_radius_m).clamp(0.0, 1.0);
    let cov = (wall_fraction * outer_fade * 0.96) as f32;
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

impl ConvectiveCell {
    /// Observer offset from the moving updraft centre, in metres north and east.
    #[must_use]
    pub fn offset_ne_m(&self, pos: &Geodetic, utc: UtcTime) -> (f64, f64) {
        advected_offset_m(
            pos,
            self.center_lat_deg,
            self.center_lon_deg,
            self.reference_utc_s,
            self.velocity_ned_m_s,
            utc,
        )
    }
}

fn advected_offset_m(
    pos: &Geodetic,
    lat0_deg: f64,
    lon0_deg: f64,
    ref_utc_s: f64,
    vel_ned: [f64; 3],
    utc: UtcTime,
) -> (f64, f64) {
    let dt = utc.unix_seconds() - ref_utc_s;
    let lat_rad = lat0_deg.to_radians();
    let cos_lat = libm::cos(lat_rad).abs().max(0.1);
    let c_lat = lat0_deg + vel_ned[0] * dt / 111_320.0;
    let c_lon = lon0_deg + vel_ned[1] * dt / (111_320.0 * cos_lat);
    let dn = (pos.lat_rad.to_degrees() - c_lat) * 111_320.0;
    let d_lon = (pos.lon_rad.to_degrees() - c_lon + 180.0).rem_euclid(360.0) - 180.0;
    let de = d_lon * 111_320.0 * cos_lat;
    (dn, de)
}

fn convective_vertical_profile(height_m: f64, c: &ConvectiveCell) -> f64 {
    if height_m < c.base_m {
        1.0
    } else if height_m <= c.top_m {
        let span = (c.top_m - c.base_m).max(500.0);
        libm::sin(std::f64::consts::PI * ((height_m - c.base_m) / span).clamp(0.0, 1.0)).max(0.25)
    } else {
        (1.0 - (height_m - c.top_m) / 1_500.0).clamp(0.0, 1.0)
    }
}

fn convective_precip_kind(
    hail_intensity: f64,
    horiz: f64,
    ambient_temp_k: f64,
) -> PrecipitationKind {
    if hail_intensity > 0.35 && horiz > 0.5 {
        PrecipitationKind::Hail
    } else if ambient_temp_k < 271.15 {
        PrecipitationKind::SnowPellets
    } else {
        PrecipitationKind::Rain
    }
}

fn apply_convective_cell(
    c: &ConvectiveCell,
    pos: &Geodetic,
    utc: UtcTime,
    ambient_temp_k: f64,
    out: &mut StormDelta,
) {
    let (dn, de) = c.offset_ne_m(pos, utc);
    let r = libm::hypot(dn, de);
    if r > c.core_radius_m * 3.2 || pos.height_m > c.top_m + 1_500.0 {
        return;
    }
    let horiz = libm::exp(-(r / c.core_radius_m).powi(2));
    let intensity = horiz * convective_vertical_profile(pos.height_m, c);
    let w_draft = match c.lifecycle {
        StormLifecycle::ToweringCumulus => -c.peak_updraft_m_s * intensity,
        StormLifecycle::Mature if r < 0.55 * c.core_radius_m => -c.peak_updraft_m_s * intensity,
        StormLifecycle::Mature => c.peak_downdraft_m_s * intensity,
        StormLifecycle::Dissipating => c.peak_downdraft_m_s * 0.65 * intensity,
    };
    let outflow = if r > 1.0 && pos.height_m < 1_500.0 {
        14.0 * horiz * (1.0 - pos.height_m / 1_500.0)
    } else {
        0.0
    };
    let (dir_n, dir_e) = if r > 1.0 {
        (dn / r, de / r)
    } else {
        (0.0, 0.0)
    };
    out.wind_ned_m_s += DVec3::new(dir_n * outflow, dir_e * outflow, w_draft);
    out.gust_ned_m_s += DVec3::new(dir_n * 8.0 * horiz, dir_e * 8.0 * horiz, 0.0);
    out.turbulence_edr = out.turbulence_edr.max(0.65 * intensity);
    if pos.height_m >= c.base_m && pos.height_m <= c.top_m {
        let freeze_frac = ((273.15 - ambient_temp_k) / 25.0).clamp(0.0, 1.0);
        out.lwc_kg_m3 += c.peak_lwc_kg_m3 * intensity * (1.0 - 0.7 * freeze_frac);
        out.iwc_kg_m3 += c.peak_lwc_kg_m3 * intensity * freeze_frac;
    }
    let rate = c.peak_precip_mm_h * horiz;
    if rate > out.precip_rate_mm_h {
        out.precip_rate_mm_h = rate;
        out.precip_kind = convective_precip_kind(c.hail_intensity, horiz, ambient_temp_k);
    }
    out.radar_dbz = out.radar_dbz.max(radar_dbz_from_precip(
        out.precip_kind,
        rate,
        out.lwc_kg_m3,
        out.iwc_kg_m3,
    ));
    out.lightning_flash_rate = out
        .lightning_flash_rate
        .max(c.lightning_flash_rate_per_min * horiz);
    out.cape_j_kg = out.cape_j_kg.max(2_200.0 * horiz);
    out.temp_delta_k -= 4.5 * horiz * (1.0 - (pos.height_m / 2_000.0).clamp(0.0, 1.0));
}

fn squall_distance_m(s: &SquallLine, pos: &Geodetic, utc: UtcTime) -> f64 {
    let dt = utc.unix_seconds() - s.reference_utc_s;
    let cos_lat = libm::cos(pos.lat_rad).abs().max(0.1);
    let shift_lat = s.velocity_ned_m_s[0] * dt / 111_320.0;
    let shift_lon = s.velocity_ned_m_s[1] * dt / (111_320.0 * cos_lat);
    let ax = (s.start_lat_lon[1] + shift_lon - pos.lon_rad.to_degrees()) * 111_320.0 * cos_lat;
    let ay = (s.start_lat_lon[0] + shift_lat - pos.lat_rad.to_degrees()) * 111_320.0;
    let bx = (s.end_lat_lon[1] + shift_lon - pos.lon_rad.to_degrees()) * 111_320.0 * cos_lat;
    let by = (s.end_lat_lon[0] + shift_lat - pos.lat_rad.to_degrees()) * 111_320.0;
    let abx = bx - ax;
    let aby = by - ay;
    let len2 = (abx * abx + aby * aby).max(1.0);
    let t = (-(ax * abx + ay * aby) / len2).clamp(0.0, 1.0);
    libm::hypot(ax + t * abx, ay + t * aby)
}

fn apply_squall_line(
    s: &SquallLine,
    pos: &Geodetic,
    utc: UtcTime,
    ambient_temp_k: f64,
    out: &mut StormDelta,
) {
    let dist = squall_distance_m(s, pos, utc);
    if dist > s.half_width_m * 3.0 || pos.height_m > s.top_m + 1_000.0 {
        return;
    }
    let w = libm::exp(-(dist / s.half_width_m).powi(2));
    let prop = DVec3::from_array(s.velocity_ned_m_s).normalize_or_zero();
    out.wind_ned_m_s += prop * (s.gust_front_m_s * w);
    out.gust_ned_m_s += prop * (0.45 * s.gust_front_m_s * w);
    out.turbulence_edr = out.turbulence_edr.max(0.55 * w);
    out.pressure_delta_pa += 220.0 * w;
    out.temp_delta_k -= 5.0 * w * (1.0 - (pos.height_m / 2_500.0).clamp(0.0, 1.0));
    if pos.height_m >= s.base_m && pos.height_m <= s.top_m {
        out.lwc_kg_m3 += 0.0012 * w;
    }
    let rate = s.peak_precip_mm_h * w;
    if rate > out.precip_rate_mm_h {
        out.precip_rate_mm_h = rate;
        out.precip_kind = if ambient_temp_k < 271.15 {
            PrecipitationKind::Snow
        } else {
            PrecipitationKind::Rain
        };
    }
    out.radar_dbz = out.radar_dbz.max(radar_dbz_from_precip(
        out.precip_kind,
        rate,
        out.lwc_kg_m3,
        out.iwc_kg_m3,
    ));
    out.lightning_flash_rate = out
        .lightning_flash_rate
        .max(s.lightning_flash_rate_per_min * w);
    out.cape_j_kg = out.cape_j_kg.max(1_850.0 * w);
}

fn apply_microburst(m: &Microburst, pos: &Geodetic, utc: UtcTime, out: &mut StormDelta) {
    let age = utc.unix_seconds() - m.reference_utc_s;
    if age < 0.0 || age > m.duration_s || pos.height_m > m.top_m {
        return;
    }
    let pulse = libm::sin(std::f64::consts::PI * (age / m.duration_s)).clamp(0.0, 1.0);
    let (dn, de) = advected_offset_m(
        pos,
        m.center_lat_lon[0],
        m.center_lat_lon[1],
        m.reference_utc_s,
        [0.0; 3],
        utc,
    );
    let r = libm::hypot(dn, de);
    if r > m.radius_m * 3.0 {
        return;
    }
    let r_norm = r / m.radius_m.max(50.0);
    let z = pos.height_m.max(1.0);
    let radial_shape = r_norm * libm::exp((1.0 - r_norm * r_norm) * 0.5);
    let vert_outflow = libm::exp(-z / 200.0) - libm::exp(-z / 50.0);
    let v_rad = m.peak_outflow_m_s * pulse * radial_shape * vert_outflow.max(0.0) * 1.6;
    let v_down = m.peak_downdraft_m_s
        * pulse
        * libm::exp(-(r_norm * r_norm))
        * (z / (z + 80.0))
        * (1.0 - (z / m.top_m).clamp(0.0, 1.0));
    let (dir_n, dir_e) = if r > 1.0 {
        (dn / r, de / r)
    } else {
        (0.0, 0.0)
    };
    out.wind_ned_m_s += DVec3::new(dir_n * v_rad, dir_e * v_rad, v_down);
    out.turbulence_edr = out
        .turbulence_edr
        .max(0.75 * pulse * libm::exp(-0.5 * r_norm));
    if m.rain_rate_mm_h > out.precip_rate_mm_h {
        out.precip_rate_mm_h = m.rain_rate_mm_h * pulse * libm::exp(-r_norm * r_norm);
        out.precip_kind = PrecipitationKind::Rain;
    }
}

fn apply_cyclone(tc: &TropicalCyclone, pos: &Geodetic, utc: UtcTime, out: &mut StormDelta) {
    let (dn, de) = tc.offset_ne_m(pos, utc);
    let r = libm::hypot(dn, de);
    if r > tc.outer_radius_m || pos.height_m > 18_000.0 {
        return;
    }
    let rmw = tc.radius_max_wind_m.max(1_000.0);
    let ratio = (rmw / r.max(100.0)).powf(tc.holland_b);
    let exp_term = libm::exp(-ratio);
    let dp = -tc.pressure_drop_pa * (1.0 - exp_term);
    let alt_decay = (1.0 - pos.height_m / 18_000.0).clamp(0.0, 1.0);
    let v_tan = tc.peak_wind_m_s
        * libm::sqrt((ratio * exp_term * std::f64::consts::E).clamp(0.0, 1.5))
        * (0.75 + 0.25 * alt_decay);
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
    out.temp_delta_k += 6.0 * (1.0 - exp_term) * alt_decay;
    // The pressure field and circulation extend above the cloud deck.
    // Taper the eyewall precipitation, radar return and convective turbulence
    // over the last 10% of the tower, leaving the wind intact aloft.
    let top = f64::from(TropicalCyclone::TOP_M);
    if pos.height_m >= top {
        return;
    }
    let cap = ((top - pos.height_m) / (0.1 * top)).clamp(0.0, 1.0);
    let eyewall_band = libm::exp(-((r - rmw) / (0.6 * rmw)).powi(2)) * tc.eye_coverage(r) * cap;
    out.turbulence_edr = out.turbulence_edr.max(0.65 * eyewall_band);
    let rain = 42.0 * eyewall_band;
    if rain > out.precip_rate_mm_h {
        out.precip_rate_mm_h = rain;
        out.precip_kind = PrecipitationKind::Rain;
    }
    out.radar_dbz = out.radar_dbz.max(radar_dbz_from_precip(
        PrecipitationKind::Rain,
        rain,
        0.0014 * eyewall_band,
        0.0,
    ));
}

fn apply_dust_storm(d: &DustStorm, pos: &Geodetic, utc: UtcTime, out: &mut StormDelta) {
    let (dn, de) = advected_offset_m(
        pos,
        d.center_lat_lon[0],
        d.center_lat_lon[1],
        d.reference_utc_s,
        d.velocity_ned_m_s,
        utc,
    );
    let r = libm::hypot(dn, de);
    if r > d.radius_m * 1.5 || pos.height_m > d.top_m {
        return;
    }
    let w = libm::exp(-(r / d.radius_m).powi(2)) * (1.0 - pos.height_m / d.top_m).clamp(0.0, 1.0);
    let prop = DVec3::from_array(d.velocity_ned_m_s).normalize_or_zero();
    out.wind_ned_m_s += prop * (d.gust_m_s * w);
    out.aerosol_od += d.peak_optical_depth * w;
    out.turbulence_edr = out.turbulence_edr.max(0.32 * w);
    if w > 0.2 {
        out.precip_kind = PrecipitationKind::Dust;
        out.precip_rate_mm_h = out.precip_rate_mm_h.max(3.5 * w);
    }
}
