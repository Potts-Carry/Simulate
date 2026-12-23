//! What a tail Doppler radar is built like.

use sim_rf::{PulsedRadar, RainReflectivity, RfError};
use sim_spacetime::TickSpan;

use crate::RadarError;

#[cfg(test)]
mod tests;

/// The fixed figures of one tail Doppler radar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TailSpec {
    /// Transmitter, antennas and receiver. The horizontal beamwidth lies along
    /// the fuselage and the vertical one across it.
    pub set: PulsedRadar,
    /// Length of one range gate, metres.
    pub gate_m: f64,
    /// Range gates recorded along one ray.
    pub gates: u32,
    /// Rays in one turn of the antenna.
    pub rays_per_sweep: u32,
    /// Time of one turn. The two beams take turns, one sweep each.
    pub sweep_period: TickSpan,
    /// Angle each beam stands fore or aft of the plane across the fuselage,
    /// degrees.
    pub tilt_deg: f64,
    /// How the rain this radar looks at scatters.
    pub rain: RainReflectivity,
}

impl TailSpec {
    /// The X-band Doppler radar in the tail of NOAA's WP-3D Orions, with the
    /// dual antenna it flew fore and aft scans with.
    ///
    /// Frequency, 60 kW, -111 dBm, 0.5 us, 1600 pulses a second and the
    /// 1.35 by 1.90 degree beam are the figures of NOAA's Hurricane Research
    /// Division and of NASA's TCSP data guide. The 20 degree tilts, a sweep
    /// every 6 s and beams that alternate are as H. Jiang's rain rate
    /// validation study (University of Utah, ch. 2) gives them, and the 150 m
    /// gate as NASA's instrument catalogue does.
    ///
    /// Assumed, for want of a published figure: one ray a degree, horizontal
    /// polarisation, and side lobes 48 dB down on average. Those hold a fifth
    /// of the power, and make the ring of sea echo some 2 km thick, as Gamache
    /// and others describe it. Recording stops at 75 km, inside the 93.7 km the
    /// pulse rate leaves unambiguous.
    #[must_use]
    pub const fn wp3d_tail() -> Self {
        Self {
            set: PulsedRadar {
                frequency_hz: 9.315e9,
                peak_power_w: 60.0e3,
                pulse_length_s: 0.5e-6,
                pulse_rate_hz: 1_600.0,
                horizontal_beamwidth_deg: 1.35,
                vertical_beamwidth_deg: 1.90,
                sidelobe_db: -48.0,
                noise_power_dbm: -111.0,
            },
            gate_m: 150.0,
            gates: 500,
            rays_per_sweep: 360,
            sweep_period: TickSpan::from_seconds_and_subsec_ticks(6, 0),
            tilt_deg: 20.0,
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
        let reach_m = self.reach_m();
        RfError::unless(
            self.gates > 0 && reach_m <= self.set.unambiguous_range_m(),
            "gates",
            f64::from(self.gates),
            "must end before the next pulse leaves",
        )?;
        RfError::unless(
            (5.0..=45.0).contains(&self.tilt_deg),
            "tilt_deg",
            self.tilt_deg,
            "must be 5 to 45 degrees, for two beams that cross",
        )?;
        let divides = self.rays_per_sweep > 0
            && self.sweep_period > TickSpan::ZERO
            && self
                .sweep_period
                .ticks_u128()
                .is_multiple_of(u128::from(self.rays_per_sweep));
        RfError::unless(
            divides,
            "rays_per_sweep",
            f64::from(self.rays_per_sweep),
            "must divide the sweep into whole clock ticks",
        )?;
        Ok(())
    }

    /// Range at which recording stops, metres.
    #[must_use]
    pub fn reach_m(&self) -> f64 {
        f64::from(self.gates) * self.gate_m
    }

    /// Clock ticks between rays.
    #[must_use]
    pub fn ray_period(&self) -> TickSpan {
        TickSpan::from_ticks_u128(
            self.sweep_period.ticks_u128() / u128::from(self.rays_per_sweep.max(1)),
        )
    }

    /// Pulses averaged into one ray, at least one.
    #[must_use]
    pub fn pulses_per_ray(&self) -> f64 {
        (self.set.pulse_rate_hz * self.ray_period().as_seconds()).max(1.0)
    }
}
