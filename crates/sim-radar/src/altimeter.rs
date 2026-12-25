//! A pulsed radio altimeter: the height the first echo from below puts it at.
//!
//! The antennas are fixed to the belly, so the beam leans with the aircraft. Every
//! stretch of ground in the beam echoes at its own delay, and the tracker rides the
//! leading edge: the nearest range whose echo it can hear. Over a cliff that is the
//! cliff's edge, and in a steep bank it can be ground to the side, farther off than
//! the ground below.

use core::f64::consts::{PI, TAU};

use glam::DVec3;
use sim_geo::LocalFrame;
use sim_rf::{Antenna, GateNoise, GroundTrack, RfScene, from_db, to_db, two_way_response};
use sim_spacetime::{SimInstant, TickSpan};

use crate::{RadarError, RadarPlatform};

mod spec;
#[cfg(test)]
mod tests;

pub use spec::AltimeterSpec;

/// Angle from straight down between neighbouring rings of ground, degrees.
const RING_DEG: f64 = 5.0;
/// Rings around the patch straight down. The outermost ends 70 degrees out, where even
/// an aircraft banked 45 degrees has little beam left.
const RINGS: u32 = 13;
/// Patches in each ring.
const BEARINGS: u32 = 12;
/// Two-way antenna response below which a patch is not worth looking up.
const FAINTEST_RESPONSE: f64 = 1.0e-5;
/// Independent looks at the ground in one reading: a tenth or so of the pulses in it,
/// for echoes from an aircraft that has moved a few metres. Assumed.
const LOOKS: f64 = 40.0;
/// Closest the antenna comes to the ground, metres, which keeps ranges positive.
const LEAST_HEIGHT_M: f64 = 0.1;

/// The echo of one patch of ground.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Echo {
    /// Range of its near edge.
    near_m: f64,
    /// Range from its near edge to its far one.
    depth_m: f64,
    /// Received power from all of it, watts.
    power_w: f64,
}

impl Echo {
    /// Power from the part of it between `near_m` and `far_m`, watts.
    fn power_between_w(&self, near_m: f64, far_m: f64) -> f64 {
        let shared = far_m.min(self.near_m + self.depth_m) - near_m.max(self.near_m);
        self.power_w * (shared / self.depth_m).clamp(0.0, 1.0)
    }
}

/// The height last tracked.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Track {
    at: SimInstant,
    height_m: f64,
}

/// A radio altimeter. A clone is its snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct RadioAltimeter {
    spec: AltimeterSpec,
    seed: u64,
    track: Option<Track>,
}

impl RadioAltimeter {
    /// An altimeter built like `spec`, whose noise is fixed by `seed`.
    pub fn new(spec: AltimeterSpec, seed: u64) -> Result<Self, RadarError> {
        spec.validate()?;
        Ok(Self {
            spec,
            seed,
            track: None,
        })
    }

    /// Height of the wheels above the ground tracked, metres, or `None` while the set has
    /// nothing to track. An echo that fades is held for [`AltimeterSpec::memory`].
    #[must_use]
    pub fn height_m(&self) -> Option<f64> {
        self.track.map(|track| track.height_m)
    }

    /// Takes the reading due at `platform.at`.
    pub fn advance(
        &mut self,
        platform: &RadarPlatform,
        scene: RfScene<'_>,
    ) -> Result<(), RadarError> {
        platform.require_finite()?;
        let noise = GateNoise::of_radial(self.seed, platform.at.ticks_u128());
        let jamming_w = jamming_w(&self.spec, platform, scene)?;
        let heard = leading_edge(
            &self.spec,
            &echoes(&self.spec, platform, scene)?,
            noise,
            jamming_w,
        );
        let height_m = heard.map(|range_m| range_m - self.spec.zero_range_m);
        if let Some(height_m) = height_m.filter(|height| *height <= self.spec.max_height_m) {
            self.track = Some(Track {
                at: platform.at,
                height_m,
            });
        } else if self
            .track
            .is_some_and(|track| platform.at.duration_since(track.at) > self.spec.memory)
        {
            self.track = None;
        }
        Ok(())
    }
}

/// Every patch of ground in the beam, nearest first.
fn echoes(
    spec: &AltimeterSpec,
    platform: &RadarPlatform,
    scene: RfScene<'_>,
) -> Result<Vec<Echo>, RadarError> {
    let here = platform.position;
    let Some(below) = scene.ground_at(0.0, &here)? else {
        return Ok(Vec::new());
    };
    let height_m = (here.height_m - below.height_m).max(LEAST_HEIGHT_M);
    let look = Look {
        spec,
        platform,
        scene,
        axis: platform.ned(DVec3::Z),
        height_m,
    };
    let inner = (0.5 * RING_DEG).to_radians();
    let mut echoes = Vec::new();
    echoes.extend(look.patch(None, [0.0, inner])?);
    for bearing in 0..BEARINGS {
        let bearing_rad = TAU * f64::from(bearing) / f64::from(BEARINGS);
        let track = GroundTrack::from_bearing(&here, bearing_rad);
        for ring in 0..RINGS {
            let near = inner + f64::from(ring) * RING_DEG.to_radians();
            let edges = [near, near + RING_DEG.to_radians()];
            echoes.extend(look.patch(Some((bearing_rad, &track)), edges)?);
        }
    }
    echoes.sort_by(|a, b| a.near_m.total_cmp(&b.near_m));
    Ok(echoes)
}

