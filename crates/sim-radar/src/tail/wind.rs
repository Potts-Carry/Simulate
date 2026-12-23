//! Wind from two looks at the same air.
//!
//! One radar measures only the part of the wind along its beam. Where the
//! fore and the aft beam have both looked at one patch of air, the two parts
//! give the level wind. The method takes the air to rise nowhere, takes the
//! fall of the rain out by its reflectivity, and takes the storm to stand
//! still between the two looks.

use std::collections::VecDeque;
use std::sync::Arc;

use glam::Vec3;
use sim_geo::Geodetic;
use sim_rf::{GroundTrack, ICE_FALL_M_S, from_db, rain_fall_m_s};
use sim_spacetime::SimInstant;

use super::clearance::Clearance;
use super::pencil::Aim;
use super::{TailBeam, TailGate, TailSpec};

#[cfg(test)]
mod tests;

/// Side of the squares the looks are averaged over, metres. Sweeps of one beam
/// lie some 1.3 km apart, so each square is struck by both.
pub(super) const SQUARE_M: f64 = 2_000.0;
/// Height of the layers they are averaged over, metres.
pub(super) const LAYER_M: f64 = 1_000.0;
/// Mean radius of the Earth, for laying out the squares, metres.
const EARTH_M: f64 = 6_371_000.0;
/// Steepest ray used, as the sine of its slope: a steeper one sees more of the
/// falling rain than of the wind.
const STEEPEST: f64 = 0.5;
/// Fewest gates that make a look.
const LEAST_GATES: u32 = 3;
/// Least sine of the angle between two looks over the ground.
const LEAST_CROSSING: f64 = 0.4;
/// Longest time between two looks that still belong together, seconds.
const PAIR_S: f64 = 600.0;
/// How long worked-out winds are kept, seconds.
const KEPT_S: f64 = 1_800.0;
/// Height above which the rain is taken to have turned to ice, metres: the
/// usual melting level over warm seas.
const MELTING_M: f64 = 5_000.0;
/// Depth over which air thins by a factor of e in the lower atmosphere, metres.
const THINNING_M: f64 = 9_600.0;
/// One box of air, fixed to the Earth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Box3 {
    layer: i32,
    north: i32,
    east: i32,
}

impl Box3 {
    fn around(position: &Geodetic) -> Self {
        let north = (position.lat_rad * EARTH_M / SQUARE_M).floor();
        let east = (position.lon_rad / Self::east_step_rad(north)).floor();
        Self {
            layer: (position.height_m / LAYER_M).floor() as i32,
            north: north as i32,
            east: east as i32,
        }
    }

    /// Longitude across one square of the row `north`.
    fn east_step_rad(north: f64) -> f64 {
        let lat_rad = (north + 0.5) * SQUARE_M / EARTH_M;
        SQUARE_M / (EARTH_M * libm::cos(lat_rad).max(0.01))
    }

    fn middle(self) -> Geodetic {
        let north = f64::from(self.north);
        Geodetic {
            lat_rad: (north + 0.5) * SQUARE_M / EARTH_M,
            lon_rad: (f64::from(self.east) + 0.5) * Self::east_step_rad(north),
            height_m: (f64::from(self.layer) + 0.5) * LAYER_M,
        }
    }
}

/// Sums over the gates of one beam in one box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Look {
    place: Box3,
    direction: Vec3,
    /// Speed of the wind along the beam, the rain's fall taken out.
    speed: f32,
    gates: u32,
}

impl Look {
    fn join(&mut self, other: &Self) {
        self.direction += other.direction;
        self.speed += other.speed;
        self.gates = self.gates.wrapping_add(other.gates);
    }
}

/// The looks along one ray, gates in the ring of ground echo left out.
pub(super) fn looks_along(
    spec: &TailSpec,
    aim: &Aim,
    clearance: &Clearance,
    gates: &[TailGate],
) -> Vec<Look> {
    if aim.axis.z.abs() > STEEPEST {
        return Vec::new();
    }
    let track = GroundTrack::from_bearing(&aim.antenna, libm::atan2(aim.axis.y, aim.axis.x));
    let mut looks: Vec<Look> = Vec::new();
    for (gate, n) in gates.iter().zip(0u32..) {
        let (Some(speed), Some(dbz)) = (gate.speed_m_s(), gate.dbz()) else {
            continue;
        };
        let range_m = (f64::from(n) + 0.5) * spec.gate_m;
        if clearance.in_ring(range_m) {
            continue;
        }
        let height_m = clearance.height_m(range_m);
        let distance_m = clearance
            .earth
            .ground_distance_m(range_m, clearance.elevation_rad);
        let look = Look {
            place: Box3::around(&track.point(distance_m, height_m)),
            direction: aim.axis.as_vec3(),
            speed: speed - (fall_m_s(f64::from(dbz), height_m) * aim.axis.z) as f32,
            gates: 1,
        };
        match looks.last_mut().filter(|last| last.place == look.place) {
            Some(last) => last.join(&look),
            None => looks.push(look),
        }
    }
    looks
}

