//! Marker beacons, which shine a fan of radio straight up beside the approach.

use sim_spacetime::TICKS_PER_SECOND;

use crate::Listener;
use crate::catalog;
use crate::station::Site;

/// How the fan's length across the approach compares with its width along it: 4,200 to
/// 2,400 feet, the ellipse usually given for an outer marker.
const ASPECT: f64 = 4_200.0 / 2_400.0;
/// Farthest a marker is looked for, metres.
const NEAR_M: f64 = 6_000.0;

/// How much weaker a signal may be on high sensitivity than on low: the ratio of the 500 and
/// 1,500 microvolts that the U.S. Army sets its receiver R-1963/ARN to (TM 11-5826-257-24,
/// page 1-4). Those are voltages at the input of one make of receiver, so only their ratio is
/// used here, on a field strength.
const HIGH_GAIN: f64 = 3.0;

/// Which of an approach's markers it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MarkerKind {
    Outer,
    Middle,
    Inner,
}

/// One marker beacon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Marker {
    pub(crate) site: Site,
    pub(crate) kind: MarkerKind,
    /// Course of the approach it serves, radians true.
    pub(crate) true_course_rad: f64,
    /// Height of the glide path over it, metres.
    pub(crate) path_height_m: f64,
}

/// The position of a marker receiver's sensitivity switch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MarkerSensitivity {
    /// The lamps mark the place of the beacon.
    #[default]
    Low,
    /// They light earlier on the way to it, and go out later.
    High,
}

/// The three lamps of a marker receiver, lit in time with the tone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MarkerLamps {
    /// Blue: the outer marker.
    pub outer: bool,
    /// Amber: the middle marker.
    pub middle: bool,
    /// White: the inner marker.
    pub inner: bool,
}

impl Marker {
    /// Half the stretch of glide path the marker covers, metres; ICAO Annex 10, volume I,
    /// 3.1.7.3.1.
    fn half_length_m(&self) -> f64 {
        match self.kind {
            MarkerKind::Outer => 300.0,
            MarkerKind::Middle => 150.0,
            MarkerKind::Inner => 75.0,
        }
    }

    /// Whether the receiver aboard hears it over its threshold, 1.5 mV/m on low sensitivity.
    ///
    /// On the glide path the field is 3 mV/m over the marker and 1.5 at the ends of the
    /// stretch it covers. Higher up the fan is wider and fainter.
    pub(super) fn heard(&self, listener: &Listener, sensitivity: MarkerSensitivity) -> bool {
        let sight = self.site.sight(listener);
        if sight.ground_m() > NEAR_M || sight.up_m <= 1.0 || self.path_height_m <= 1.0 {
            return false;
        }
        let (along, across) = sight.along(self.true_course_rad);
        let half_m = self.half_length_m() * sight.up_m / self.path_height_m;
        let off = libm::hypot(along / half_m, across / (half_m * ASPECT));
        let gain = match sensitivity {
            MarkerSensitivity::Low => 1.0,
            MarkerSensitivity::High => HIGH_GAIN,
        };
        off * off <= 1.0 + libm::log2(gain * self.path_height_m / sight.up_m)
    }

    /// Whether the tone sounds `twelfths` of a second into its pattern.
    fn sounding(&self, twelfths: u128) -> bool {
        match self.kind {
            // Two dashes a second.
            MarkerKind::Outer => twelfths % 6 < 4,
            // Dots and dashes by turns.
            MarkerKind::Middle => !matches!(twelfths % 8, 1 | 6 | 7),
            // Six dots a second.
            MarkerKind::Inner => twelfths.is_multiple_of(2),
        }
    }
}

/// The marker lamps as they are lit at the aircraft, on a receiver switched to
/// `sensitivity`.
#[must_use]
pub fn lamps(listener: &Listener, sensitivity: MarkerSensitivity) -> MarkerLamps {
    let twelfths = listener.at.ticks_u128() * 12 / u128::from(TICKS_PER_SECOND);
    let mut lamps = MarkerLamps::default();
    for marker in &catalog::beacons().markers {
        if marker.heard(listener, sensitivity) && marker.sounding(twelfths) {
            match marker.kind {
                MarkerKind::Outer => lamps.outer = true,
                MarkerKind::Middle => lamps.middle = true,
                MarkerKind::Inner => lamps.inner = true,
            }
        }
    }
    lamps
}
