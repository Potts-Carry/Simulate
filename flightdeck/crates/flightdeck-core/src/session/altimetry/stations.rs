//! METARs expire from observation time using host UTC at receipt, then uptime.
//! Neither the navigator clock nor the position of a UAT tower is a station fix.
use flightbag::AerodromeTier;
use flightdeck_link::fisb::FisBDecodedEvent;
use flightdeck_map::navdata::NavdataStore;
use flightdeck_ownship::{FEET_TO_METRES, altimetry::Station};
use flightdeck_planning::terminal::parse_observations;
use great_circle::LatLon;
use std::collections::BTreeMap;
use time::{OffsetDateTime, Time};

mod nearby;
#[cfg(test)]
mod tests;

const MAX_AGE_S: i64 = 90 * 60;

#[derive(Default)]
pub(in crate::session) struct Reports {
    entries: BTreeMap<String, Report>,
    cache: Option<nearby::Search>,
}

struct Report {
    position: LatLon,
    issued: i64,
    expires: u64,
    inches: f64,
}

impl Reports {
    pub(in crate::session) fn awc(&mut self, data: &[u8], utc: i64, now: u64) {
        let Ok(obs) = parse_observations(data) else {
            return;
        };
        for o in obs {
            let Some(inches) = setting(&o.raw).or(o.altimeter_in_hg) else {
                continue;
            };
            self.insert(
                &o.station,
                (o.latitude_deg, o.longitude_deg),
                o.observed_unix,
                inches,
                utc,
                now,
            );
        }
    }

    pub(in crate::session) fn fisb(
        &mut self,
        events: &[FisBDecodedEvent],
        nav: &NavdataStore,
        utc: i64,
        now: u64,
    ) {
        for event in events {
            let FisBDecodedEvent::TextReports { reports, .. } = event else {
                continue;
            };
            for r in reports {
                if matches!(r.report_type.as_deref(), Some("METAR" | "SPECI"))
                    && let Some(id) = r.location.as_deref()
                    && let Some(coords) = nav.station_position(id)
                    && let Some(issued) =
                        r.issue_time.as_deref().and_then(|stamp| issue(stamp, utc))
                    && let Some(inches) = setting(&r.text)
                {
                    self.insert(id, coords, issued, inches, utc, now);
                }
            }
        }
    }

    fn insert(
        &mut self,
        id: &str,
        (lat, lon): (f64, f64),
        issued: i64,
        inches: f64,
        utc: i64,
        now: u64,
    ) {
        let age = utc.saturating_sub(issued);
        if issued <= 0
            || !(0..MAX_AGE_S).contains(&age)
            || !(3..=4).contains(&id.len())
            || !id
                .bytes()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            || !(-90.0..=90.).contains(&lat)
            || !(-180.0..=180.).contains(&lon)
            || !(850.0..=1100.).contains(&(inches * 33.863_89))
        {
            return;
        }
        let expires = now.saturating_add((MAX_AGE_S - age) as u64 * 1000);
        if let Some(old) = self.entries.get_mut(id) {
            if issued == old.issued {
                if expires < old.expires {
                    old.expires = expires;
                    if let Some(cache) = &mut self.cache {
                        cache.until = cache.until.min(expires);
                    }
                }
                return;
            }
            if issued < old.issued && old.expires > now {
                return;
            }
        }
        if self.entries.len() >= 8192 && !self.entries.contains_key(id) {
            self.entries.retain(|_, v| v.expires > now);
            if self.entries.len() >= 8192 {
                return;
            }
        }
        // Keep the incumbent for distance hysteresis when the next frame searches.
        if let Some(cache) = &mut self.cache {
            cache.until = 0;
        }
        self.entries.insert(
            id.into(),
            Report {
                position: LatLon::new(lat, lon),
                issued,
                expires,
                inches: (inches * 100.).round() / 100.,
            },
        );
    }

    pub(super) fn current(&self, station: &Station, now: u64) -> bool {
        self.entries
            .get(&station.id)
            .is_some_and(|r| r.issued == station.observed && r.expires > now)
    }
}

const FIELD_RADIUS_KM: f64 = 2.;

struct Airport {
    center: LatLon,
    field: (String, f64),
}

fn airport(pos: LatLon) -> Option<Airport> {
    #[cfg(test)]
    tests::AIRPORT_SCANS.set(tests::AIRPORT_SCANS.get().wrapping_add(1));
    let db = flightbag_airports::builtin();
    let apt = db.get(db.nearest(
        pos.lat_deg,
        pos.lon_deg,
        FIELD_RADIUS_KM,
        AerodromeTier::Tier4Minor,
    )?)?;
    Some(Airport {
        center: LatLon::new(apt.lat_deg, apt.lon_deg),
        field: (
            apt.ids.primary.to_string(),
            f64::from(apt.elevation_msl_m) / FEET_TO_METRES,
        ),
    })
}

fn setting(text: &str) -> Option<f64> {
    text.split_ascii_whitespace()
        .take_while(|t| *t != "RMK")
        .find_map(|token| {
            let token = token.trim_end_matches('=');
            let (kind, number) = token.split_at_checked(1)?;
            if number.len() != 4 || !number.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let value = number.parse::<f64>().ok()?;
            match kind {
                "A" => Some(value / 100.),
                "Q" => Some(value / 33.863_89),
                _ => None,
            }
        })
}

fn issue(stamp: &str, utc: i64) -> Option<i64> {
    let digits = stamp.strip_suffix('Z')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let day = digits.get(..2)?.parse::<u8>().ok()?;
    let clock = Time::from_hms(
        digits.get(2..4)?.parse().ok()?,
        digits.get(4..)?.parse().ok()?,
        0,
    )
    .ok()?;
    let today = OffsetDateTime::from_unix_timestamp(utc).ok()?.date();
    let date = if today.day() == day {
        today
    } else {
        today.previous_day()?
    };
    (date.day() == day).then(|| date.with_time(clock).assume_utc().unix_timestamp())
}
