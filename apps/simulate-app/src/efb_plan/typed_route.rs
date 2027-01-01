//! Reads the route text that is typed on the tablet or on the page, with the reader of the EFB.
//!
//! The simulator has places of its own and lets an aerodrome have a runway (`EFHF/18`). The reader
//! gets the places as saved points, and the runways are put on the chips afterwards.

#[cfg(test)]
mod tests;

use flightdeck_map::flight_plan::{
    FlightPlanWaypoint, WaypointAltitudeConstraint, WaypointKind, WaypointTurnType,
    describe_unresolved_words, split_route_words,
};
use flightdeck_map::navdata::search::{UserPoint, parse_typed_coordinate};
use flightdeck_map::route_reading::{PointIds, RouteReadRequest, RouteReading, RouteText};
use sim_maplibre::FixId;

use super::route_data::{Progress, RouteData};
use super::tokens::{
    RouteToken, RouteTokenKind, aerodrome, named_waypoint, sanitize_ident, token_from_aerodrome,
};
use crate::esc_menu::catalog::HubCatalog;
use crate::sky_rig::wall_clock_utc_s;

/// Key of the points that are aerodromes of the simulator.
const AERODROME_KEY: &str = "sim-aerodrome";
const PLACE_KEY: &str = "sim-place";

/// A route after text was typed into it.
#[derive(Debug, Clone, PartialEq)]
pub struct TypedRoute {
    /// The route with its new chips.
    pub tokens: Vec<RouteToken>,
    /// Place of the last new chip.
    pub last_new: Option<usize>,
    /// The words that stay in the field, because no point has such a name.
    pub open_text: String,
    /// What came of the text, in words.
    pub status: String,
}

/// Reads `text` into `route` after its first `place` chips. New chips get their ids from
/// `next_fix_id`.
///
/// While `data` is on its way, text that needs it is not read in part: an airway would be lost, and
/// a name could go to an airport that is called the same. It waits, see
/// [`RouteData::takes_waiting`].
#[must_use]
pub fn read_typed_route(
    text: &str,
    route: &[RouteToken],
    place: usize,
    catalog: &HubCatalog,
    data: &RouteData,
    next_fix_id: &mut u32,
) -> TypedRoute {
    let place = place.min(route.len());
    let mut names = TypedNames::default();
    let words: Vec<String> = split_route_words(text)
        .iter()
        .enumerate()
        .map(|(at, word)| names.take(at, word, catalog))
        .collect();
    let last_word = words.len().saturating_sub(1);
    let now_utc_s = wall_clock_utc_s();
    let progress = data.progress();
    let request = RouteReadRequest {
        text: RouteText::Typed {
            words,
            route: route.iter().map(waypoint_of).collect(),
            place,
            departure: None,
        },
        point_ids: PointIds::numbered_from(*next_fix_id),
        user_points: names.points,
        near: None,
        // Without its data a desktop still knows the airports that are built in. A page that should
        // have the data and does not must not take them for the navaids of the same name.
        can_use_navdata: match progress {
            Progress::NotAsked => true,
            Progress::Loading | Progress::Failed(_) => false,
            Progress::Ready => data.navdata().is_in_force(now_utc_s),
        },
        now_utc_s,
    };
    let reading = data.navdata().sources(now_utc_s).read(&request);
    if progress == Progress::Loading && !reading.unresolved.is_empty() {
        data.wait_with(text.trim());
        return TypedRoute {
            tokens: route.to_vec(),
            last_new: None,
            open_text: text.trim().to_owned(),
            status: format!("{} The route is read when it is here.", data.status()),
        };
    }

    let mut typed = chips(&reading, route, catalog, next_fix_id);
    let new = typed.tokens.len().saturating_sub(route.len());
    let typed_twice = put_runways(&mut typed.tokens, names.aerodromes, place, new, last_word);
    typed.status = status(&reading, route, new, &typed_twice, catalog, data);
    typed
}

/// What `data` lacks that a word may have needed, in words.
fn gap_in_the_data(data: &RouteData, now_utc_s: f64) -> Option<String> {
    match data.progress() {
        Progress::NotAsked | Progress::Loading => None,
        Progress::Failed(_) => Some(data.status()),
        Progress::Ready if !data.navdata().is_in_force(now_utc_s) => {
            Some("The navigation data has expired.".to_owned())
        }
        Progress::Ready if !data.navdata().has_procedures() => {
            Some("Airways and procedures of this cycle are not published yet.".to_owned())
        }
        Progress::Ready => None,
    }
}

/// What the typed words say that only the simulator knows.
#[derive(Default)]
struct TypedNames {
    points: Vec<UserPoint>,
    aerodromes: Vec<TypedAerodrome>,
}

