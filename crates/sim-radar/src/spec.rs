//! What a scanning weather radar is built like.

use sim_rf::{PulsedRadar, RainReflectivity, RfError};
use sim_spacetime::TickSpan;

use crate::RadarError;

#[cfg(test)]
mod tests;

/// The fixed figures of one scanning weather radar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadarSpec {
    /// Transmitter, antenna and receiver.
    pub set: PulsedRadar,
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
            set: PulsedRadar {
                frequency_hz: 5.370e9,
                peak_power_w: 70.0e3,
                pulse_length_s: 6.0e-6,
                pulse_rate_hz: 200.0,
                horizontal_beamwidth_deg: 1.1,
                vertical_beamwidth_deg: 4.1,
                sidelobe_db: -25.0,
                noise_power_dbm: -109.0,
            },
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
        self.set.validate()?;
        let positive = "must be finite and positive";
        for (field, value) in [
            ("gate_m", self.gate_m),
            ("rain.coefficient", self.rain.coefficient),
            ("rain.exponent", self.rain.exponent),
        ] {
            RfError::unless(value.is_finite() && value > 0.0, field, value, positive)?;
        }
        for (field, value) in [
            ("tilt_limit_deg", self.tilt_limit_deg),
            ("stabilization_limit_deg", self.stabilization_limit_deg),
        ] {
            let usable = (0.0..=45.0).contains(&value);
            RfError::unless(usable, field, value, "must be 0 to 45 degrees")?;
        }
        let radials = f64::from(self.radials_per_turn);
        let divides = self.radials_per_turn > 0
            && self.turn_period > TickSpan::ZERO
            && self
                .turn_period
                .ticks_u128()
                .is_multiple_of(u128::from(self.radials_per_turn));
        RfError::unless(
            divides,
            "radials_per_turn",
            radials,
            "must divide the turn into whole clock ticks",
        )?;
        Ok(())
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
        (self.set.pulse_rate_hz * self.radial_period().as_seconds()).max(1.0)
    }
}
