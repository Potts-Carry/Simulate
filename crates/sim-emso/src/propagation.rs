//! Deterministic RF geometry, `world-propagation` path loss, radar equation, and detection math.
//!
//! All elementary transcendentals route through `sim_spacetime` portable math wrappers
//! so native and `wasm32-unknown-unknown` builds produce consistent results.

use core::f64::consts::{LOG10_E, PI};

use sim_geo::{Geodetic, LocalFrame, geodetic_to_ecef};
use sim_spacetime::{atan2, exp, ln, powf, sqrt};
use world_propagation::p526::{DEFAULT_EFFECTIVE_EARTH_RADIUS_M, SmoothEarth, TerminalPath};
use world_propagation::{
    Frequency, Ground, Loss, PathLoss, Polarisation, SPEED_OF_LIGHT_M_S, Signal,
};

use crate::EmsoError;

/// Minimum slant range clamped to avoid singular zero-distance path loss (metres).
pub const MIN_RANGE_M: f64 = 1.0;

/// Converts power in dBm to milliwatts using portable `powf`.
#[must_use]
pub fn dbm_to_mw(dbm: f64) -> f64 {
    powf(10.0, dbm * 0.1)
}

/// Converts positive power in milliwatts to dBm using portable `ln`.
#[must_use]
pub fn mw_to_dbm(mw: f64) -> f64 {
    let clamped = mw.max(1.0e-30);
    10.0 * log10_portable(clamped)
}

/// Base-10 logarithm routed through `sim_spacetime::ln`.
#[must_use]
pub fn log10_portable(x: f64) -> f64 {
    ln(x.max(1.0e-30)) * LOG10_E
}

/// Computes WGS84 straight-line slant range in metres between two geodetic positions.
#[must_use]
pub fn slant_range_m(a: &Geodetic, b: &Geodetic) -> f64 {
    let pa = geodetic_to_ecef(a);
    let pb = geodetic_to_ecef(b);
    let delta = pb - pa;
    sqrt(delta.x * delta.x + delta.y * delta.y + delta.z * delta.z)
}

/// Computes true-north azimuth bearing in degrees `[0.0, 360.0)` from `origin` to `target`.
#[must_use]
pub fn bearing_deg_true(origin: &Geodetic, target: &Geodetic) -> f64 {
    let frame = LocalFrame::at(origin);
    let delta_ecef = geodetic_to_ecef(target) - geodetic_to_ecef(origin);
    let enu = frame.ecef_to_enu_vector(delta_ecef);
    let rad = atan2(enu.x, enu.y);
    let deg = rad * (180.0 / PI);
    if deg < 0.0 { deg + 360.0 } else { deg }
}

/// Computes deterministic Friis free-space path loss in dB.
pub fn free_space_path_loss_db(range_m: f64, carrier_freq_hz: f64) -> Result<f64, EmsoError> {
    if !range_m.is_finite() || range_m <= 0.0 {
        return Err(EmsoError::InvalidParameter {
            parameter: "range_m",
            detail: String::from("range must be finite and positive"),
        });
    }
    if !carrier_freq_hz.is_finite() || carrier_freq_hz <= 0.0 {
        return Err(EmsoError::InvalidParameter {
            parameter: "carrier_freq_hz",
            detail: String::from("frequency must be finite and positive"),
        });
    }
    let eff_range = range_m.max(MIN_RANGE_M);
    let wavelength_m = SPEED_OF_LIGHT_M_S / carrier_freq_hz;
    let ratio = (4.0 * PI * eff_range) / wavelength_m;
    Ok(20.0 * log10_portable(ratio))
}

/// Computes total one-way path loss in dB combining free-space spreading with
/// `world-propagation` ITU-R P.526 smooth-Earth diffraction excess loss when applicable.
pub fn path_loss_db(tx: &Geodetic, rx: &Geodetic, carrier_freq_hz: f64) -> Result<f64, EmsoError> {
    let range_m = slant_range_m(tx, rx).max(MIN_RANGE_M);
    let fspl_db = free_space_path_loss_db(range_m, carrier_freq_hz)?;
    let freq = Frequency::from_hz(carrier_freq_hz)
        .map_err(|err| EmsoError::Propagation(err.to_string()))?;
    let tx_h = tx.height_m.max(1.0);
    let rx_h = rx.height_m.max(1.0);
    // Smooth-Earth excess loss is valid for terrestrial/low-altitude slant paths.
    if range_m > 100.0
        && tx_h <= 25_000.0
        && rx_h <= 25_000.0
        && let Ok(model) = SmoothEarth::new(DEFAULT_EFFECTIVE_EARTH_RADIUS_M, Ground::LAND)
    {
        let geometry = TerminalPath {
            tx_height_m: tx_h,
            rx_height_m: rx_h,
            distance_m: range_m,
        };
        let signal = Signal {
            frequency: freq,
            polarisation: Polarisation::Vertical,
        };
        if let Ok(excess) = model.path_loss(&geometry, &signal) {
            let excess_db = excess.loss_db();
            if excess_db.is_finite() {
                return Ok((fspl_db + excess_db.max(0.0)).max(fspl_db));
            }
        }
    }
    Ok(fspl_db)
}

/// Computes monostatic radar echo power received at the radar antenna in dBm.
///
/// Uses `P_rx = P_tx + 2*G_tx + 10*log10(lambda^2 * sigma / ((4*pi)^3 * R^4))`
/// plus optional excess diffraction loss beyond free space.
pub fn radar_echo_rx_power_dbm(
    tx_power_dbm: f64,
    antenna_gain_dbi: f64,
    carrier_freq_hz: f64,
    rcs_m2: f64,
    range_m: f64,
    one_way_excess_loss_db: f64,
) -> Result<f64, EmsoError> {
    if !rcs_m2.is_finite() || rcs_m2 <= 0.0 {
        return Err(EmsoError::InvalidParameter {
            parameter: "rcs_m2",
            detail: String::from("target RCS must be finite and positive"),
        });
    }
    let eff_range = range_m.max(MIN_RANGE_M);
    let wavelength_m = SPEED_OF_LIGHT_M_S / carrier_freq_hz;
    let num = wavelength_m * wavelength_m * rcs_m2;
    let four_pi = 4.0 * PI;
    let den = four_pi * four_pi * four_pi * eff_range * eff_range * eff_range * eff_range;
    let echo_factor_db = 10.0 * log10_portable(num / den);
    let two_way_excess = 2.0 * one_way_excess_loss_db.max(0.0);
    Ok(tx_power_dbm + 2.0 * antenna_gain_dbi + echo_factor_db - two_way_excess)
}

/// Thermal noise floor power in dBm for receiver `bandwidth_hz` and `noise_figure_db`.
#[must_use]
pub fn thermal_noise_dbm(bandwidth_hz: f64, noise_figure_db: f64) -> f64 {
    -174.0 + 10.0 * log10_portable(bandwidth_hz.max(1.0)) + noise_figure_db
}

/// Maps SINR margin relative to `min_snr_db` into a smooth detection probability in `[0.0, 1.0]`.
#[must_use]
pub fn detection_probability_from_sinr(sinr_db: f64, min_snr_db: f64) -> f64 {
    let margin = (sinr_db - min_snr_db).clamp(-40.0, 40.0);
    (1.0 / (1.0 + exp(-0.55 * margin))).clamp(0.0, 1.0)
}
