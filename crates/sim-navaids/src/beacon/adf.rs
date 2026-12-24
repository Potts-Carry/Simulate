//! The automatic direction finder.

use glam::{DQuat, DVec3, EulerRot};
use sim_rf::GateNoise;
use sim_spacetime::TICKS_PER_SECOND;

use crate::Listener;
use crate::catalog;
use crate::station::Site;

const METRES_PER_NM: f64 = 1_852.0;
/// Field at the edge of an NDB's rated range, microvolts per metre, as such ranges are usually
/// drawn.
const RATED_FIELD_UV_M: f64 = 70.0;
/// Weakest field a set turns its needle to, microvolts per metre. Assumed.
const LEAST_FIELD_UV_M: f64 = 25.0;
/// Wander of the needle at the edge of the rated range, degrees. Assumed; it grows as the
/// field sinks into the static.
const RATED_WANDER_DEG: f64 = 2.0;
/// Static shifts the needle this many times a second.
const WANDERS_PER_S: u64 = 2;

/// A non-directional beacon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ndb {
    pub(crate) site: Site,
    pub(crate) khz: u32,
    pub(crate) ident: [u8; 4],
    /// Rated range, nautical miles.
    pub(crate) reach_nm: f64,
}

/// What a direction finder shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdfReading {
    /// Zero-padded ASCII identifier of the beacon.
    pub ident: [u8; 4],
    /// Direction of the beacon clockwise from the nose, radians, as the loops on the
    /// airframe find it.
    pub relative_bearing_rad: f64,
}

/// Turns a direction finder tuned to `khz` toward the strongest beacon there, or `None`
/// where it hears only static.
///
/// These waves are kilometres long and follow the ground, so hills hide nothing and the
/// field falls with distance alone.
#[must_use]
pub fn direction(khz: u32, listener: &Listener) -> Option<AdfReading> {
    let (field_uv_m, ndb) = strongest(
        catalog::on(&catalog::beacons().ndbs, khz, |ndb| ndb.khz),
        listener,
    )?;
    let sight = ndb.site.sight(listener);
    let toward = sight.bearing_rad() + core::f64::consts::PI;
    let moment = listener.at.ticks_u128() / u128::from(TICKS_PER_SECOND / WANDERS_PER_S);
    let static_ = GateNoise::of_radial(u64::from(khz), moment).gaussian(0);
    let wander = (RATED_WANDER_DEG * RATED_FIELD_UV_M / field_uv_m).to_radians() * static_;
    Some(AdfReading {
        ident: ndb.ident,
        relative_bearing_rad: loop_bearing_rad(listener, toward) + wander,
    })
}

/// The channel, kHz, of the strongest beacon that a direction finder hears.
#[must_use]
pub fn seek_ndb(listener: &Listener) -> Option<u32> {
    strongest(&catalog::beacons().ndbs, listener).map(|(_, ndb)| ndb.khz)
}

/// The strongest of `ndbs` and its field in microvolts per metre, if a set can use it.
fn strongest<'a>(ndbs: &'a [Ndb], listener: &Listener) -> Option<(f64, &'a Ndb)> {
    ndbs.iter()
        .map(|ndb| {
            let away_m = ndb.site.sight(listener).slant_m().max(1.0);
            (
                RATED_FIELD_UV_M * ndb.reach_nm * METRES_PER_NM / away_m,
                ndb,
            )
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .filter(|(field_uv_m, _)| *field_uv_m >= LEAST_FIELD_UV_M)
}

/// Bearing that two crossed loops on the airframe find for a beacon toward `true_bearing_rad`.
///
/// The loops feel the magnetic field, which lies level and square to the way to the beacon.
/// In a bank they are no longer level, so a beacon ahead and to the side seems nearer the
/// wing: the dip error.
fn loop_bearing_rad(listener: &Listener, true_bearing_rad: f64) -> f64 {
    let field = DVec3::new(
        -libm::sin(true_bearing_rad),
        libm::cos(true_bearing_rad),
        0.0,
    );
    let body = DQuat::from_euler(
        EulerRot::ZYX,
        listener.heading_rad,
        listener.pitch_rad,
        listener.roll_rad,
    );
    let felt = body.conjugate() * field;
    libm::atan2(-felt.x, felt.y)
}
