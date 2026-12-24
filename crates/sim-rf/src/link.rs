//! One-way links: a transmitter on the ground, a receiver in the air.

use sim_geo::{Geodetic, geodetic_to_ecef};
use world_propagation::p526::{DEFAULT_EFFECTIVE_EARTH_RADIUS_M, DeltaBullington, ProfilePath};
use world_propagation::{
    Frequency, Ground, Loss, PathLoss, Polarisation, ProfilePoint, SPEED_OF_LIGHT_M_S, Signal,
};

use crate::{GroundTrack, RfError, RfScene, to_db};

#[cfg(test)]
mod tests;

/// Boltzmann's constant, joules per kelvin.
const BOLTZMANN_J_K: f64 = 1.380_649e-23;
/// Temperature noise figures are quoted at, kelvin.
const REFERENCE_TEMPERATURE_K: f64 = 290.0;
/// Ground between neighbouring samples of a terrain profile, metres, on paths short
/// enough for [`MOST_SAMPLES`] of them.
const SAMPLE_SPACING_M: f64 = 400.0;
/// Fewest and most stretches a path's terrain is cut into.
const FEWEST_SAMPLES: f64 = 4.0;
/// See [`FEWEST_SAMPLES`]. At 300 km the samples stand 1 km apart.
const MOST_SAMPLES: f64 = 300.0;
/// Shortest path with a loss of its own, metres; an antenna this near is in plain sight.
const NEAREST_M: f64 = 50.0;

/// Loss between isotropic antennas `distance_m` apart in empty space, dB.
#[must_use]
pub fn free_space_loss_db(distance_m: f64, frequency_hz: f64) -> f64 {
    let cycles = 4.0 * core::f64::consts::PI * distance_m.max(1.0) * frequency_hz;
    2.0 * to_db(cycles / SPEED_OF_LIGHT_M_S)
}

/// Noise a receiver of `noise_figure_db` hears in `bandwidth_hz`, dBm.
#[must_use]
pub fn receiver_noise_dbm(bandwidth_hz: f64, noise_figure_db: f64) -> f64 {
    to_db(BOLTZMANN_J_K * REFERENCE_TEMPERATURE_K * bandwidth_hz) + 30.0 + noise_figure_db
}

/// Loss that the ground adds to empty space between the top of a mast `mast_m` high at `foot`
/// and `to`, dB: hills in the way, the bulge of the Earth, and ground close enough under a low
/// antenna to spoil the wave.
///
/// It is the delta-Bullington method of Recommendation ITU-R P.526 over the scene's own
/// terrain, for vertically polarised waves over land; the ground's kind matters little to
/// waves of a few metres and shorter. The mast stands on the scene's ground, whatever height
/// `foot` gives; ground with no data counts as lying at that height, so only the Earth hides
/// what is behind it. The far antenna is at its geodetic height, or on the ground if that is
/// higher.
pub fn terrain_loss_db(
    scene: RfScene<'_>,
    foot: &Geodetic,
    mast_m: f64,
    to: &Geodetic,
    frequency_hz: f64,
) -> Result<f64, RfError> {
    let (start, end) = (geodetic_to_ecef(foot), geodetic_to_ecef(to));
    let track = GroundTrack::toward(foot, to);
    let length_m = track.distance_to(to);
    if length_m < NEAREST_M || start.distance(end) < NEAREST_M {
        return Ok(0.0);
    }
    let steps = (length_m / SAMPLE_SPACING_M).clamp(FEWEST_SAMPLES, MOST_SAMPLES) as u32;
    let mut profile = Vec::with_capacity(steps as usize + 1);
    for step in 0..=steps {
        let distance_m = length_m * f64::from(step) / f64::from(steps);
        let ground = scene.ground_at(distance_m, &track.point(distance_m, 0.0))?;
        profile.push(ProfilePoint {
            distance_m,
            height_m: ground.map_or(foot.height_m, |ground| ground.height_m),
        });
    }
    let last = profile.last().map_or(foot.height_m, |point| point.height_m);
    let path = ProfilePath {
        tx_antenna_height_m: mast_m,
        rx_antenna_height_m: (to.height_m - last).max(0.0),
        profile: profile.as_slice(),
    };
    let loss = |path| {
        let method = DeltaBullington::new(DEFAULT_EFFECTIVE_EARTH_RADIUS_M, Ground::LAND)?;
        let signal = Signal {
            frequency: Frequency::from_hz(frequency_hz)?,
            polarisation: Polarisation::Vertical,
        };
        method.path_loss(path, &signal)
    };
    Ok(loss(&path)
        .map_err(|source| RfError::Path { length_m, source })?
        .loss_db()
        .max(0.0))
}
