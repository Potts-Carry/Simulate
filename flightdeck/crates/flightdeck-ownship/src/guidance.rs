//! Panel guidance is independent of the ordered flight plan.

use crate::{ActiveRoute, OwnshipState, PlanetaryReference, RouteWaypoint};
use geodesy::{Geodetic, wgs84_inverse};

/// Active navigation command from the panel.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum PanelGuidance {
    /// No guidance.
    #[default]
    None,
    /// Sequenced leg.
    Leg {
        /// Starting waypoint.
        from: RouteWaypoint,
        /// Destination waypoint.
        to: RouteWaypoint,
    },
    /// Direct flight to one waypoint.
    DirectTo {
        /// Origin when supplied by the panel.
        origin: Option<RouteWaypoint>,
        /// Destination waypoint.
        to: RouteWaypoint,
    },
    /// Selected course through a fix, independent of the flight plan.
    Obs {
        /// Course reference point.
        fix: RouteWaypoint,
        /// Inbound true azimuth at the fix.
        course_true_deg: f64,
        /// Inbound magnetic course if variation is available.
        course_mag_deg: Option<f64>,
    },
}

/// OBS displacement in the tangent plane at the fix, in nautical miles.
pub struct ObsDeviation {
    /// Signed distance past the perpendicular.
    pub along_nm: f64,
    /// Positive when the selected course lies to the right.
    pub cross_nm: f64,
    /// Latched direction of passage.
    pub from: bool,
}

impl RouteWaypoint {
    /// Surface distance in nautical miles when both coordinates are known.
    #[must_use]
    pub fn distance_nm(&self, lat: f64, lon: f64) -> Option<f64> {
        if !self.has_coords {
            return None;
        }
        let a = Geodetic::from_degrees(self.latitude_deg, self.longitude_deg, 0.);
        let b = Geodetic::from_degrees(lat, lon, 0.);
        if a == b {
            return Some(0.);
        }
        Some(wgs84_inverse(a, b)?.distance_m / 1852.)
    }
}

impl ActiveRoute {
    /// Replaces guidance and maintains legacy leg fields for existing instrument feeds.
    pub fn set_guidance(&mut self, guidance: PanelGuidance) {
        if !matches!((&self.panel_guidance, &guidance),
            (PanelGuidance::Obs {fix: a, course_true_deg: x, ..}, PanelGuidance::Obs {fix: b, course_true_deg: y, ..})
            if a == b && x == y)
        {
            self.obs_from = false;
        }
        (self.active_leg, self.direct_to) = match &guidance {
            PanelGuidance::Leg { from, to } => (Some((from.clone(), to.clone())), Some(to.clone())),
            PanelGuidance::DirectTo { origin, to } => {
                (origin.clone().map(|p| (p, to.clone())), Some(to.clone()))
            }
            PanelGuidance::None | PanelGuidance::Obs { .. } => (None, None),
        };
        self.panel_guidance = guidance;
    }
}

impl OwnshipState {
    /// Decodes an explicit double-dot command. Only a bare ON origin may encode OBS.
    pub fn apply_panel_pair(&mut self, origin: &RouteWaypoint, to: &RouteWaypoint, bare_on: bool) {
        let course = bare_on.then(|| self.obs_course(origin, to)).flatten();
        let guidance = if let Some(course_true_deg) = course {
            PanelGuidance::Obs {
                fix: to.clone(),
                course_true_deg,
                course_mag_deg: None,
            }
        } else {
            PanelGuidance::DirectTo {
                origin: Some(origin.clone()),
                to: to.clone(),
            }
        };
        self.route.set_guidance(guidance);
        self.refresh_panel_guidance();
    }

    fn obs_course(&self, origin: &RouteWaypoint, to: &RouteWaypoint) -> Option<f64> {
        if !origin.has_coords || !to.has_coords {
            return None;
        }
        let inverse = wgs84_inverse(
            Geodetic::from_degrees(to.latitude_deg, to.longitude_deg, 0.),
            Geodetic::from_degrees(origin.latitude_deg, origin.longitude_deg, 0.),
        )?;
        if (inverse.distance_m / 1852. - 500.).abs() > 0.3 {
            return None;
        }
        if self.gnss_valid
            && let (Some(lat), Some(lon)) = (self.latitude_deg, self.longitude_deg)
            && origin.distance_nm(lat, lon)? <= 5.
        {
            return None;
        }
        Some((inverse.initial_deg + 180.).rem_euclid(360.))
    }

    /// Refreshes variation and latches the TO/FROM indication across position updates.
    pub fn refresh_panel_guidance(&mut self) {
        if let PanelGuidance::Obs {
            course_true_deg,
            course_mag_deg,
            ..
        } = &mut self.route.panel_guidance
        {
            *course_mag_deg = self
                .panel_variation_deg_east
                .or(self.magnetic_variation_deg_east)
                .filter(|variation| variation.is_finite())
                .map(|variation| (*course_true_deg - variation).rem_euclid(360.));
            if let Some(dev) = self.obs_deviation() {
                self.route.obs_from = dev.from;
            }
        }
    }

    /// Projects displacement onto the selected course and its normal at the fix.
    #[must_use]
    pub fn obs_deviation(&self) -> Option<ObsDeviation> {
        let PanelGuidance::Obs {
            fix,
            course_true_deg,
            ..
        } = &self.route.panel_guidance
        else {
            return None;
        };
        let planet = PlanetaryReference::earth_wgs84_egm96();
        self.valid_body_geodetic(&planet)?;
        let base = planet.geodetic_from_datum(fix.latitude_deg, fix.longitude_deg, 0.);
        let own = planet.geodetic_from_datum(self.latitude_deg?, self.longitude_deg?, 0.);
        let offset = planet.enu_between(&base, &own);
        let (east, north) = libm::sincos(course_true_deg.to_radians());
        let along_nm = (offset.x * east + offset.y * north) / 1852.;
        let cross_nm = (offset.y * east - offset.x * north) / 1852.;
        let from = if along_nm.abs() < 0.02 {
            self.route.obs_from
        } else {
            along_nm > 0.
        };
        Some(ObsDeviation {
            along_nm,
            cross_nm,
            from,
        })
    }
}