/// Fall of the rain or ice behind a reading of `dbz` at `height_m`.
fn fall_m_s(dbz: f64, height_m: f64) -> f64 {
    if height_m > MELTING_M {
        return ICE_FALL_M_S;
    }
    rain_fall_m_s(from_db(dbz), 1.225 * libm::exp(-height_m / THINNING_M))
}

/// Level wind at one place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindEstimate {
    /// Middle of the air it was measured over.
    pub position: Geodetic,
    /// Speed toward the north, m/s.
    pub north_m_s: f64,
    /// Speed toward the east, m/s.
    pub east_m_s: f64,
}

/// The winds that one sweep completed.
#[derive(Debug, Clone, PartialEq)]
pub struct WindSheet {
    /// When the sweep ended.
    pub at: SimInstant,
    /// One wind for each box of air both beams have seen.
    pub winds: Vec<WindEstimate>,
}

/// The looks of one sweep, in order of place.
#[derive(Debug, PartialEq)]
struct SweepLooks {
    beam: TailBeam,
    at: SimInstant,
    looks: Vec<Look>,
}

/// Recent sweeps, and the winds made from them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct WindLog {
    sweeps: VecDeque<Arc<SweepLooks>>,
    sheets: VecDeque<Arc<WindSheet>>,
}

impl WindLog {
    pub(super) fn sheets(&self) -> impl Iterator<Item = &WindSheet> {
        self.sheets.iter().map(AsRef::as_ref)
    }

    /// Takes in a finished sweep and pairs it with the newest looks the other
    /// beam had at the same air.
    pub(super) fn add_sweep(&mut self, beam: TailBeam, at: SimInstant, mut looks: Vec<Look>) {
        looks.sort_by_key(|look| look.place);
        looks.dedup_by(|next, kept| {
            let same = next.place == kept.place;
            if same {
                kept.join(next);
            }
            same
        });
        looks.retain(|look| look.gates >= LEAST_GATES);
        let fresh = |then: SimInstant, span_s: f64| at.duration_since(then).as_seconds() <= span_s;
        self.sweeps.retain(|sweep| fresh(sweep.at, PAIR_S));
        self.sheets.retain(|sheet| fresh(sheet.at, KEPT_S));
        let mut winds = Vec::new();
        let mut open: Vec<&Look> = looks.iter().collect();
        for sweep in self.sweeps.iter().rev().filter(|s| s.beam != beam) {
            open = pair_off(&open, &sweep.looks, &mut winds);
        }
        winds.sort_by_key(|(place, _)| *place);
        if !winds.is_empty() {
            let winds = winds.into_iter().map(|(_, wind)| wind).collect();
            self.sheets.push_back(Arc::new(WindSheet { at, winds }));
        }
        self.sweeps
            .push_back(Arc::new(SweepLooks { beam, at, looks }));
    }
}

/// Solves each of `open` that `others` saw too, and returns the rest. Both are
/// in order of place.
fn pair_off<'a>(
    open: &[&'a Look],
    others: &[Look],
    winds: &mut Vec<(Box3, WindEstimate)>,
) -> Vec<&'a Look> {
    let mut others = others.iter().peekable();
    let mut rest = Vec::with_capacity(open.len());
    for look in open {
        while others.next_if(|other| other.place < look.place).is_some() {}
        let wind = others
            .peek()
            .filter(|other| other.place == look.place)
            .and_then(|other| solve(look, other));
        match wind {
            Some(wind) => winds.push((look.place, wind)),
            None => rest.push(*look),
        }
    }
    rest
}

/// The level wind that shows `a` and `b` their speeds, or `None` where the two
/// beams cross too flatly to tell.
fn solve(a: &Look, b: &Look) -> Option<WindEstimate> {
    let mean = |look: &Look| {
        let count = f64::from(look.gates);
        (
            look.direction.as_dvec3() / count,
            f64::from(look.speed) / count,
        )
    };
    let ((da, sa), (db, sb)) = (mean(a), mean(b));
    let crossing = da.x * db.y - da.y * db.x;
    if crossing.abs() < LEAST_CROSSING {
        return None;
    }
    Some(WindEstimate {
        position: a.place.middle(),
        north_m_s: (sa * db.y - sb * da.y) / crossing,
        east_m_s: (da.x * sb - db.x * sa) / crossing,
    })
}
