//! The VHF navigation receiver and the distance measuring set beside it.

use sim_rf::{Antenna, Band, RfScene, from_db, to_db};

use crate::beacon::{self, DmeReading};
use crate::catalog::{self, Facility, Station};
use crate::ils::{self, Beam};
use crate::paths::{Paths, Transmitter, Wave};
use crate::{Listener, NavaidError, vor};

mod interlock;
#[cfg(test)]
mod tests;

/// Loss of the aircraft's antenna and the cable behind it, dB, as ICAO Doc 9718, volume II,
/// plans for.
const LINE_LOSS_DB: f64 = 7.0;
/// Weakest VOR or localizer a set accepts, dBm: 2 microvolts across 50 ohms, the most that
/// Bendix/King let a KX 155 need before its flag half clears.
const COURSE_FLAG_DBM: f64 = -101.0;
/// Weakest glide slope, dBm: 20 microvolts across 50 ohms, from the same sheet.
const GLIDE_FLAG_DBM: f64 = -81.0;
/// How far the wanted station must stand above all others on its channel, dB. Assumed: at
/// this much the others still pull a bearing several degrees off.
const LEAST_LEAD_DB: f64 = 6.0;
/// Receiver bandwidths for course, glide slope, and DME reply channels, Hz.
const COURSE_BANDWIDTH_HZ: f64 = 50.0e3;
const GLIDE_BANDWIDTH_HZ: f64 = 150.0e3;
const DME_BANDWIDTH_HZ: f64 = 1.0e6;
/// Range a search covers, metres: the largest VOR service volume, 130 NM.
const SEARCH_M: f64 = 240_760.0;
/// Stations a search tries before it gives up.
const SEARCH_TRIES: usize = 24;

/// What a receiver makes of the signal it has identified, in the station's own terms. The
/// panel applies the selected course.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reception {
    /// Channel, kHz.
    pub khz: u32,
    /// Zero-padded ASCII identifier. A localizer's begins with I.
    pub ident: [u8; 4],
    /// The measured course.
    pub field: Field,
}

/// A measured course, before a course selector or the end of a needle's scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Field {
    /// The radial of a VHF omnidirectional range.
    Vor {
        /// Degrees clockwise from the station's magnetic north.
        radial_deg: f64,
    },
    /// A localizer's course, with its glide slope where one is heard. On a back course the
    /// needle is the raw one, reversed for an aircraft that flies in: a receiver cannot tell
    /// the two sides of the antenna apart.
    Localizer {
        /// Published inbound course, degrees magnetic.
        course_deg: f64,
        /// Difference in depth of modulation, positive when the course lies to the right.
        ddm: f64,
        /// The same of the glide slope, positive when the path lies above.
        glide_ddm: Option<f64>,
    },
}

impl Field {
    /// Magnetic course that leads to the station.
    #[must_use]
    pub fn inbound_deg(self) -> f64 {
        match self {
            Self::Vor { radial_deg } => (radial_deg + 180.0).rem_euclid(360.0),
            Self::Localizer { course_deg, .. } => course_deg,
        }
    }
}

/// A navigation receiver with the distance measuring set that follows its tuning.
///
/// It keeps only path losses it can work out again, so what it hears depends on the
/// instant and the place alone.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NavReceiver {
    paths: Paths,
}

/// A signal at the receiver's input. `None` for a reading means the station is heard, and
/// garbles others, but gives no course there.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Heard<T> {
    level_dbm: f64,
    reading: Option<T>,
}

impl NavReceiver {
    /// Listens on `khz`. `None` is a raised flag: no station there, one too weak, or two too
    /// alike in strength.
    pub fn listen(
        &mut self,
        khz: u32,
        listener: &Listener,
        scene: RfScene<'_>,
    ) -> Result<Option<Reception>, NavaidError> {
        let mut courses = Vec::new();
        let mut glides = Vec::new();
        for station in catalog::tuned(khz) {
            if !interlock::on_air(station, listener, scene) {
                continue;
            }
            courses.extend(self.course(station, listener, scene)?.map(|h| (station, h)));
            glides.extend(self.glide(station, listener, scene)?);
        }
        let levels: Vec<f64> = courses.iter().map(|(_, heard)| heard.level_dbm).collect();
        let course_mw = interference_mw(
            scene,
            listener,
            khz,
            f64::from(khz) * 1.0e3,
            COURSE_BANDWIDTH_HZ,
            COURSE_FLAG_DBM,
            -LINE_LOSS_DB,
        )?;
        let Some((station, wanted)) =
            strongest(&levels, course_mw, COURSE_FLAG_DBM).and_then(|index| courses.get(index))
        else {
            return Ok(None);
        };
        let Some(seen) = wanted.reading else {
            return Ok(None);
        };
        let Some(field) = resolve_field(seen, station, wanted, &courses, &glides, listener, scene)?
        else {
            return Ok(None);
        };
        Ok(Some(Reception {
            khz,
            ident: station.ident,
            field,
        }))
    }

