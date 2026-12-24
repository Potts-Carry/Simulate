//! The set that keeps and loses satellites.

use std::collections::BTreeMap;

use glam::DVec3;
use sim_geo::{Geodetic, LocalFrame, UtcTime, geodetic_to_ecef};
use sim_rf::{Antenna, Arrival, RfError, RfScene, from_db, to_db};
use sim_spacetime::SimInstant;

use crate::antenna::{CHIPS_PER_S, FRONT_END, NOISE_DBM_HZ, PEAK_DB, gain_db, satellite_dbm};
use crate::constellation::{FIRST_CORRECTOR, Satellite, satellites};
use crate::solution::{Sight, Solution, solve};

#[cfg(test)]
mod tests;

/// Satellites lower than this over the horizon are left alone, degrees.
const MASK_DEG: f64 = 5.0;
/// A satellite fainter than this is lost, dB-Hz. The usual rule, as Z. Jiang, University of
/// Calgary, 2004, page 86, quotes it.
const KEEP_DB_HZ: f64 = 28.0;
/// To find it again takes this much more, dB: page 85 there.
const FIND_MORE_DB: f64 = 6.0;
/// Seconds it takes to find one: what an aviation receiver of that age typically needs.
const FIND_S: f64 = 10.0;
/// Seconds it takes a satellite to send its own data once.
const READ_S: f64 = 30.0;
/// Narrower interference hurts no more than one spread as widely as the signal itself, whose
/// spectrum counts as this many chip rates.
const SIGNAL_WIDTH: f64 = 1.5;
/// Where the wide area corrections are good for something, degrees of latitude and longitude.
/// Roughly the United States and their waters.
const CORRECTED_LAT: core::ops::Range<f64> = 15.0..75.0;
const CORRECTED_LON: core::ops::Range<f64> = -175.0..-50.0;

/// Whether the wide area corrections serve `position`.
fn served(position: &Geodetic) -> bool {
    CORRECTED_LAT.contains(&position.lat_rad.to_degrees())
        && CORRECTED_LON.contains(&position.lon_rad.to_degrees())
}

/// How far the receiver has got with a satellite.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hold {
    /// When it was found, or `None` while the receiver looks for it.
    found: Option<SimInstant>,
    /// Since when a satellite looked for has been strong enough to find.
    strong_since: Option<SimInstant>,
    /// Whether the receiver has the satellite's own data. It keeps them while it looks for a
    /// satellite it lost.
    read: bool,
    /// Whether interference cost the receiver the satellite.
    jammed: bool,
}

/// What a receiver has of a satellite over the horizon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// It looks for the signal.
    Sought,
    /// It has the signal and is still gathering the satellite's data.
    Collecting,
    /// It has all it needs and does not use the satellite.
    Ready,
    /// The position rests on it.
    Used,
    /// It contradicts the others and was thrown out. Every satellite of the model is sound, so
    /// [`Receiver`] never comes to this.
    Excluded,
}

/// A satellite over the horizon, as the receiver has it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SatelliteInView {
    /// Its number: that of its slot, or from 131 on for one that sends corrections.
    pub prn: u8,
    /// Height above the horizon, radians.
    pub elevation_rad: f64,
    /// True bearing, radians from north toward east.
    pub azimuth_rad: f64,
    /// Carrier-to-noise density ratio, dB-Hz, or `None` while the receiver looks for the
    /// satellite. Interference counts as noise.
    pub cn0_db_hz: Option<f64>,
    /// How far the receiver has got with it.
    pub stage: Stage,
    /// Whether corrections for it are in use.
    pub corrected: bool,
}

/// A satellite navigation receiver. A clone is its snapshot.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Receiver {
    holds: BTreeMap<u8, Hold>,
    in_view: Vec<SatelliteInView>,
    solution: Option<Solution>,
    noise_rise_db: f64,
}

/// A satellite above the horizon as it comes in at one instant.
struct Seen {
    satellite: Satellite,
    toward_ned: DVec3,
    /// Carrier-to-noise density ratio with nobody else on the air, dB-Hz.
    quiet_db_hz: f64,
    cn0_db_hz: f64,
}

impl Receiver {
    /// What the set can say of its position, or `None` while it has none.
    #[must_use]
    pub const fn solution(&self) -> Option<&Solution> {
        self.solution.as_ref()
    }