/// A word that names an aerodrome of the simulator.
struct TypedAerodrome {
    /// Place of the word in the text.
    word: usize,
    code: String,
    /// The runway behind it.
    runway: Option<String>,
}

impl TypedNames {
    /// Takes the word at `at` apart, and returns what is left for the reader.
    fn take(&mut self, at: usize, word: &str, catalog: &HubCatalog) -> String {
        if let Some((name, position)) = word.split_once(':')
            && let Some(position) = parse_typed_coordinate(position, true)
        {
            let name = sanitize_ident(name, "WPT");
            if self.has(&name) {
                return word.to_owned();
            }
            let (latitude_deg, longitude_deg) = (position.latitude_deg, position.longitude_deg);
            self.add(PLACE_KEY, &name, latitude_deg, longitude_deg);
            return name;
        }
        let (body, altitude) = word.split_at(word.find('@').unwrap_or(word.len()));
        let (name, behind) = body
            .split_once('/')
            .map_or((body, None), |(name, behind)| (name, Some(behind)));
        if let Some(entry) = aerodrome(catalog, name)
            && let (Some(latitude_deg), Some(longitude_deg)) = (entry.lat_deg, entry.lon_deg)
        {
            if !self.has(&entry.code) {
                self.add(AERODROME_KEY, &entry.code, latitude_deg, longitude_deg);
            }
            let runway = behind.and_then(|behind| {
                let mut runways = entry.runways.iter();
                runways.find(|runway| runway.designator.eq_ignore_ascii_case(behind))
            });
            if runway.is_none() && behind.is_some_and(is_runway_name) {
                return word.to_owned();
            }
            self.aerodromes.push(TypedAerodrome {
                word: at,
                code: entry.code.clone(),
                runway: runway.map(|runway| runway.designator.clone()),
            });
            if runway.is_some() {
                return format!("{name}{altitude}");
            }
        } else if let Some((name, latitude_deg, longitude_deg)) = named_waypoint(name)
            && !self.has(name)
        {
            self.add(PLACE_KEY, name, latitude_deg, longitude_deg);
        }
        word.to_owned()
    }

    fn has(&self, name: &str) -> bool {
        let mut points = self.points.iter();
        points.any(|point| point.ident.eq_ignore_ascii_case(name))
    }

    fn add(&mut self, key: &str, name: &str, latitude_deg: f64, longitude_deg: f64) {
        self.points.push(UserPoint {
            key: key.to_owned(),
            ident: name.to_owned(),
            name: name.to_owned(),
            latitude_deg,
            longitude_deg,
            altitude_datum_m: 0.0,
            is_airport: key == AERODROME_KEY,
        });
    }
}

fn point_id(id: FixId) -> String {
    PointIds::numbered_from(id.0).into()
}

fn waypoint_of(token: &RouteToken) -> FlightPlanWaypoint {
    FlightPlanWaypoint {
        id: point_id(token.id),
        ident: token.ident(),
        kind: match token.kind {
            RouteTokenKind::Airport { .. } => WaypointKind::Airport,
            RouteTokenKind::Waypoint { .. } => WaypointKind::Fix,
            RouteTokenKind::MapPin { .. } => WaypointKind::Coordinate,
        },
        latitude_deg: token.lat_deg,
        longitude_deg: token.lon_deg,
        ..FlightPlanWaypoint::default()
    }
}

/// The chips of the route that was read. A chip that was there before keeps what it has.
fn chips(
    reading: &RouteReading,
    route: &[RouteToken],
    catalog: &HubCatalog,
    next_fix_id: &mut u32,
) -> TypedRoute {
    let mut last_new = None;
    let mut tokens = Vec::with_capacity(reading.waypoints.len());
    for (at, point) in reading.waypoints.iter().enumerate() {
        let before = route.iter().find(|token| point_id(token.id) == point.id);
        let mut token = before.cloned().unwrap_or_else(|| {
            last_new = Some(at);
            let id = FixId(*next_fix_id);
            *next_fix_id = next_fix_id.wrapping_add(1);
            token_of(point, id, catalog)
        });
        token.altitude_ft = altitude_ft(point.altitude_constraint).or(token.altitude_ft);
        tokens.push(token);
    }
    TypedRoute {
        tokens,
        last_new,
        open_text: reading.unresolved.join(" "),
        status: String::new(),
    }
}