    /// Finds the nearest station it can hear, a localizer or a VOR as asked, preferring the
    /// localizer of the runway in use.
    pub fn seek(
        &mut self,
        localizer: bool,
        listener: &Listener,
        scene: RfScene<'_>,
    ) -> Result<Option<Reception>, NavaidError> {
        let here = listener.surface();
        let mut near: Vec<(bool, f64, &Station)> = catalog::stations()
            .iter()
            .filter(|s| match s.facility {
                Facility::Localizer(found) => localizer && found.faces(&s.site.sight(listener)),
                Facility::Vor(_) => !localizer,
            })
            .map(|s| {
                (
                    !interlock::serves_runway(s, listener),
                    here.distance(s.site.origin),
                    s,
                )
            })
            .filter(|(_, away_m, _)| *away_m < SEARCH_M)
            .collect();
        near.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        for (_, _, station) in near.into_iter().take(SEARCH_TRIES) {
            let heard = self.listen(station.khz, listener, scene)?;
            if heard.is_some_and(|heard| heard.ident == station.ident) {
                return Ok(heard);
            }
        }
        Ok(None)
    }

    /// Asks the DME paired with `khz` for its distance.
    pub fn range(
        &mut self,
        khz: u32,
        listener: &Listener,
        scene: RfScene<'_>,
    ) -> Result<Option<DmeReading>, NavaidError> {
        let mut heard = Vec::new();
        for dme in beacon::dmes_on(khz) {
            let partner = catalog::tuned(khz).iter().find(|s| s.ident == dme.ident);
            if partner.is_some_and(|station| !interlock::on_air(station, listener, scene)) {
                continue;
            }
            let from = dme.transmitter();
            if let Some(gain_db) = self.paths.gain_db(&from, listener, scene)? {
                heard.push((dme.radiated_dbm() + gain_db, dme));
            }
        }
        let levels: Vec<f64> = heard.iter().map(|(level_dbm, _)| *level_dbm).collect();
        // Replies of other stations come at other times, so the loudest one wins outright.
        let others_mw = interference_mw(
            scene,
            listener,
            khz,
            beacon::reply_hz(khz),
            DME_BANDWIDTH_HZ,
            beacon::DME_FLAG_DBM,
            0.0,
        )?;
        let loudest = loudest(&levels).and_then(|index| heard.get(index));
        Ok(loudest
            .filter(|(level_dbm, _)| {
                *level_dbm >= beacon::DME_FLAG_DBM
                    && (others_mw <= 0.0 || *level_dbm - to_db(others_mw) >= LEAST_LEAD_DB)
            })
            .map(|(_, dme)| dme.reading(listener)))
    }

    fn course(
        &mut self,
        station: &Station,
        listener: &Listener,
        scene: RfScene<'_>,
    ) -> Result<Option<Heard<Seen>>, NavaidError> {
        let sight = station.site.sight(listener);
        let (mast_m, radiated_dbm, reading) = match station.facility {
            Facility::Vor(class) => {
                let radial = vor::radial_deg(&sight, station.variation_deg);
                let radiated = vor::radiated_dbm(class) - vor::pattern_loss_db(&sight);
                (vor::MAST_M, radiated, radial.map(Seen::Radial))
            }
            Facility::Localizer(localizer) => {
                let Some(Beam { ddm, pattern_db }) = localizer.beam(&sight) else {
                    return Ok(None);
                };
                let radiated = ils::LOCALIZER_DBM + pattern_db;
                (ils::LOCALIZER_MAST_M, radiated, Some(Seen::Ddm(ddm)))
            }
        };
        let from = Transmitter {
            site: station.site,
            khz: station.khz,
            ident: station.ident,
            wave: Wave::Course,
            frequency_hz: f64::from(station.khz) * 1.0e3,
            mast_m,
        };
        Ok(self
            .paths
            .gain_db(&from, listener, scene)?
            .map(|gain_db| Heard {
                level_dbm: radiated_dbm + gain_db - LINE_LOSS_DB,
                reading,
            }))
    }

    fn glide(
        &mut self,
        station: &Station,
        listener: &Listener,
        scene: RfScene<'_>,
    ) -> Result<Option<Heard<f64>>, NavaidError> {
        let Facility::Localizer(localizer) = station.facility else {
            return Ok(None);
        };
        let Some((glide, beam)) = localizer.glide.and_then(|glide| {
            let sight = glide.site.sight(listener);
            Some((glide, glide.beam(&sight, localizer.true_course_rad)?))
        }) else {
            return Ok(None);
        };
        let from = Transmitter {
            site: glide.site,
            khz: station.khz,
            ident: station.ident,
            wave: Wave::Glide,
            frequency_hz: ils::GLIDE_HZ,
            mast_m: ils::GLIDE_MAST_M,
        };
        Ok(self
            .paths
            .gain_db(&from, listener, scene)?
            .map(|gain_db| Heard {
                level_dbm: ils::GLIDE_DBM + beam.pattern_db + gain_db - LINE_LOSS_DB,
                reading: Some(beam.ddm),
            }))
    }
}

