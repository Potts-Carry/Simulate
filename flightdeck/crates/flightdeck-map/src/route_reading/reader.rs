//! Goes through the words of a route from the first to the last.

mod following;
mod listed;

use crate::flight_plan::{
    FlightPlanWaypoint, RouteTextSource, RouteWord, UnreadRouteText, UnreadRouteWord, WaypointKind,
    read_route_words,
};
use crate::navdata::search::{RoutePointSearch, parse_typed_coordinate};

use super::ends::{is_aerodrome_name, is_all_direct, without_time};
use super::word_parts::{Instruction, WordParts};
use super::{PointIds, RouteReadRequest, RouteReading, RouteSources};

/// A departure whose radar vectors lead to the next point.
struct Vectors {
    /// The word that named it.
    word: String,
    /// Badge for the next point.
    badge: String,
    /// Whether points of its own show it already.
    has_points: bool,
}

/// The route as far as it has been read.
pub(super) struct Reader<'a> {
    sources: RouteSources<'a>,
    search: RoutePointSearch<'a>,
    /// Whether the words are a text of their own, in which every word without a point keeps its
    /// place. Words that go into another route are returned instead.
    is_text: bool,
    near: Option<(f64, f64)>,
    ids: PointIds,
    departure: Option<String>,
    destination: Option<String>,
    words: Vec<RouteWord>,
    route: Vec<FlightPlanWaypoint>,
    unread: UnreadRouteText,
    /// Words that wait for the next point, such as `DCT`.
    pending: Vec<String>,
    vectors: Option<Vectors>,
    followed: Vec<String>,
    /// What is said about points of procedures that have no position.
    missing_points: Vec<String>,
}

impl<'a> Reader<'a> {
    /// Reads the text of a flight plan.
    pub(super) fn of_plan(sources: RouteSources<'a>, request: &'a RouteReadRequest) -> Self {
        Self::new(sources, request, true, true, Vec::new())
    }

    /// Reads a route that a pilot types or a file lists, with names that a flight plan does not have.
    pub(super) fn of_route(sources: RouteSources<'a>, request: &'a RouteReadRequest) -> Self {
        Self::new(sources, request, false, true, Vec::new())
    }

    /// Reads words that a pilot types after `route`.
    pub(super) fn of_typing(
        sources: RouteSources<'a>,
        request: &'a RouteReadRequest,
        route: &[FlightPlanWaypoint],
    ) -> Self {
        Self::new(sources, request, false, false, route.to_vec())
    }

    fn new(
        sources: RouteSources<'a>,
        request: &'a RouteReadRequest,
        is_exact: bool,
        is_text: bool,
        route: Vec<FlightPlanWaypoint>,
    ) -> Self {
        Self {
            sources,
            search: RoutePointSearch {
                is_exact,
                user_points: &request.user_points,
                can_use_navdata: request.can_use_navdata,
                now_utc_s: request.now_utc_s,
            },
            is_text,
            near: request.near,
            ids: request.point_ids.clone(),
            departure: None,
            destination: None,
            words: Vec::new(),
            route,
            unread: UnreadRouteText::default(),
            pending: Vec::new(),
            vectors: None,
            followed: Vec::new(),
            missing_points: Vec::new(),
        }
    }

    /// Names the aerodromes whose procedures the words can mean.
    pub(super) fn toward(mut self, departure: Option<&str>, destination: Option<&str>) -> Self {
        let name = |name: &str| name.trim().to_ascii_uppercase();
        self.departure = departure.map(name).filter(|name| !name.is_empty());
        self.destination = destination.map(name).filter(|name| !name.is_empty());
        self
    }

    /// Reads typed words. Those without a point are returned as they are.
    pub(super) fn read_typed(mut self, words: &[String]) -> RouteReading {
        self.words = read_route_words(words, RouteTextSource::Typed);
        self.read_words();
        let unread = std::mem::take(&mut self.unread);
        RouteReading {
            unresolved: unread.words.into_iter().map(|word| word.text).collect(),
            ..self.finish()
        }
    }

    /// Reads a route in one piece. Its first and last word are its aerodromes, if they can be.
    pub(super) fn read_whole(mut self, words: &[String], source: RouteTextSource) -> RouteReading {
        let mut words = read_route_words(words, source);
        let departure = words.first().and_then(|word| self.aerodrome(word));
        if departure.is_some() {
            words.remove(0);
        }
        let destination = words.last().and_then(|word| self.aerodrome(word));
        if destination.is_some() {
            words.pop();
        }
        self.words = words;
        self.read_between(departure.as_deref(), destination.as_deref())
    }

