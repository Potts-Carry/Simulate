//! Which end of a runway is on the air.
//!
//! The two ends of a runway often share one frequency. Only the localizer of the end that
//! aircraft land on is switched on, with its glide slope and DME.

use core::f64::consts::PI;

use sim_geo::{Geodetic, geodetic_to_ecef};
use sim_rf::RfScene;

use crate::Listener;
use crate::catalog::{self, Facility, Station};

/// Farthest apart that two localizers of one airport stand, metres.
const AIRPORT_M: f64 = 10_000.0;
/// How far a localizer's course may lie from its runway's, radians: an offset approach.
const OFFSET_RAD: f64 = 0.35;
/// Headwind an end needs over the other before the tower turns the traffic round, m/s.
const TURNING_WIND_M_S: f64 = 1.0;
/// Height the tower reads its wind at, metres.
const ANEMOMETER_M: f64 = 10.0;

fn course_rad(station: &Station) -> Option<f64> {
    match station.facility {
        Facility::Localizer(localizer) => Some(localizer.true_course_rad),
        Facility::Vor(_) => None,
    }
}

/// Whether `station` is the localizer of the runway the aircraft is to land on.
pub(super) fn serves_runway(station: &Station, listener: &Listener) -> bool {
    let (Some(course), Some(runway)) = (course_rad(station), listener.runway) else {
        return false;
    };
    let threshold = geodetic_to_ecef(&Geodetic {
        height_m: 0.0,
        ..runway.threshold
    });
    let off = (course - runway.true_course_rad + PI).rem_euclid(2.0 * PI) - PI;
    off.abs() < OFFSET_RAD && station.site.origin.distance(threshold) < AIRPORT_M
}

/// Whether `station` is switched on: always, unless another localizer of its airport has its
/// frequency. Then the runway in use decides, and the wind where there is none.
pub(super) fn on_air(station: &Station, listener: &Listener, scene: RfScene<'_>) -> bool {
    let Some(course) = course_rad(station) else {
        return true;
    };
    let same_airport = |other: &&Station| {
        course_rad(other).is_some()
            && other.site.origin.distance(station.site.origin) < AIRPORT_M
            && other.ident != station.ident
    };
    let rivals = || catalog::tuned(station.khz).iter().filter(same_airport);
    if rivals().next().is_none() || serves_runway(station, listener) {
        return true;
    }
    if rivals().any(|other| serves_runway(other, listener)) {
        return false;
    }
    let mast = station.site.mast(ANEMOMETER_M, listener.geoid_m);
    // A tower that cannot tell the wind keeps to the first end listed.
    let wind = scene.air_at(0.0, &mast).map(|air| air.wind_ned_m_s).ok();
    let headwind = |course: f64| {
        wind.map_or(0.0, |wind| {
            -(wind.x * libm::cos(course) + wind.y * libm::sin(course))
        })
    };
    let mine = headwind(course);
    rivals().all(|other| {
        let gain = mine - course_rad(other).map_or(0.0, headwind);
        let listed_first = station.ident < other.ident;
        gain > TURNING_WIND_M_S || (gain >= -TURNING_WIND_M_S && listed_first)
    })
}
