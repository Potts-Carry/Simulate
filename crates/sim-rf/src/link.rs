//! One-way links, from one antenna to another.

use sim_geo::{Geodetic, geodetic_to_ecef};
use world_propagation::p526::{DEFAULT_EFFECTIVE_EARTH_RADIUS_M, DeltaBullington, ProfilePath};
use world_propagation::{
    Frequency, Ground, Loss, PathLoss, Polarisation, ProfilePoint, SPEED_OF_LIGHT_M_S, Signal,
};

use crate::{Band, GroundTrack, RfError, RfScene, from_db, to_db};

#[cfg(test)]
mod tests;

/// Boltzmann's constant, joules per kelvin.
const BOLTZMANN_J_K: f64 = 1.380_649e-23;
/// Temperature noise figures are quoted at, kelvin.
const REFERENCE_TEMPERATURE_K: f64 = 290.0;
/// Ground between neighbouring samples of a terrain profile, metres, on paths short
/// enough for [`MOST_SAMPLES`] of them.
const SAMPLE_SPACING_M: f64 = 400.0;
/// Fewest and most stretches a path's terrain is cut into. A drone's link of a kilometre gets
/// a sample every 25 m, which finds the hill it flies behind.
const FEWEST_SAMPLES: f64 = 40.0;
/// See [`FEWEST_SAMPLES`]. At 300 km the samples stand 1 km apart.
const MOST_SAMPLES: f64 = 300.0;
/// Least height of an aircraft's antenna over the ground, metres: it stands on wheels.
const ON_WHEELS_M: f64 = 1.0;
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

/// Where an antenna stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Antenna {
    /// On a mast that stands on the scene's own ground, whatever height its foot gives.
    /// Charts and terrain data disagree by metres.
    Mast {
        /// Foot of the mast.
        foot: Geodetic,
        /// Height of the antenna over the ground, metres.
        height_m: f64,
    },
    /// On an aircraft at this height, or on its wheels if the scene's ground is higher.
    Aloft(Geodetic),
}

impl Antenna {
    /// Its place; that of a mast is its foot.
    fn place(&self) -> &Geodetic {
        match self {
            Self::Mast { foot, .. } => foot,
            Self::Aloft(position) => position,
        }
    }

    /// The antenna itself, as far as the chart knows.
    pub(crate) fn position(&self) -> Geodetic {
        match *self {
            Self::Mast { foot, height_m } => Geodetic {
                height_m: foot.height_m + height_m,
                ..foot
            },
            Self::Aloft(position) => position,
        }
    }

    /// Height over ground that lies at `ground_m`, metres.
    fn over(&self, ground_m: f64) -> f64 {
        match self {
            Self::Mast { height_m, .. } => *height_m,
            Self::Aloft(position) => (position.height_m - ground_m).max(ON_WHEELS_M),
        }
    }

    /// Straight-line distance to `other`, metres.
    #[must_use]
    pub fn distance_m(&self, other: &Self) -> f64 {
        geodetic_to_ecef(&self.position()).distance(geodetic_to_ecef(&other.position()))
    }
}