    /// Reads the route of a flight plan between its aerodromes.
    pub(super) fn read_plan(
        mut self,
        route: &str,
        departure: Option<&str>,
        destination: Option<&str>,
    ) -> RouteReading {
        self.words = read_route_words(&[route.to_owned()], RouteTextSource::FlightPlan);
        self.read_between(departure, destination)
    }

    /// The aerodrome that a word at the end of a route names, known or not.
    fn aerodrome(&self, word: &RouteWord) -> Option<String> {
        let name = without_time(&word.text);
        let is_aerodrome = !word.is_refused
            && match self.point(name) {
                Some(point) => point.kind == WaypointKind::Airport,
                None => is_aerodrome_name(name),
            };
        is_aerodrome.then(|| name.to_owned())
    }

    fn read_between(mut self, departure: Option<&str>, destination: Option<&str>) -> RouteReading {
        self = self.toward(departure, destination);
        if is_all_direct(self.words.iter().map(|word| word.text.as_str())) {
            self.words.clear();
        }
        if let Some(name) = self.departure.clone() {
            match self.end_point(&name) {
                Some(point) => self.push(point),
                None => self.unread.departure = Some(name),
            }
        }
        if self.route.is_empty()
            && let Some(name) = self.destination.clone()
            && let Some(end) = self.end_point(&name)
        {
            // Without a departure the destination tells which of several points is meant.
            self.near = Some((end.latitude_deg, end.longitude_deg));
        }
        let is_local = !self.route.is_empty() && self.words.is_empty();
        self.read_words();
        match self.destination.clone() {
            Some(name) => match self.end_point(&name) {
                Some(point) if is_local => self.push(point),
                Some(point) => self.add_point(point, None),
                None => {
                    self.leave_what_waits();
                    self.unread.destination = Some(name);
                }
            },
            None => self.leave_what_waits(),
        }
        RouteReading {
            unresolved: self.unread.unresolved(),
            ..self.finish()
        }
    }

    /// The point of an aerodrome that a flight plan names in a field of its own.
    fn end_point(&self, name: &str) -> Option<FlightPlanWaypoint> {
        let words = read_route_words(&[name.to_owned()], RouteTextSource::FlightPlan);
        match words.as_slice() {
            [word] if !word.is_refused => self.point(&word.text),
            _ => None,
        }
    }

    fn finish(self) -> RouteReading {
        RouteReading {
            waypoints: self.route,
            unread: self.unread,
            unresolved: Vec::new(),
            note: (!self.followed.is_empty())
                .then(|| format!("Expanded {}", self.followed.join(", "))),
            missing_points_note: (!self.missing_points.is_empty())
                .then(|| self.missing_points.join(" ")),
        }
    }

    fn read_words(&mut self) {
        let mut place = 0_usize;
        while place < self.words.len() {
            let used = self.read_word(place);
            place = place.wrapping_add(used.max(1));
        }
    }

    /// Reads the word at `place`, and tells how many words that took.
    fn read_word(&mut self, place: usize) -> usize {
        let Some(parts) = self.parts_at(place) else {
            self.leave(place);
            return 1;
        };
        if let Some(instruction) = &parts.instruction {
            self.follow(place, instruction);
            return 1;
        }
        if parts.is_only_name() {
            let followed = self.follow_airways(place, &parts.name);
            if let Some(used) = followed.or_else(|| self.follow_procedure(place, &parts.name)) {
                return used;
            }
        }
        match self.point_of(&parts) {
            Some(point) => self.add_point(point, Some(&parts)),
            None => self.leave(place),
        }
        1
    }

    fn parts_at(&self, place: usize) -> Option<WordParts> {
        let word = self.words.get(place).filter(|word| !word.is_refused)?;
        WordParts::read(&word.text)
    }