    /// The satellites over the horizon, by number. The set knows from its almanac where they
    /// are, whether it hears them or not.
    #[must_use]
    pub fn in_view(&self) -> &[SatelliteInView] {
        &self.in_view
    }

    /// How far other transmitters raise the noise the set hears, dB. Its automatic gain
    /// control shows it.
    #[must_use]
    pub const fn noise_rise_db(&self) -> f64 {
        self.noise_rise_db
    }

    /// Listens at the instant `at`, with the antenna at `position` and its back to the unit
    /// vector `up`, Earth-fixed.
    ///
    /// A set that listens for the first time counts as switched on long before.
    pub fn advance(
        &mut self,
        at: SimInstant,
        position: &Geodetic,
        up: DVec3,
        scene: RfScene<'_>,
    ) -> Result<(), RfError> {
        let jamming_mw_hz = jamming_mw_hz(position, up, scene)?;
        self.noise_rise_db = to_db(1.0 + jamming_mw_hz / from_db(NOISE_DBM_HZ));
        let first = self.holds.is_empty();
        let seen = seen(position, up, self.noise_rise_db, scene.utc);
        let mut holds = BTreeMap::new();
        for one in &seen {
            let hold = match self.holds.get(&one.satellite.prn) {
                Some(before) => one.follow(*before, at),
                None if first => one.long_held(at),
                None => one.follow(Hold::RISING, at),
            };
            holds.insert(one.satellite.prn, hold);
        }
        self.holds = holds;
        self.solve(position, at, &seen);
        Ok(())
    }

    fn solve(&mut self, position: &Geodetic, at: SimInstant, seen: &[Seen]) {
        let held: Vec<(&Seen, Hold)> = (seen.iter())
            .filter_map(|one| Some((one, *self.holds.get(&one.satellite.prn)?)))
            .collect();
        let gives_ranges = |one: &Seen| one.satellite.prn < FIRST_CORRECTOR;
        let usable = |hold: &Hold| hold.stage(at) == Stage::Ready;
        let ranging = held.iter().filter(|(one, _)| gives_ranges(one));
        let sights: Vec<Sight> = (ranging.clone().filter(|(_, hold)| usable(hold)))
            .map(|(one, _)| (one.toward_ned, one.cn0_db_hz))
            .collect();
        let quiet: Vec<Sight> = ranging
            .filter(|(_, hold)| usable(hold) || (hold.jammed && hold.read))
            .map(|(one, _)| (one.toward_ned, one.quiet_db_hz))
            .collect();
        let sends = |(one, hold): &(&Seen, Hold)| !gives_ranges(one) && usable(hold);
        let corrected = served(position) && held.iter().any(sends);
        self.solution = solve(&sights, &quiet, corrected);
        let fixed = self.solution.is_some();
        self.in_view = (held.iter())
            .map(|(one, hold)| {
                let used = fixed && usable(hold) && (gives_ranges(one) || corrected);
                let (elevation_rad, azimuth_rad) = one.place();
                SatelliteInView {
                    prn: one.satellite.prn,
                    elevation_rad,
                    azimuth_rad,
                    cn0_db_hz: hold.found.map(|_| one.cn0_db_hz),
                    stage: if used { Stage::Used } else { hold.stage(at) },
                    corrected: used && corrected && gives_ranges(one),
                }
            })
            .collect();
    }
}

impl Hold {
    /// A satellite that has just come over the horizon.
    const RISING: Self = Self {
        found: None,
        strong_since: None,
        read: false,
        jammed: false,
    };

    /// How far the receiver has got, whether or not it uses the satellite.
    fn stage(&self, at: SimInstant) -> Stage {
        match self.found {
            None => Stage::Sought,
            Some(found) if self.read || lasted(found, at, READ_S) => Stage::Ready,
            Some(_) => Stage::Collecting,
        }
    }
}

/// Whether `seconds` have gone by between `since` and `at`.
fn lasted(since: SimInstant, at: SimInstant, seconds: f64) -> bool {
    since <= at && at.duration_since(since).as_seconds() >= seconds
}

impl Seen {
    /// Height above the horizon and true bearing, radians.
    fn place(&self) -> (f64, f64) {
        let toward = self.toward_ned;
        let bearing_rad = libm::atan2(toward.y, toward.x).rem_euclid(core::f64::consts::TAU);
        (libm::asin((-toward.z).clamp(-1.0, 1.0)), bearing_rad)
    }

