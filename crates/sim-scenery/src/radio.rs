//! Offline VOR, localizer and glide slope fields for simulation. Station
//! declination sets the radials, independently of today's aircraft compass.
//! These are nominal service volumes. Terrain, NOTAMs, restricted sectors,
//! reflected signals and back courses are outside the model.

mod catalog;
#[cfg(test)]
mod tests;

use glam::DVec3;
use sim_geo::{Geodetic, LocalFrame, geodetic_to_ecef};

const NM: f64 = 1852.;
const FT: f64 = 0.3048;
const LOC_RANGE_NM: f64 = 18.;

#[derive(Debug, Clone, Copy)]
struct Antenna {
    origin: DVec3,
    local: LocalFrame,
    elevation_m: f64,
}

#[derive(Debug, Clone, Copy)]
struct Glide {
    antenna: Antenna,
    angle_deg: f64,
}

#[derive(Debug, Clone, Copy)]
enum Facility {
    Vor(u8),
    Localizer {
        course_deg: f64,
        glide: Option<Glide>,
    },
}

struct Station {
    site: Antenna,
    khz: u32,
    ident: [u8; 4],
    variation_deg: f64,
    facility: Facility,
}

/// A signal the tuned receiver can identify, in station reference axes.
/// The panel applies its selected course and indicator calibration separately.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reception {
    /// Frequency in kHz on a 50 kHz channel.
    pub khz: u32,
    /// Zero-padded ASCII identifier. Localizer identifiers include the I prefix.
    pub ident: [u8; 4],
    /// The transmitted navigation field.
    pub field: Field,
}

/// Geometric signals before an OBS setting or needle limit is applied.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Field {
    /// Magnetic radial from a VHF omnidirectional range.
    Vor {
        /// Clockwise from the station's magnetic north.
        radial_deg: f64,
    },
    /// Front-course localizer, optionally with its paired glide slope.
    Localizer {
        /// Published magnetic inbound course, degrees.
        course_deg: f64,
        /// Angular distance to the beam, positive to the right.
        right_deg: f64,
        /// Angular distance to the glide slope, positive above the aircraft.
        up_deg: Option<f64>,
    },
}

impl Field {
    /// Magnetic inbound course for a direct-to setting.
    #[must_use]
    pub fn inbound_deg(self) -> f64 {
        match self {
            Self::Vor { radial_deg } => (radial_deg + 180.).rem_euclid(360.),
            Self::Localizer { course_deg, .. } => course_deg,
        }
    }
}

/// The antenna on the aircraft. Horizontal offsets use the ellipsoid, while
/// vertical angles and service volumes use height above mean sea level.
#[derive(Debug, Clone, Copy)]
pub struct Listener {
    surface: DVec3,
    msl_m: f64,
    arrival_deg: Option<f64>,
}

impl Listener {
    /// Place the receiver at an ellipsoidal position with local geoid separation in metres.
    #[must_use]
    pub fn new(position: Geodetic, geoid_m: f64) -> Self {
        Self {
            surface: geodetic_to_ecef(&Geodetic {
                height_m: 0.,
                ..position
            }),
            msl_m: position.height_m - geoid_m,
            arrival_deg: None,
        }
    }

    /// Prefer the localizer serving this true inbound course when both
    /// reciprocal transmitters cover the runway. This does not change a beam.
    #[must_use]
    pub fn approach(mut self, true_course_deg: f64) -> Self {
        self.arrival_deg = Some(true_course_deg);
        self
    }

    /// Resolve co-channel signals by coverage, active approach, then distance.
    /// A previously received localizer can remain locked on the runway.
    #[must_use]
    pub fn receive(self, khz: u32) -> Option<Reception> {
        self.receive_locked(khz, None)
    }

    /// Keep an identified front course across the runway overlap. Signal
    /// loss clears the head. Beyond the original station’s service radius
    /// another airport on the same frequency can be acquired.
    #[must_use]
    pub fn receive_locked(self, khz: u32, locked: Option<[u8; 4]>) -> Option<Reception> {
        let stations = catalog::tuned(khz);
        let nearby = locked.filter(|id| {
            stations.iter().any(|s| {
                s.ident == *id
                    && self.surface.distance_squared(s.site.origin) <= (LOC_RANGE_NM * NM).powi(2)
            })
        });
        self.closest(stations, None, nearby)
    }

