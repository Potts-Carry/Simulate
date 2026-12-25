//! What a pulsed radio altimeter is built like.

use core::f64::consts::PI;

use sim_rf::{Band, RfError, from_db};
use sim_spacetime::TickSpan;
use world_propagation::SPEED_OF_LIGHT_M_S;

use super::MEMORY;
use crate::RadarError;

/// Metres in 5,000 feet.
const FIVE_THOUSAND_FEET_M: f64 = 1_524.0;

/// The fixed figures of one pulsed radio altimeter and its installation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AltimeterSpec {
    /// Transmitter frequency, hertz.
    pub frequency_hz: f64,
    /// Peak transmitted power, watts.
    pub peak_power_w: f64,
    /// Pulse length, seconds.
    pub pulse_length_s: f64,
    /// Peak gain of the transmitting antenna and of the receiving one, dBi.
    pub antenna_gain_dbi: f64,
    /// One-way half-power beamwidth, degrees.
    pub beamwidth_deg: f64,
    /// Loss in the cable between the set and either antenna, dB.
    pub cable_loss_db: f64,
    /// Faintest echo the set tracks, dBm.
    pub sensitivity_dbm: f64,
    /// Greatest height reported, metres.
    pub max_height_m: f64,
    /// Echo range with the wheels just touching level ground, metres, which the
    /// installation is set to report as zero.
    pub zero_range_m: f64,
    /// How long the last height is held once the echo fades.
    pub memory: TickSpan,
}

impl AltimeterSpec {
    /// The pulsed set that Recommendation ITU-R M.2059 lists as radio altimeter A4: 100 W
    /// in 130 ns pulses, heard down to -95 dBm through 35 degree antennas, reporting to
    /// 5,000 feet. It is installed to read zero at `zero_range_m`.
    ///
    /// Assumed, for want of a published figure: one second of memory.
    #[must_use]
    pub const fn pulsed_a4(zero_range_m: f64) -> Self {
        Self {
            frequency_hz: 4.300e9,
            peak_power_w: 100.0,
            pulse_length_s: 130.0e-9,
            antenna_gain_dbi: 13.0,
            beamwidth_deg: 35.0,
            cable_loss_db: 6.0,
            sensitivity_dbm: -95.0,
            max_height_m: FIVE_THOUSAND_FEET_M,
            zero_range_m,
            memory: MEMORY,
        }
    }

    /// Checks that every figure is one the model can use.
    pub fn validate(&self) -> Result<(), RadarError> {
        let positive = "must be finite and positive";
        for (field, value) in [
            ("frequency_hz", self.frequency_hz),
            ("peak_power_w", self.peak_power_w),
            ("pulse_length_s", self.pulse_length_s),
            ("max_height_m", self.max_height_m),
        ] {
            RfError::unless(value.is_finite() && value > 0.0, field, value, positive)?;
        }
        for (field, value) in [
            ("cable_loss_db", self.cable_loss_db),
            ("zero_range_m", self.zero_range_m),
        ] {
            let usable = value.is_finite() && value >= 0.0;
            RfError::unless(usable, field, value, "must be finite and not negative")?;
        }
        for (field, value) in [
            ("antenna_gain_dbi", self.antenna_gain_dbi),
            ("sensitivity_dbm", self.sensitivity_dbm),
        ] {
            RfError::unless(value.is_finite(), field, value, "must be finite")?;
        }
        let usable = (20.0..=90.0).contains(&self.beamwidth_deg);
        let requirement = "must be 20 to 90 degrees, wide enough to see the ground in a bank";
        Ok(RfError::unless(
            usable,
            "beamwidth_deg",
            self.beamwidth_deg,
            requirement,
        )?)
    }

    /// Depth of range one pulse echoes from at once, metres.
    pub(super) fn pulse_reach_m(&self) -> f64 {
        0.5 * SPEED_OF_LIGHT_M_S * self.pulse_length_s
    }

    /// Band the receiver is open to: as wide as its pulse needs.
    #[must_use]
    pub fn band(&self) -> Band {
        Band {
            center_hz: self.frequency_hz,
            width_hz: 1.0 / self.pulse_length_s,
        }
    }

    /// Power at the receiver from one square metre of radar cross section at 1 metre, watts.
    pub(super) fn echo_constant_w_m2(&self) -> f64 {
        let wavelength = SPEED_OF_LIGHT_M_S / self.frequency_hz;
        let both_ways = from_db(2.0 * (self.antenna_gain_dbi - self.cable_loss_db));
        self.peak_power_w * both_ways * wavelength * wavelength / (4.0 * PI).powi(3)
    }
}