/// What one course signal says.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Seen {
    Radial(f64),
    Ddm(f64),
}

/// How much a signal of `level_dbm` adds to the tones of the wanted one, which counts as 1.
///
/// Two carriers on nearly the same frequency beat. The detector follows the stronger, and
/// the tones of the weaker come through at half the ratio of their powers.
fn garble(level_dbm: f64, wanted_dbm: f64) -> f64 {
    if level_dbm >= wanted_dbm {
        1.0
    } else {
        0.5 * from_db(level_dbm - wanted_dbm)
    }
}

fn loudest(levels_dbm: &[f64]) -> Option<usize> {
    let indexed = levels_dbm.iter().enumerate();
    indexed
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|(index, _)| index)
}

/// Power from other transmitters entering the receiver channel, milliwatts.
fn resolve_field(
    seen: Seen,
    station: &Station,
    wanted: &Heard<Seen>,
    courses: &[(&Station, Heard<Seen>)],
    glides: &[Heard<f64>],
    listener: &Listener,
    scene: RfScene<'_>,
) -> Result<Option<Field>, NavaidError> {
    let share = |heard: &Heard<Seen>| garble(heard.level_dbm, wanted.level_dbm);
    let field = match (seen, station.facility) {
        (Seen::Radial(_), _) => {
            let (mut sin, mut cos) = (0.0, 0.0);
            for (_, heard) in courses {
                if let Some(Seen::Radial(radial_deg)) = heard.reading {
                    let radial = radial_deg.to_radians();
                    sin += share(heard) * libm::sin(radial);
                    cos += share(heard) * libm::cos(radial);
                }
            }
            Field::Vor {
                radial_deg: libm::atan2(sin, cos).to_degrees().rem_euclid(360.0),
            }
        }
        (Seen::Ddm(_), Facility::Localizer(localizer)) => {
            let (mut ddm, mut whole) = (0.0, 0.0);
            for (_, heard) in courses {
                if let Some(Seen::Ddm(one)) = heard.reading {
                    ddm += share(heard) * one;
                    whole += share(heard);
                }
            }
            let levels: Vec<f64> = glides.iter().map(|heard| heard.level_dbm).collect();
            let glide_mw = interference_mw(
                scene,
                listener,
                station.khz,
                ils::GLIDE_HZ,
                GLIDE_BANDWIDTH_HZ,
                GLIDE_FLAG_DBM,
                -LINE_LOSS_DB,
            )?;
            let glide = strongest(&levels, glide_mw, GLIDE_FLAG_DBM).and_then(|i| glides.get(i));
            Field::Localizer {
                course_deg: localizer.magnetic_course_deg,
                ddm: ddm / whole,
                glide_ddm: glide.and_then(|heard| heard.reading),
            }
        }
        (Seen::Ddm(_), Facility::Vor(_)) => return Ok(None),
    };
    Ok(Some(field))
}

fn interference_mw(
    scene: RfScene<'_>,
    listener: &Listener,
    khz: u32,
    frequency_hz: f64,
    bandwidth_hz: f64,
    flag_dbm: f64,
    gain_db: f64,
) -> Result<f64, NavaidError> {
    if scene.emitters.is_empty() {
        return Ok(0.0);
    }
    let band = Band {
        center_hz: frequency_hz,
        width_hz: bandwidth_hz,
    };
    scene
        .interference_mw(
            &Antenna::Aloft(listener.position),
            &band,
            flag_dbm - LEAST_LEAD_DB,
            gain_db,
            |_| gain_db,
        )
        .map_err(|source| NavaidError::Path {
            ident: String::from("emitter"),
            khz,
            source,
        })
}

/// The loudest signal, if it reaches `flag_dbm` and leads the rest together.
fn strongest(levels_dbm: &[f64], others_mw: f64, flag_dbm: f64) -> Option<usize> {
    let index = loudest(levels_dbm)?;
    let level_dbm = *levels_dbm.get(index)?;
    let all: f64 = levels_dbm.iter().map(|level| from_db(*level)).sum();
    let rest = (all - from_db(level_dbm)).max(0.0) + others_mw;
    let leads = rest <= 0.0 || level_dbm - to_db(rest) >= LEAST_LEAD_DB;
    (level_dbm >= flag_dbm && leads).then_some(index)
}