    /// One-shot search for an audible localizer or VOR. Hold the returned
    /// frequency when the aircraft moves to avoid silent retuning.
    #[must_use]
    pub fn nearest(self, localizer: bool) -> Option<Reception> {
        self.closest(catalog::stations(), Some(localizer), None)
    }

    fn closest(
        self,
        stations: &[Station],
        kind: Option<bool>,
        locked: Option<[u8; 4]>,
    ) -> Option<Reception> {
        let mut best = (2_u8, (130. * NM).powi(2));
        let mut found = None;
        for s in stations {
            if kind.is_some_and(|k| k != matches!(s.facility, Facility::Localizer { .. })) {
                continue;
            }
            let dist_sq = self.surface.distance_squared(s.site.origin);
            if dist_sq > (130. * NM).powi(2) {
                continue;
            }
            let mut rank = 0;
            if let Facility::Localizer { course_deg, .. } = s.facility {
                if locked.is_some_and(|id| id != s.ident) {
                    continue;
                }
                if let Some(active) = self.arrival_deg {
                    let delta =
                        (course_deg + s.variation_deg - active + 180.).rem_euclid(360.) - 180.;
                    rank = u8::from(delta.abs() > 20.);
                }
            }
            if (rank, dist_sq) < best
                && let Some(field) = s.sample(self)
            {
                best = (rank, dist_sq);
                found = Some(Reception {
                    khz: s.khz,
                    ident: s.ident,
                    field,
                });
            }
        }
        found
    }
}

impl Station {
    fn sample(&self, receiver: Listener) -> Option<Field> {
        let p = self
            .site
            .local
            .ecef_to_ned_vector(receiver.surface - self.site.origin);
        let range_nm = p.x.hypot(p.y) / NM;
        let height_m = receiver.msl_m - self.site.elevation_m;
        match self.facility {
            Facility::Vor(class) => {
                // Cone of confusion above the station. Also reject a
                // coincident horizontal position at zero height.
                if range_nm * NM <= (0.5 * height_m).max(20.)
                    || range_nm > vor_range_nm(class, height_m / FT)
                {
                    return None;
                }
                let radial_deg =
                    (p.y.atan2(p.x).to_degrees() - self.variation_deg).rem_euclid(360.);
                Some(Field::Vor { radial_deg })
            }
            Facility::Localizer { course_deg, glide } => {
                let (sin, cos) = (course_deg + self.variation_deg).to_radians().sin_cos();
                let inbound_m = -(p.x * cos + p.y * sin);
                let right_deg = (p.x * sin - p.y * cos).atan2(inbound_m).to_degrees();
                if inbound_m <= 0.
                    || height_m > 4500. * FT
                    || right_deg.abs() > 35.
                    || range_nm
                        > if right_deg.abs() <= 10. {
                            LOC_RANGE_NM
                        } else {
                            10.
                        }
                {
                    return None;
                }
                let up_deg = glide.and_then(|gs| {
                    let a = gs.antenna;
                    let offset = a.local.ecef_to_ned_vector(receiver.surface - a.origin);
                    let to_gs = -(offset.x * cos + offset.y * sin);
                    let angle = (receiver.msl_m - a.elevation_m).atan2(to_gs).to_degrees();
                    let ratio = angle / gs.angle_deg;
                    (right_deg.abs() <= 8.
                        && (0.0..=10. * NM).contains(&to_gs)
                        && (0.45..=1.75).contains(&ratio))
                    .then_some(gs.angle_deg - angle)
                });
                Some(Field::Localizer {
                    course_deg,
                    right_deg,
                    up_deg,
                })
            }
        }
    }
}

/// FAA standard VOR service volumes in nautical miles. Below the
/// published minimum use a conservative radio horizon for the simulator.
fn vor_range_nm(class: u8, h_ft: f64) -> f64 {
    let nominal: f64 = match class {
        b'T' if h_ft <= 12_000. => 25.,
        b'W' | b'H' if (18_000.0..=45_000.).contains(&h_ft) => 130.,
        b'W' | b'H' if (14_500.0..=60_000.).contains(&h_ft) => 100.,
        b'W' | b'V' if (5_000.0..18_000.).contains(&h_ft) => 70.,
        b'L' | b'H' | b'V' | b'W' if h_ft <= 18_000. => 40.,
        _ => 0.,
    };
    if h_ft < 1000. {
        nominal.min(1.23 * h_ft.max(0.).sqrt() + 6.)
    } else {
        nominal
    }
}
