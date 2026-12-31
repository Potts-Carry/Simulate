//! Build captions, direction and both map overlays from a single timed snapshot.
use super::super::fresh_position;
use super::{Cache, Entry, Point, Sight, distance, geometry, point};
use flightdeck_link::connext::plan::hold::PanelHold;
use flightdeck_ownship::{OwnshipState, RouteWaypoint, TelemetryGroup, guidance::PanelGuidance};
use serde_json::{Value, json};

fn course_label(true_deg: f64, mag: Option<f64>) -> String {
    let north = if mag.is_some() { "M" } else { "T" };
    let rounded = mag.unwrap_or(true_deg).round() as u16;
    let course = if rounded == 0 { 360 } else { rounded };
    format!("{course:03}°{north}")
}

impl Cache {
    fn project(&mut self, own: &OwnshipState, fix: &RouteWaypoint, course: f64) -> Option<Sight> {
        use geographiclib_rs::{Geodesic, InverseGeodesic};
        let (lat, lon) = (own.latitude_deg?, own.longitude_deg?);
        let key = (Point::at(fix), course, lat, lon, own.route.obs_from);
        if let Some(hit) = self.sight.filter(|s| s.key == key) {
            return Some(hit);
        }
        let from = own.obs_deviation()?.from;
        let (meters, bearing, _, _): (f64, f64, f64, f64) =
            Geodesic::wgs84().inverse(fix.latitude_deg, fix.longitude_deg, lat, lon);
        let nm = meters / 1852.;
        let extent = (-nm * (bearing - course).to_radians().cos()).max(40.);
        self.sight = Some(Sight {
            key,
            from,
            nm,
            extent,
        });
        #[cfg(test)]
        {
            self.projections = self.projections.wrapping_add(1);
        }
        self.sight
    }

    pub(super) fn command(&mut self, own: &OwnshipState, age: &str) -> Value {
        let fresh = fresh_position(own, self.now);
        match &own.route.panel_guidance {
            PanelGuidance::None => json!({"kind":"none"}),
            PanelGuidance::Leg { from, to } => {
                json!({"kind":"leg","from":point(from),"to":point(to)})
            }
            PanelGuidance::DirectTo { origin, to } => {
                let mut text = format!("Direct-To {}", to.ident);
                if fresh
                    && let (Some(lat), Some(lon)) = (own.latitude_deg, own.longitude_deg)
                    && let Some(nm) = to.distance_nm(lat, lon)
                {
                    text.push_str(" · ");
                    text.push_str(&distance(nm));
                }
                text.push_str(age);
                json!({"kind":"direct_to","origin":origin.as_ref().map(point),"to":point(to),"text":text})
            }
            PanelGuidance::Obs {
                fix,
                course_true_deg,
                course_mag_deg,
            } => {
                let label = format!("OBS {}", course_label(*course_true_deg, *course_mag_deg));
                let mut text = format!("{label} → {}", fix.ident);
                let dev = fresh
                    .then(|| self.project(own, fix, *course_true_deg))
                    .flatten();
                let extent = dev.map_or(40., |d| d.extent);
                if let Some(d) = dev {
                    text.push_str(" · ");
                    text.push_str(&distance(d.nm));
                    text.push_str(if d.from { " FROM" } else { " TO" });
                }
                text.push_str(age);
                let key = (Point::at(fix), *course_true_deg, extent);
                if self.obs.as_ref().is_none_or(|(old, _)| *old != key) {
                    self.obs = Some((key, geometry::course(key.0, key.1, key.2)));
                    #[cfg(test)]
                    {
                        self.builds.0 = self.builds.0.wrapping_add(1);
                    }
                }
                json!({"kind":"obs","fix":point(fix),"course_true_deg":course_true_deg,
                    "course_mag_deg":course_mag_deg,"is_from":dev.map(|d|d.from),"text":text,
                    "label":format!("{label}{age}"),"obs":self.obs.as_ref().map(|(_,line)|line)})
            }
        }
    }

    pub(super) fn pattern(&mut self, own: &OwnshipState, h: &PanelHold, age: &str) -> Value {
        let fix = &h.fix;
        let name = &fix.ident;
        let stale = !age.is_empty();
        let Some(details) = h.details else {
            self.hold = None;
            self.entry = Entry::default();
            let text = format!("Hold at {name}, see panel{age}");
            return json!({"fix":point(fix),"text":text,"label":text,"stale":stale});
        };
        let wire = details.inbound_deg;
        let east = own
            .panel_variation_deg_east
            .or(own.magnetic_variation_deg_east);
        let courses = super::reference::HOLD_REFERENCE.resolve(f64::from(wire), east);
        let minutes = f64::from(details.tenths) / 10.;
        let mut text = format!("HOLD {name} · {wire:03}° inbound · right · {minutes} min");
        let moving = fresh_position(own, self.now)
            && own
                .clock
                .age_ms(TelemetryGroup::GroundVector, self.now)
                .is_some_and(|ms| ms <= 3000.);
        let speed = own
            .ground_speed_kt
            .filter(|kt| moving && kt.is_finite() && *kt > 0.);
        let mut label = format!("HOLD {name}");
        let mut track = None;
        if courses.draw.is_none() {
            label.push_str(" · see panel for course");
        }
        if let (Some(kt), Some(inbound)) = (speed, courses.draw)
            && fix.has_coords
        {
            let center = Point::at(fix);
            if self.hold.as_ref().is_none_or(|((p, c, m, v), _)| {
                (*p, *c, *m) != (center, inbound, details.tenths) || (v - kt).abs() >= 5.
            }) {
                self.hold = Some((
                    (center, inbound, details.tenths, kt),
                    geometry::track(center, inbound, details.tenths, kt),
                ));
                #[cfg(test)]
                {
                    self.builds.1 = self.builds.1.wrapping_add(1);
                }
            }
            track = self.hold.as_ref().map(|(_, path)| path);
            label.push_str(" · approximate");
        }
        if moving
            && fix.has_coords
            && speed.is_some()
            && let Some((first, other)) = courses.entries
            && let Some(trk) = own.ground_track_true_deg.filter(|v| v.is_finite())
        {
            let entry = self.entry.update(first, other, trk);
            text.push_str(&format!(" · {entry} entry"));
        }
        text.push_str(age);
        label.push_str(age);
        json!({"fix":point(fix),"text":text,"label":label,"stale":stale,"track":track})
    }
}
