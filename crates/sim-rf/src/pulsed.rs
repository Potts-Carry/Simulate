//! A pulsed transmitter, its antenna and its receiver.

use core::f64::consts::LN_2;

use glam::DVec3;
use sim_geo::{Geodetic, LocalFrame};
use world_propagation::SPEED_OF_LIGHT_M_S;

use crate::precipitation::attenuation_band_hz;
use crate::{Antenna, Band, RfError, RfScene, from_db, to_db};

#[cfg(test)]
mod tests;

/// Dielectric factor `|K|^2` of liquid water at centimetre wavelengths, which
/// radar reflectivity is referred to by convention.
const WATER_DIELECTRIC_FACTOR: f64 = 0.93;
/// Square metres cubed in one `mm^6/m^3`.
const REFLECTIVITY_UNIT_M3: f64 = 1.0e-18;

/// Two-way antenna response relative to its peak, `off_deg` from the axis of a
/// Gaussian beam `beamwidth_deg` wide that never falls under its side lobes.
#[must_use]
pub fn two_way_response(off_deg: f64, beamwidth_deg: f64, sidelobe: f64) -> f64 {
    let x = off_deg / beamwidth_deg;
    libm::exp(-8.0 * LN_2 * x * x).max(sidelobe * sidelobe)
}

/// What a pulsed radar sends, through what antenna, and how faint an echo it
/// hears.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PulsedRadar {
    /// Transmitter frequency, hertz.
    pub frequency_hz: f64,
    /// Peak transmitted power, watts.
    pub peak_power_w: f64,
    /// Pulse length, seconds.
    pub pulse_length_s: f64,
    /// Pulses transmitted per second.
    pub pulse_rate_hz: f64,
    /// One-way half-power beamwidth across the scan, degrees.
    pub horizontal_beamwidth_deg: f64,
    /// One-way half-power beamwidth in elevation, degrees.
    pub vertical_beamwidth_deg: f64,
    /// One-way level of the antenna away from its main beam, dB below the
    /// peak (negative).
    pub sidelobe_db: f64,
    /// Receiver noise referred to the antenna, dBm. A published minimum
    /// detectable signal stands for it: the echo that equals the noise.
    pub noise_power_dbm: f64,
}

impl PulsedRadar {
    /// Checks that every figure is one the model can use.
    pub fn validate(&self) -> Result<(), RfError> {
        let positive = "must be finite and positive";
        for (field, value) in [
            ("peak_power_w", self.peak_power_w),
            ("pulse_length_s", self.pulse_length_s),
            ("pulse_rate_hz", self.pulse_rate_hz),
        ] {
            RfError::unless(value.is_finite() && value > 0.0, field, value, positive)?;
        }
        for (field, value) in [
            ("horizontal_beamwidth_deg", self.horizontal_beamwidth_deg),
            ("vertical_beamwidth_deg", self.vertical_beamwidth_deg),
        ] {
            let usable = value > 0.0 && value <= 20.0;
            let requirement = "must be over 0 and at most 20 degrees";
            RfError::unless(usable, field, value, requirement)?;
        }
        RfError::unless(
            self.sidelobe_db.is_finite() && self.sidelobe_db < 0.0,
            "sidelobe_db",
            self.sidelobe_db,
            "must be finite and negative",
        )?;
        RfError::unless(
            self.noise_power_dbm.is_finite(),
            "noise_power_dbm",
            self.noise_power_dbm,
            "must be finite",
        )?;
        RfError::unless(
            attenuation_band_hz().contains(&self.frequency_hz),
            "frequency_hz",
            self.frequency_hz,
            "must lie in the band the rain attenuation table covers",
        )
    }

    /// Wavelength, metres.
    #[must_use]
    pub fn wavelength_m(&self) -> f64 {
        SPEED_OF_LIGHT_M_S / self.frequency_hz
    }

    /// Fastest radial speed that reads true, m/s. Faster ones wrap round to the
    /// other sign: from pulse to pulse the echo turns by over half a cycle.
    #[must_use]
    pub fn nyquist_m_s(&self) -> f64 {
        self.wavelength_m() * self.pulse_rate_hz / 4.0
    }

