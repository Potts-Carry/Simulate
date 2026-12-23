//! What a radar set is built like.

use core::f64::consts::LN_2;

use sim_spacetime::TickSpan;
use world_propagation::SPEED_OF_LIGHT_M_S;

use crate::precipitation::{RainReflectivity, attenuation_band_hz};
use crate::{RadarError, precipitation};

#[cfg(test)]
mod tests;

/// Dielectric factor `|K|^2` of liquid water at centimetre wavelengths, which
/// radar reflectivity is referred to by convention.
const WATER_DIELECTRIC_FACTOR: f64 = 0.93;
/// Square metres cubed in one `mm^6/m^3`.
const REFLECTIVITY_UNIT_M3: f64 = 1.0e-18;

/// The fixed figures of one scanning weather radar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadarSpec {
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
    /// Length of one range gate, metres.
    pub gate_m: f64,
    /// Radials in one turn of the antenna.
    pub radials_per_turn: u32,
    /// Time of one turn.
    pub turn_period: TickSpan,
    /// Largest antenna tilt either way, degrees.
    pub tilt_limit_deg: f64,
    /// Pitch and roll the antenna mount can take out, degrees.
    pub stabilization_limit_deg: f64,
    /// How the rain this radar looks at scatters.
    pub rain: RainReflectivity,
}

impl RadarSpec {
    /// The C-band radar in the belly radome of NOAA's WP-3D Orions.
    ///
    /// Wavelength, both beamwidths, the 750 m gate, two turns a minute and the
    /// hurricane rain relation are as H. Jiang's rain rate validation study
    /// (University of Utah, ch. 2) gives them, citing Jorgensen (1984).
    /// Frequency, 70 kW, 6 us, 200 pulses a second and -109 dBm are NOAA's
    /// Hurricane Research Division figures; NASA's TCSP data guide prints
    /// -102 dBm. Published stabilisation limits are 10 and 5 degrees; the
    /// wider one is taken.
    ///
    /// Assumed, for want of a published figure: side lobes 25 dB down, a tilt
    /// limit of 10 degrees and horizontal polarisation.
    #[must_use]
    pub const fn wp3d_lower_fuselage() -> Self {
        Self {
            frequency_hz: 5.370e9,
            peak_power_w: 70.0e3,
            pulse_length_s: 6.0e-6,
            pulse_rate_hz: 200.0,
            horizontal_beamwidth_deg: 1.1,
            vertical_beamwidth_deg: 4.1,
            sidelobe_db: -25.0,
            noise_power_dbm: -109.0,
            gate_m: 750.0,
            radials_per_turn: 360,
            turn_period: TickSpan::from_seconds_and_subsec_ticks(30, 0),
            tilt_limit_deg: 10.0,
            stabilization_limit_deg: 10.0,
            rain: RainReflectivity::HURRICANE,
        }
    }

    /// Checks that every figure is one the model can use.
    pub fn validate(&self) -> Result<(), RadarError> {
        let positive = "must be finite and positive";
        for (field, value) in [
            ("frequency_hz", self.frequency_hz),
            ("peak_power_w", self.peak_power_w),
            ("pulse_length_s", self.pulse_length_s),
            ("pulse_rate_hz", self.pulse_rate_hz),
            ("gate_m", self.gate_m),
            ("rain.coefficient", self.rain.coefficient),
            ("rain.exponent", self.rain.exponent),
        ] {
            require(value.is_finite() && value > 0.0, field, value, positive)?;
        }
        for (field, value) in [
            ("horizontal_beamwidth_deg", self.horizontal_beamwidth_deg),
            ("vertical_beamwidth_deg", self.vertical_beamwidth_deg),
        ] {
            let usable = value > 0.0 && value <= 20.0;
            require(
                usable,
                field,
                value,
                "must be over 0 and at most 20 degrees",
            )?;
        }
        for (field, value) in [
            ("tilt_limit_deg", self.tilt_limit_deg),
            ("stabilization_limit_deg", self.stabilization_limit_deg),
        ] {
            let usable = (0.0..=45.0).contains(&value);
            require(usable, field, value, "must be 0 to 45 degrees")?;
        }
        require(
            self.sidelobe_db.is_finite() && self.sidelobe_db < 0.0,
            "sidelobe_db",
            self.sidelobe_db,
            "must be finite and negative",
        )?;
        require(
            self.noise_power_dbm.is_finite(),
            "noise_power_dbm",
            self.noise_power_dbm,
            "must be finite",
        )?;
        require(
            attenuation_band_hz().contains(&self.frequency_hz),
            "frequency_hz",
            self.frequency_hz,
            "must lie in the band the rain attenuation table covers",
        )?;
        let radials = f64::from(self.radials_per_turn);
        let divides = self.radials_per_turn > 0
            && self.turn_period > TickSpan::ZERO
            && self
                .turn_period
                .ticks_u128()
                .is_multiple_of(u128::from(self.radials_per_turn));
        require(
            divides,
            "radials_per_turn",
            radials,
            "must divide the turn into whole clock ticks",
        )
    }

    /// Wavelength, metres.
    #[must_use]
    pub fn wavelength_m(&self) -> f64 {
        SPEED_OF_LIGHT_M_S / self.frequency_hz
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

    /// Clock ticks between radials.
    #[must_use]
    pub fn radial_period(&self) -> TickSpan {
        TickSpan::from_ticks_u128(
            self.turn_period.ticks_u128() / u128::from(self.radials_per_turn.max(1)),
        )
    }

    /// Pulses averaged into one radial, at least one.
    ///
    /// Rain shuffles itself within a few milliseconds at centimetre
    /// wavelengths, so pulses 5 ms apart count as independent looks.
    #[must_use]
    pub fn looks_per_radial(&self) -> f64 {
        (self.pulse_rate_hz * self.radial_period().as_seconds()).max(1.0)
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
        precipitation::from_db(self.noise_power_dbm - 30.0)
    }
}

fn require(
    holds: bool,
    field: &'static str,
    value: f64,
    requirement: &'static str,
) -> Result<(), RadarError> {
    if holds {
        return Ok(());
    }
    Err(RadarError::InvalidSpec {
        field,
        value,
        requirement,
    })
}
