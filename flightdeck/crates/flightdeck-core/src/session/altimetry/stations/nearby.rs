//! A single search covers the current position, including negative results.
//! Keep the selected station through small changes in relative distance.
use super::{FEET_TO_METRES, LatLon, Report, Reports, Station, airport};
use great_circle::{METRES_PER_NM, Sphere};

const RANGE_NM: f64 = 100.;
const HANDOFF_NM: f64 = 5.;
const MOVE_NM: f64 = 0.2;
const REFRESH_MS: u64 = 5000;
// Great-circle round trips can differ by a few millionths of a metre.
const ROUNDING_NM: f64 = 1e-9;

#[derive(Default, Clone)]
pub(in crate::session::altimetry) struct Nearby {
    pub(in crate::session::altimetry) station: Option<Station>,
    pub(in crate::session::altimetry) airport: Option<(String, f64)>,
}

pub(super) struct Search {
    origin: LatLon,
    start: u64,
    pub(super) until: u64,
    ground: bool,
    field_center: Option<LatLon>,
    result: Nearby,
}

fn distance_nm(a: LatLon, b: LatLon) -> f64 {
    Sphere::EARTH.distance_m(a, b) / METRES_PER_NM
}

impl Reports {
    pub(in crate::session::altimetry) fn nearby(
        &mut self,
        pos: LatLon,
        now: u64,
        ground: bool,
    ) -> Nearby {
        if let Some(found) = self.cached(pos, now, ground) {
            return found;
        }
        let (station, until) = self.nearest(pos, now);
        let field = if ground { airport(pos) } else { None };
        let field_center = field.as_ref().map(|f| f.center);
        let result = Nearby {
            station,
            airport: field.map(|f| f.field),
        };
        self.cache = Some(Search {
            origin: pos,
            start: now,
            until,
            ground,
            field_center,
            result: result.clone(),
        });
        result
    }

    fn cached(&self, pos: LatLon, now: u64, ground: bool) -> Option<Nearby> {
        let search = self.cache.as_ref()?;
        if now < search.start || now >= search.until || (ground && !search.ground) {
            return None;
        }
        let moved = pos != search.origin;
        if moved && distance_nm(pos, search.origin) > MOVE_NM + ROUNDING_NM {
            return None;
        }
        let mut found = search.result.clone();
        if !ground
            || moved
                && search.field_center.is_some_and(|p| {
                    Sphere::EARTH.distance_m(pos, p) > super::FIELD_RADIUS_KM * 1000.
                })
        {
            found.airport = None;
        }
        // Even a short move can put the incumbent beyond 100 NM. Check only
        // that report, without walking the collection again.
        if moved && let Some(s) = &mut found.station {
            s.distance_nm = distance_nm(pos, self.entries.get(&s.id)?.position);
            if s.distance_nm > RANGE_NM {
                return None;
            }
        }
        Some(found)
    }

    fn nearest(&self, pos: LatLon, now: u64) -> (Option<Station>, u64) {
        #[cfg(test)]
        super::tests::REPORT_SCANS.set(super::tests::REPORT_SCANS.get().wrapping_add(1));
        let current = self.cache.as_ref().and_then(|c| c.result.station.as_ref());
        let mut until = now.saturating_add(REFRESH_MS);
        let mut closest: Option<(&str, &Report, f64)> = None;
        let mut incumbent = None;
        for (id, r) in &self.entries {
            if r.expires <= now {
                continue;
            }
            until = until.min(r.expires);
            let nm = distance_nm(pos, r.position);
            if !nm.is_finite() || nm > RANGE_NM {
                continue;
            }
            let candidate = (id.as_str(), r, nm);
            if current.is_some_and(|s| s.id == *id) {
                incumbent = Some(candidate);
            }
            if closest.is_none_or(|(_, _, best)| nm < best) {
                closest = Some(candidate);
            }
        }
        let chosen = match (incumbent, closest) {
            (Some(old), Some(best)) if old.2 - best.2 + ROUNDING_NM < HANDOFF_NM => Some(old),
            (_, best) => best,
        };
        let station = chosen.map(|(id, r, distance_nm)| Station {
            id: id.into(),
            in_hg: r.inches,
            observed: r.issued,
            elevation_ft: flightbag_airports::builtin()
                .by_code(id)
                .map(|(_, apt)| f64::from(apt.elevation_msl_m) / FEET_TO_METRES),
            distance_nm,
        });
        (station, until)
    }
}