/// The antenna looking down at one instant.
struct Look<'a> {
    spec: &'a AltimeterSpec,
    platform: &'a RadarPlatform,
    scene: RfScene<'a>,
    /// Where the beam points, north-east-down.
    axis: DVec3,
    /// Of the antenna over the ground straight below it.
    height_m: f64,
}

impl Look<'_> {
    /// The echo of the ground between `edges` radians from straight down: the whole disc
    /// below, or one patch of a ring toward a bearing.
    fn patch(
        &self,
        toward: Option<(f64, &GroundTrack)>,
        edges: [f64; 2],
    ) -> Result<Option<Echo>, RadarError> {
        let here = self.platform.position;
        let [inner, outer] = edges.map(libm::tan);
        let middle = toward.map_or(0.0, |_| self.height_m * 0.5 * (inner + outer));
        let point = toward.map_or(here, |(_, track)| track.point(middle, here.height_m));
        let level = toward.map_or(DVec3::ZERO, |(bearing, _)| {
            DVec3::new(libm::cos(bearing), libm::sin(bearing), 0.0) * middle
        });
        // Judged over flat ground first, which spares the lookup of ground no beam meets.
        if self.response(level + DVec3::Z * self.height_m) < FAINTEST_RESPONSE {
            return Ok(None);
        }
        let Some(ground) = self.scene.ground_at(middle, &point)? else {
            return Ok(None);
        };
        let ray = level + DVec3::Z * (here.height_m - ground.height_m).max(LEAST_HEIGHT_M);
        let range_m = ray.length();
        let sea_state = self.scene.sea_state_at(range_m, &point, &ground)?;
        let grazing = libm::asin((ray.z / range_m).clamp(-1.0, 1.0));
        let backscatter =
            from_db(ground.backscatter_db(self.spec.frequency_hz, grazing, sea_state));
        let share = toward.map_or(1.0, |_| 1.0 / f64::from(BEARINGS));
        let area = PI * self.height_m.powi(2) * (outer * outer - inner * inner) * share;
        let slant = |tan: f64| self.height_m * libm::sqrt(1.0 + tan * tan);
        let depth_m = slant(outer) - slant(inner);
        Ok(Some(Echo {
            near_m: toward.map_or(range_m, |_| {
                range_m - slant(0.5 * (inner + outer)) + slant(inner)
            }),
            depth_m,
            power_w: self.spec.echo_constant_w_m2() * self.response(ray) * backscatter * area
                / range_m.powi(4),
        }))
    }

    /// Two-way antenna response toward `ray`, relative to the peak.
    fn response(&self, ray: DVec3) -> f64 {
        let off = libm::acos((ray.normalize().dot(self.axis)).clamp(-1.0, 1.0));
        two_way_response(off.to_degrees(), self.spec.beamwidth_deg, 0.0)
    }
}

/// Power from other transmitters entering the altimeter's receiver, watts.
fn jamming_w(
    spec: &AltimeterSpec,
    platform: &RadarPlatform,
    scene: RfScene<'_>,
) -> Result<f64, RadarError> {
    if scene.emitters.is_empty() {
        return Ok(0.0);
    }
    let axis = LocalFrame::at(&platform.position).ned_to_ecef() * platform.ned(DVec3::Z);
    let peak_gain_db = spec.antenna_gain_dbi - spec.cable_loss_db;
    let received_mw = scene.interference_mw(
        &Antenna::Aloft(platform.position),
        &spec.band(),
        spec.sensitivity_dbm,
        peak_gain_db,
        |toward| {
            let off_deg = libm::acos(toward.dot(axis).clamp(-1.0, 1.0)).to_degrees();
            0.5 * to_db(two_way_response(off_deg, spec.beamwidth_deg, 1.0e-3)) + peak_gain_db
        },
    )?;
    Ok(1.0e-3 * received_mw)
}

/// The nearest range at which the echoes within one pulse reach the receiver's threshold.
fn leading_edge(
    spec: &AltimeterSpec,
    echoes: &[Echo],
    noise: GateNoise,
    jamming_w: f64,
) -> Option<f64> {
    let threshold_w = from_db(spec.sensitivity_dbm - 30.0) + jamming_w;
    let faded = noise.speckle(0, LOOKS);
    echoes.iter().find_map(|first| {
        let near_m = first.near_m;
        let power_w: f64 = echoes
            .iter()
            .map(|echo| echo.power_between_w(near_m, near_m + spec.pulse_reach_m()))
            .sum();
        let ratio = power_w * faded / threshold_w;
        // The edge of a pulse is placed the more finely the farther it stands clear of the
        // noise and the more often it is seen.
        let spread_m = spec.pulse_reach_m() / libm::sqrt(2.0 * ratio * LOOKS);
        (ratio >= 1.0).then(|| (near_m + spread_m * noise.gaussian(1)).max(0.0))
    })
}

/// How long a pulse altimeter in [`AltimeterSpec::pulsed_a4`] rides out a faded echo.
const MEMORY: TickSpan = TickSpan::from_seconds_and_subsec_ticks(1, 0);