    /// Longest range whose echo is back before the next pulse leaves, metres.
    #[must_use]
    pub fn unambiguous_range_m(&self) -> f64 {
        SPEED_OF_LIGHT_M_S / (2.0 * self.pulse_rate_hz)
    }

    /// Peak antenna gain as a ratio, derived from the beamwidths: the gain of
    /// a Gaussian beam that loses nothing. A real antenna falls short of it by
    /// a decibel or two.
    #[must_use]
    pub fn peak_gain(&self) -> f64 {
        let solid =
            self.horizontal_beamwidth_deg.to_radians() * self.vertical_beamwidth_deg.to_radians();
        16.0 * LN_2 / solid
    }

    /// Length of the pulse in space, metres.
    #[must_use]
    pub fn pulse_span_m(&self) -> f64 {
        SPEED_OF_LIGHT_M_S * self.pulse_length_s
    }

    /// Echo power in watts from rain of reflectivity 1 `mm^6/m^3` filling the
    /// beam at 1 metre: the Probert-Jones weather radar equation without its
    /// range and loss terms.
    #[must_use]
    pub fn weather_constant_w_m2(&self) -> f64 {
        let gain = self.peak_gain();
        let wavelength = self.wavelength_m();
        let pi3 = core::f64::consts::PI.powi(3);
        pi3 * self.peak_power_w
            * gain
            * gain
            * self.horizontal_beamwidth_deg.to_radians()
            * self.vertical_beamwidth_deg.to_radians()
            * self.pulse_span_m()
            * WATER_DIELECTRIC_FACTOR
            * REFLECTIVITY_UNIT_M3
            / (1024.0 * LN_2 * wavelength * wavelength)
    }

    /// Echo power in watts from one square metre of radar cross section at 1
    /// metre: the point-target radar equation without its range and loss terms.
    #[must_use]
    pub fn target_constant_w_m2(&self) -> f64 {
        let gain = self.peak_gain();
        let wavelength = self.wavelength_m();
        let four_pi = 4.0 * core::f64::consts::PI;
        self.peak_power_w * gain * gain * wavelength * wavelength / four_pi.powi(3)
    }

    /// Receiver noise, watts.
    #[must_use]
    pub fn noise_power_w(&self) -> f64 {
        from_db(self.noise_power_dbm - 30.0)
    }

    /// The band its receiver is open to: as wide as its own pulse needs.
    #[must_use]
    pub fn band(&self) -> Band {
        Band {
            center_hz: self.frequency_hz,
            width_hz: 1.0 / self.pulse_length_s,
        }
    }

    /// Power that other transmitters put into the receiver, watts, with the antenna at
    /// `position`. `axis` points down the beam and `across` along its horizontal width, both
    /// unit vectors north-east-down. The side lobes let a strong transmitter in from
    /// everywhere.
    pub fn interference_w(
        &self,
        scene: RfScene<'_>,
        position: &Geodetic,
        axis: DVec3,
        across: DVec3,
    ) -> Result<f64, RfError> {
        if scene.emitters.is_empty() {
            return Ok(0.0);
        }
        let to_fixed = LocalFrame::at(position).ned_to_ecef();
        let (axis, across) = (to_fixed * axis, to_fixed * across);
        let peak_db = to_db(self.peak_gain());
        let received_mw = scene.interference_mw(
            &Antenna::Aloft(*position),
            &self.band(),
            self.noise_power_dbm,
            peak_db,
            |toward| peak_db + self.response_db(axis, across, toward),
        )?;
        Ok(1.0e-3 * received_mw)
    }

    /// One-way response toward `toward`, dB from the peak.
    fn response_db(&self, axis: DVec3, across: DVec3, toward: DVec3) -> f64 {
        let ahead = toward.dot(axis);
        let widths = |along: DVec3, beamwidth_deg: f64| {
            libm::atan2(toward.dot(along), ahead).to_degrees() / beamwidth_deg
        };
        let off = libm::hypot(
            widths(across, self.horizontal_beamwidth_deg),
            widths(axis.cross(across), self.vertical_beamwidth_deg),
        );
        0.5 * to_db(two_way_response(off, 1.0, from_db(self.sidelobe_db)))
    }
}