    /// The satellite in a set that has been on for long.
    fn long_held(&self, at: SimInstant) -> Hold {
        let found = self.cn0_db_hz >= KEEP_DB_HZ + FIND_MORE_DB;
        Hold {
            found: found.then_some(at),
            strong_since: None,
            read: true,
            jammed: !found && self.quiet_db_hz >= KEEP_DB_HZ + FIND_MORE_DB,
        }
    }

    /// What becomes of the satellite the receiver had as `before`.
    fn follow(&self, before: Hold, at: SimInstant) -> Hold {
        let read = before.stage(at) == Stage::Ready || before.read;
        // A clock that ran backward starts the wait anew.
        if let Some(found) = before.found
            && self.cn0_db_hz >= KEEP_DB_HZ
        {
            let found = Some(found.min(at));
            return Hold {
                found,
                read,
                ..before
            };
        }
        let lost_now = before.found.is_some();
        let jammed = if lost_now {
            self.quiet_db_hz >= KEEP_DB_HZ
        } else {
            before.jammed
        };
        let strong = self.cn0_db_hz >= KEEP_DB_HZ + FIND_MORE_DB;
        let since = (before.strong_since)
            .filter(|since| *since <= at)
            .unwrap_or(at);
        let found = strong && lasted(since, at, FIND_S);
        Hold {
            found: found.then_some(at),
            strong_since: (strong && !found).then_some(since),
            read,
            jammed: jammed && !found,
        }
    }
}

/// What a level aircraft at `position` will have at `utc`: every satellite over the horizon and
/// the position they give, with nobody else on the air. A set predicts from its almanac
/// whether it will vouch for its position on arrival.
#[must_use]
pub fn outlook(position: &Geodetic, utc: UtcTime) -> (Vec<SatelliteInView>, Option<Solution>) {
    let mut set = Receiver::default();
    let seen = seen(position, LocalFrame::at(position).up(), 0.0, utc);
    let at = SimInstant::START;
    set.holds = (seen.iter())
        .map(|one| (one.satellite.prn, one.long_held(at)))
        .collect();
    set.solve(position, at, &seen);
    (set.in_view, set.solution)
}

/// Every satellite above the mask as it comes in at `position`.
fn seen(position: &Geodetic, up: DVec3, noise_rise_db: f64, utc: UtcTime) -> Vec<Seen> {
    let here = geodetic_to_ecef(position);
    let local = LocalFrame::at(position);
    let lowest = libm::sin(MASK_DEG.to_radians());
    satellites(utc)
        .filter_map(|satellite| {
            let toward = (satellite.place - here).normalize_or_zero();
            let toward_ned = local.ecef_to_ned_vector(toward);
            let high = -toward_ned.z;
            if high < lowest {
                return None;
            }
            let power_dbm = satellite_dbm(degrees(high)) + gain_db(degrees(toward.dot(up)));
            let quiet_db_hz = power_dbm - NOISE_DBM_HZ;
            Some(Seen {
                satellite,
                toward_ned,
                quiet_db_hz,
                cn0_db_hz: quiet_db_hz - noise_rise_db,
            })
        })
        .collect()
}

fn degrees(sine: f64) -> f64 {
    libm::asin(sine.clamp(-1.0, 1.0)).to_degrees()
}

/// Noise density that other transmitters add at the receiver, milliwatts per hertz.
///
/// The code the receiver holds against what it hears spreads a wave out, so what counts is
/// the power in each hertz: a jammer that sweeps over ten times the band does a tenth of the
/// harm.
fn jamming_mw_hz(position: &Geodetic, up: DVec3, scene: RfScene<'_>) -> Result<f64, RfError> {
    let narrowest_hz = SIGNAL_WIDTH * CHIPS_PER_S;
    let faintest_dbm = NOISE_DBM_HZ + to_db(narrowest_hz) - PEAK_DB;
    let arrivals = scene.arrivals(&Antenna::Aloft(*position), &FRONT_END, faintest_dbm)?;
    let density = |wave: &Arrival| {
        let width_hz = wave.band.share_within(&FRONT_END) * wave.band.width_hz;
        from_db(wave.power_dbm + gain_db(degrees(wave.toward.dot(up)))) / width_hz.max(narrowest_hz)
    };
    Ok(arrivals.iter().map(density).sum())
}
