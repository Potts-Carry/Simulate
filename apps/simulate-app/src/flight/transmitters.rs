//! Transmitters set up to spoil what others receive.
//!
//! They belong to the scenario, like the weather: the crew learns of them only by what their
//! own receivers make of the noise.

use glam::DVec3;
use sim_core::SimInstant;
use sim_geo::{BodyEllipsoid, LocalFrame, ecef_to_geodetic};
use sim_rf::{Antenna, Band, Emitter, GroundTrack, to_db};

use super::Flight;
use crate::esc_menu::Step;

#[cfg(test)]
mod tests;

/// How far ahead of the aircraft a transmitter is set up, metres.
const AHEAD_M: f64 = 3_000.0;
/// Height of its antenna over the ground, metres: on the roof of a van.
const ROOF_M: f64 = 3.0;

/// What one can set up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Jammer {
    /// Nothing.
    #[default]
    None,
    /// A satellite jammer as people buy them against trackers in vans.
    Portable,
    /// A satellite jammer that denies a whole region.
    Regional,
    /// One that fills the band the X500's radio hops over.
    DroneLink,
    /// One on the frequencies of both the WP-3D's storm radars.
    StormRadar,
}

impl Jammer {
    /// The next kind, wrapping.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::None => Self::Portable,
            Self::Portable => Self::Regional,
            Self::Regional => Self::DroneLink,
            Self::DroneLink => Self::StormRadar,
            Self::StormRadar => Self::None,
        }
    }

    /// The kind before, wrapping.
    #[must_use]
    pub const fn previous(self) -> Self {
        match self {
            Self::None => Self::StormRadar,
            Self::Portable => Self::None,
            Self::Regional => Self::Portable,
            Self::DroneLink => Self::Regional,
            Self::StormRadar => Self::DroneLink,
        }
    }

    /// Human-readable name.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::None => "OFF",
            Self::Portable => "GPS, 0.6 W",
            Self::Regional => "GPS, 1 KW",
            Self::DroneLink => "915 MHZ, 10 W",
            Self::StormRadar => "RADAR, 1 KW",
        }
    }

    /// Middle and width of what it fills, hertz, and what it radiates, watts.
    ///
    /// The portable one is the strongest that Mitch and others measured (ION GNSS 2011, table
    /// 2, number 11). The others are assumed.
    const fn waves(self) -> &'static [(f64, f64, f64)] {
        match self {
            Self::None => &[],
            Self::Portable => &[(1_575.42e6, 12.0e6, 0.642)],
            Self::Regional => &[(1_575.42e6, 20.0e6, 1_000.0)],
            Self::DroneLink => &[(921.5e6, 13.0e6, 10.0)],
            Self::StormRadar => &[(5.370e9, 5.0e6, 1_000.0), (9.315e9, 5.0e6, 1_000.0)],
        }
    }
}

/// The transmitters that are set up, and since when.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Transmitters {
    jammer: Jammer,
    since: SimInstant,
    emitters: Vec<Emitter>,
}

impl Transmitters {
    /// Those on the air at `at`. A flight wound back to before they came on is without them.
    pub(super) fn on_air(&self, at: SimInstant) -> &[Emitter] {
        if at < self.since { &[] } else { &self.emitters }
    }
}

impl Flight {
    /// The jammer that is set up, or `None` in a flight whose receivers none can spoil.
    #[must_use]
    pub fn jammer(&self) -> Option<Jammer> {
        let earth = self.world().body() == BodyEllipsoid::WGS84;
        (earth && self.free_vehicle().is_some()).then_some(self.transmitters.jammer)
    }

    /// Sets up the next or the previous kind of jammer.
    pub fn step_jammer(&mut self, step: Step) {
        if let Some(jammer) = self.jammer() {
            self.set_jammer(match step {
                Step::Next => jammer.next(),
                Step::Prev => jammer.previous(),
            });
        }
    }

    /// Sets `jammer` up on the ground ahead of the aircraft, in place of the last one.
    pub fn set_jammer(&mut self, jammer: Jammer) {
        let state = self.vehicle_state();
        let here = ecef_to_geodetic(state.position_ecef);
        let nose = LocalFrame::at(&here).ecef_to_ned_vector(state.attitude * DVec3::X);
        let track = GroundTrack::from_bearing(&here, nose.y.atan2(nose.x));
        let mut foot = track.point(AHEAD_M, 0.0);
        foot.height_m = self.surface.ellipsoidal_ground_m(&foot).unwrap_or(0.0);
        let emitters = jammer.waves().iter();
        let emitters = emitters.map(|&(center_hz, width_hz, radiated_w)| Emitter {
            antenna: Antenna::Mast {
                foot,
                height_m: ROOF_M,
            },
            band: Band {
                center_hz,
                width_hz,
            },
            radiated_dbm: 30.0 + to_db(radiated_w),
        });
        self.transmitters = Transmitters {
            jammer,
            since: self.now(),
            emitters: emitters.collect(),
        };
    }
}