/// Loss that the ground adds to empty space between two antennas, dB: hills in the way, the
/// bulge of the Earth, and ground close enough under a low antenna to spoil the wave.
///
/// It is the delta-Bullington method of Recommendation ITU-R P.526 over the scene's own
/// terrain, for vertically polarised waves over land; the ground's kind matters little to
/// waves of a few metres and shorter. Ground with no data counts as lying as high as the foot
/// of the mast at the nearer end, or at the ellipsoid between two aircraft, so only the Earth
/// hides what is behind it.
pub fn terrain_loss_db(
    scene: RfScene<'_>,
    from: &Antenna,
    to: &Antenna,
    frequency_hz: f64,
) -> Result<f64, RfError> {
    let (start, end) = (from.place(), to.place());
    let track = GroundTrack::toward(start, end);
    let length_m = track.distance_to(end);
    if length_m < NEAREST_M || from.distance_m(to) < NEAREST_M {
        return Ok(0.0);
    }
    let unknown_m = match (from, to) {
        (Antenna::Mast { foot, .. }, _) | (_, Antenna::Mast { foot, .. }) => foot.height_m,
        _ => 0.0,
    };
    let steps = (length_m / SAMPLE_SPACING_M).clamp(FEWEST_SAMPLES, MOST_SAMPLES) as u32;
    let mut profile = Vec::with_capacity(steps as usize + 1);
    for step in 0..=steps {
        let distance_m = length_m * f64::from(step) / f64::from(steps);
        let ground = scene.ground_at(distance_m, &track.point(distance_m, 0.0))?;
        profile.push(ProfilePoint {
            distance_m,
            height_m: ground.map_or(unknown_m, |ground| ground.height_m),
        });
    }
    let ground_m = |point: Option<&ProfilePoint>| point.map_or(unknown_m, |point| point.height_m);
    let path = ProfilePath {
        tx_antenna_height_m: from.over(ground_m(profile.first())),
        rx_antenna_height_m: to.over(ground_m(profile.last())),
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

/// What a transmitter and a receiver bring to a link, whatever lies between them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkBudget {
    /// Carrier frequency, hertz.
    pub frequency_hz: f64,
    /// Power radiated toward the receiver, as an isotropic antenna would have to be fed, dBm.
    pub radiated_dbm: f64,
    /// Weakest signal the receiver makes use of, at an isotropic antenna, dBm.
    pub weakest_dbm: f64,
    /// Width of the band the receiver is open to around the carrier, hertz.
    pub bandwidth_hz: f64,
    /// How far the signal has to stand over everything else in that band, dB.
    pub lead_db: f64,
}

impl LinkBudget {
    /// Power to spare at the receiver, dB. It is negative where nothing gets through.
    ///
    /// Other transmitters in the band raise the weakest signal of use: far below the
    /// receiver's own floor they do nothing, far above it the signal must lead them by
    /// [`lead_db`](Self::lead_db). The terrain and the others are left out of a link that lacks
    /// `hopeless_db` or more without them, since they could only make that worse.
    pub fn margin_db(
        &self,
        scene: RfScene<'_>,
        from: &Antenna,
        to: &Antenna,
        hopeless_db: f64,
    ) -> Result<f64, RfError> {
        let margin_db = self.quiet_margin_db(scene, from, to, hopeless_db)?;
        if margin_db <= -hopeless_db {
            return Ok(margin_db);
        }
        Ok(margin_db - self.jammed_db(scene, to)?)
    }

    /// Power to spare, dB, on the worse way of an exchange between two sets alike. The path is
    /// the same there and back; what else each end hears is not.
    pub fn exchange_margin_db(
        &self,
        scene: RfScene<'_>,
        one: &Antenna,
        other: &Antenna,
        hopeless_db: f64,
    ) -> Result<f64, RfError> {
        let margin_db = self.quiet_margin_db(scene, one, other, hopeless_db)?;
        if margin_db <= -hopeless_db {
            return Ok(margin_db);
        }
        let jammed_db = self.jammed_db(scene, one)?;
        Ok(margin_db - jammed_db.max(self.jammed_db(scene, other)?))
    }

    /// Power to spare, dB, with nobody else on the air.
    fn quiet_margin_db(
        &self,
        scene: RfScene<'_>,
        from: &Antenna,
        to: &Antenna,
        hopeless_db: f64,
    ) -> Result<f64, RfError> {
        let empty_db = self.radiated_dbm
            - self.weakest_dbm
            - free_space_loss_db(from.distance_m(to), self.frequency_hz);
        if empty_db <= -hopeless_db {
            return Ok(empty_db);
        }
        Ok(empty_db - terrain_loss_db(scene, from, to, self.frequency_hz)?)
    }

    /// By how much other transmitters raise the weakest signal the receiver at `to` can use,
    /// dB.
    fn jammed_db(&self, scene: RfScene<'_>, to: &Antenna) -> Result<f64, RfError> {
        let band = Band {
            center_hz: self.frequency_hz,
            width_hz: self.bandwidth_hz,
        };
        let floor_dbm = self.weakest_dbm - self.lead_db;
        let others_mw = scene.interference_mw(to, &band, floor_dbm, 0.0, |_| 0.0)?;
        Ok(to_db(1.0 + others_mw / from_db(floor_dbm)))
    }
}