    fn follow(&mut self, place: usize, instruction: &Instruction) {
        let word = match instruction {
            Instruction::Direct => {
                if !self.pending.iter().any(|word| word == "DCT") {
                    self.pending.push("DCT".to_owned());
                }
                return;
            }
            Instruction::Change(word) => word.as_str(),
            Instruction::End => "T",
        };
        let is_early_end =
            *instruction == Instruction::End && place.wrapping_add(1) < self.words.len();
        let is_apart = self.is_text && (is_early_end || self.is_after_unread_word());
        match self.route.last_mut().filter(|_| !is_apart) {
            Some(point) => add_modifier(point, word),
            None if self.is_text => self.leave(place),
            None => self.pending.push(word.to_owned()),
        }
    }

    /// Adds a point with what changes there. The point that the route has just reached is not
    /// repeated, unless the flight stays there and then goes on from it.
    fn add_point(&mut self, mut point: FlightPlanWaypoint, parts: Option<&WordParts>) {
        let is_apart = self.is_text && self.is_after_unread_word();
        if let Some(last) = self.route.last_mut()
            && !is_apart
            && route_name(last) == route_name(&point)
            && !is_stay(last)
        {
            if let Some(parts) = parts {
                parts.change(last);
            }
            return;
        }
        if point.kind == WaypointKind::Airport {
            self.leave_vectors();
        } else if let Some(vectors) = self.vectors.take() {
            point.airway_or_procedure_tag = vectors.badge;
            point.joins_procedure = true;
        }
        for word in std::mem::take(&mut self.pending) {
            add_modifier(&mut point, &word);
        }
        self.push(point);
    }

    fn push(&mut self, mut point: FlightPlanWaypoint) {
        point.id = self.ids.next_id();
        self.route.push(point);
    }

    /// Leaves the word at `place` without a point.
    fn leave(&mut self, place: usize) {
        self.leave_what_waits();
        if let Some(word) = self.words.get(place) {
            let text = word.text.clone();
            self.leave_text(text);
        }
    }

    /// Leaves the words that wait for a next point, because another word stands there.
    fn leave_what_waits(&mut self) {
        self.leave_vectors();
        if self.is_text {
            for word in std::mem::take(&mut self.pending) {
                self.leave_text(word);
            }
        }
    }

    /// Leaves the name of a departure that no point of the route shows.
    fn leave_vectors(&mut self) {
        if let Some(vectors) = self.vectors.take().filter(|vectors| !vectors.has_points) {
            self.leave_text(vectors.word);
        }
    }

    fn leave_text(&mut self, text: String) {
        self.unread.words.push(UnreadRouteWord {
            text,
            after: self.route.last().map(|point| point.id.clone()),
        });
    }

    fn is_after_unread_word(&self) -> bool {
        let last = self.route.last().map(|point| &point.id);
        let mut words = self.unread.words.iter().rev();
        words.next().is_some_and(|word| word.after.as_ref() == last)
    }

    fn point_of(&self, parts: &WordParts) -> Option<FlightPlanWaypoint> {
        let mut point = self.point(&parts.name)?;
        let is_earth = self.sources.planet.is_earth_wgs84();
        // A position whose text a route cannot hold, such as a grid reference, is written as ICAO does.
        let is_other_text = parse_typed_coordinate(&parts.name, is_earth)
            .is_some_and(|position| !position.is_route_text);
        let is_written = point.kind == WaypointKind::Coordinate && point.region == "COORD";
        if !is_other_text && (parts.is_position() || is_written) {
            point.ident.clone_from(&parts.name);
            point.icao_definition = Some(parts.name.clone());
        }
        parts.change(&mut point);
        Some(point)
    }

    fn point(&self, name: &str) -> Option<FlightPlanWaypoint> {
        let last = self.route.last();
        let near = last
            .map(|point| (point.latitude_deg, point.longitude_deg))
            .or(self.near);
        self.sources
            .navdata
            .route_point(&self.sources.planet, name, near, &self.search)
    }
}

fn route_name(point: &FlightPlanWaypoint) -> &str {
    point.icao_definition.as_deref().unwrap_or(&point.ident)
}

fn is_stay(point: &FlightPlanWaypoint) -> bool {
    let modifiers = point.route_modifier.as_deref().unwrap_or_default();
    modifiers
        .split_whitespace()
        .any(|word| word.starts_with("STAY"))
}

fn add_modifier(point: &mut FlightPlanWaypoint, word: &str) {
    let modifiers = point.route_modifier.get_or_insert_default();
    if !modifiers.is_empty() {
        modifiers.push(' ');
    }
    modifiers.push_str(word);
}