fn token_of(point: &FlightPlanWaypoint, id: FixId, catalog: &HubCatalog) -> RouteToken {
    let is_aerodrome = point.kind == WaypointKind::Airport;
    let entry = aerodrome(catalog, &point.ident).filter(|_| is_aerodrome);
    if let Some(token) = entry.and_then(|entry| token_from_aerodrome(entry, None, id)) {
        return token;
    }
    let ident = point.ident.clone();
    RouteToken {
        id,
        kind: if is_aerodrome {
            RouteTokenKind::Airport {
                code: ident,
                runway: point.runways.first().cloned(),
                ad_hoc: false,
            }
        } else if point.kind == WaypointKind::Coordinate && point.point_key != PLACE_KEY {
            RouteTokenKind::MapPin { ident }
        } else {
            RouteTokenKind::Waypoint { ident }
        },
        lat_deg: point.latitude_deg,
        lon_deg: point.longitude_deg,
        altitude_ft: None,
        fly_over: point.turn_type == WaypointTurnType::FlyOver,
        hold: None,
    }
}

/// The one altitude that a chip can have. Every altitude of a window fits, so it is the lower one.
const fn altitude_ft(constraint: WaypointAltitudeConstraint) -> Option<i32> {
    match constraint {
        WaypointAltitudeConstraint::None => None,
        WaypointAltitudeConstraint::At { feet }
        | WaypointAltitudeConstraint::AtOrAbove { feet }
        | WaypointAltitudeConstraint::AtOrBelow { feet }
        | WaypointAltitudeConstraint::Between {
            lower_feet: feet, ..
        } => Some(feet),
    }
}

/// Puts the typed runways on the `new` chips after `place`, and returns the words that got no chip.
///
/// The first and the last word can also name the chip that stands before or after them, which the
/// reader does not repeat.
fn put_runways(
    tokens: &mut [RouteToken],
    mut typed: Vec<TypedAerodrome>,
    place: usize,
    new: usize,
    last_word: usize,
) -> Vec<String> {
    let after = place.saturating_add(new);
    for (at, token) in tokens.iter_mut().enumerate() {
        let RouteTokenKind::Airport { code, runway, .. } = &mut token.kind else {
            continue;
        };
        let is_named_by = |typed: &TypedAerodrome| {
            typed.code == *code
                && if at < place {
                    at.wrapping_add(1) == place && typed.word == 0
                } else {
                    at < after || (at == after && typed.word == last_word)
                }
        };
        if let Some(found) = typed.iter().position(is_named_by)
            && let Some(designator) = typed.remove(found).runway
        {
            *runway = Some(designator);
        }
    }
    typed
        .into_iter()
        .filter_map(|typed| Some(format!("{}/{}", typed.code, typed.runway?)))
        .collect()
}

fn status(
    reading: &RouteReading,
    route: &[RouteToken],
    new: usize,
    typed_twice: &[String],
    catalog: &HubCatalog,
    data: &RouteData,
) -> String {
    let (no_runway, unknown): (Vec<String>, Vec<String>) = reading
        .unresolved
        .iter()
        .cloned()
        .partition(|word| names_a_missing_runway(word, catalog));
    let changes: Vec<&str> = reading
        .waypoints
        .iter()
        .filter(|point| !route.iter().any(|token| point_id(token.id) == point.id))
        .flat_map(|point| [&point.speed_level_change, &point.route_modifier])
        .filter_map(Option::as_deref)
        .collect();
    let gap = gap_in_the_data(data, wall_clock_utc_s()).filter(|_| !unknown.is_empty());
    let (mut sentences, mut listed) = (Vec::new(), Vec::new());
    if new > 0 {
        sentences.push(format!("Added {new} fix(es)."));
    } else if reading.unresolved.is_empty() {
        sentences.push("The route has this point already.".to_owned());
    }
    if let Some(note) = &reading.note {
        sentences.push(format!("{note}."));
    }
    if let Some(missing) = &reading.missing_points_note {
        sentences.push(missing.clone());
    }
    if gap.is_none() && data.progress() == Progress::Ready && !unknown.is_empty() {
        sentences.push(describe_unresolved_words(&unknown));
    } else {
        // An airway that is not among the data would read as one that does not fit the route.
        listed.push(("Not found", unknown.join(", ")));
    }
    listed.extend([
        ("No such runway", no_runway.join(", ")),
        ("Typed twice", typed_twice.join(", ")),
        ("Not simulated", changes.join(", ")),
    ]);
    for (what, words) in listed {
        if !words.is_empty() {
            sentences.push(format!("{what}: {words}."));
        }
    }
    sentences.extend(gap);
    sentences.join(" ")
}

fn names_a_missing_runway(word: &str, catalog: &HubCatalog) -> bool {
    word.split_once('/')
        .is_some_and(|(name, runway)| is_runway_name(runway) && aerodrome(catalog, name).is_some())
}

/// Whether text is written like a runway, `18` or `02T`.
fn is_runway_name(text: &str) -> bool {
    let digits = text.trim_end_matches(|c: char| c.is_ascii_uppercase());
    (1..=2).contains(&digits.len())
        && digits.bytes().all(|b| b.is_ascii_digit())
        && text.len().saturating_sub(digits.len()) <= 1
}
