//! Builds the route that a clearance gives, out of its own words and the filed route.

mod joins;

use super::words::FILED_BETWEEN;
use crate::icao::is_procedure_name;
use crate::plan::airways::{RouteData, continue_as_filed, point_name, route_from, route_to};
use joins::Change;

/// What the route cannot hold.
#[derive(Debug, Default)]
pub(super) struct Notes {
    pub(super) remarks: Vec<String>,
    pub(super) unread: Vec<String>,
}

/// The route so far.
pub(super) struct Way<'a> {
    data: &'a dyn RouteData,
    filed: Vec<String>,
    departure: Option<String>,
    destination: Option<String>,
    /// The airport that the clearance is to.
    limit: Option<String>,
    words: Vec<String>,
    /// The departure that a data link message prints in front of its whole route.
    front: Vec<String>,
    /// `AT SMYRA`, and the filed route up to there.
    leaving: Option<(String, Vec<String>)>,
    /// The route in front of `./.`, until the next point says how far to follow the filed one.
    open_join: Option<Vec<String>>,
    /// The words are a portion that goes into another route.
    change: Option<Change>,
    /// Where the filed route goes on, when the route to there is still to come.
    rejoin: Option<String>,
    is_as_filed: bool,
    is_loadable: bool,
    is_without_departure: bool,
    /// The text itself names points or airways, and not only procedures.
    has_way: bool,
}

impl<'a> Way<'a> {
    pub(super) fn new(
        [departure, destination]: [Option<String>; 2],
        filed: &str,
        data: &'a dyn RouteData,
    ) -> Self {
        Self {
            data,
            filed: filed
                .split_whitespace()
                .map(str::to_ascii_uppercase)
                .collect(),
            departure,
            destination,
            limit: None,
            words: Vec::new(),
            front: Vec::new(),
            leaving: None,
            open_join: None,
            change: None,
            rejoin: None,
            is_as_filed: false,
            is_loadable: false,
            is_without_departure: false,
            has_way: false,
        }
    }

    pub(super) fn departure(&self) -> Option<&str> {
        self.departure.as_deref()
    }

    pub(super) fn destination(&self) -> Option<&str> {
        self.destination.as_deref()
    }

    pub(super) fn last(&self) -> Option<&String> {
        self.words.last()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    pub(super) fn end_at_airport(&mut self, ident: &str) {
        self.limit = Some(ident.to_owned());
    }

    /// Takes back words that turn out to name the aircraft and the unit.
    pub(super) fn take_address(&mut self) -> Vec<String> {
        core::mem::take(&mut self.words)
    }

    pub(super) fn is_departure(&self, word: &str) -> bool {
        self.departure() == Some(word)
    }

    fn is_destination(&self, word: &str) -> bool {
        self.destination() == Some(word) || self.limit.as_deref() == Some(word)
    }

    /// Whether the filed route passes `point`.
    pub(super) fn passes(&self, point: &str) -> bool {
        route_from(&self.filed, &point_name(point), self.data).is_some()
    }

    pub(super) fn push(&mut self, word: &str, notes: &mut Notes) {
        if self.words.is_empty() && self.is_departure(word) {
            return;
        }
        self.has_way = true;
        // An amended portion can repeat the point where it meets the rest.
        let is_repeated = self.last().is_some_and(|last| last == word);
        if !is_repeated && !self.close_join(word, notes) {
            self.words.push(word.to_owned());
        }
    }

    pub(super) fn go_direct(&mut self) {
        if self.last().is_none_or(|word| word != "DCT") {
            self.words.push("DCT".to_owned());
        }
        self.has_way = true;
    }

    pub(super) fn depart_by(&mut self, name: String) {
        self.words.retain(|word| *word != name);
        self.words.insert(0, name);
    }

    pub(super) fn depart_without_procedure(&mut self) {
        self.is_without_departure = true;
    }

    /// Puts the point behind a departure, and in front of an arrival.
    pub(super) fn take_transition(&mut self, point: String) {
        if self.words.contains(&point) {
            return;
        }
        let place = if self.words.len() > 1 && is_procedure(self.words.last()) {
            self.words.len().saturating_sub(1)
        } else if is_procedure(self.words.first()) {
            1
        } else {
            self.words.len()
        };
        self.words.insert(place, point);
    }

    pub(super) fn arrive_by(&mut self, name: String, notes: &mut Notes) {
        self.keep_filed_way(notes);
        if self.words.len() > 1 && is_procedure(self.words.last()) {
            self.words.pop();
        }
        self.words.push(name);
    }

    /// The point that starts a whole route again: a data link message prints it from the departure
    /// airport on, behind the clearance that already named the departure (DCIT 6.4).
    pub(super) fn start_again(&mut self) {
        let named = core::mem::take(&mut self.words);
        let length = match named.as_slice() {
            [first, _] | [first] if is_procedure_name(first) => named.len(),
            [first, ..] if is_procedure_name(first) => 1,
            _ => 0,
        };
        self.front = named.into_iter().take(length).collect();
        self.open_join = None;
        self.is_as_filed = false;
        self.has_way = true;
    }

    /// The route of the flight as `finish` leaves it. `resumes_filed` says that an instruction to
    /// go direct to a point can stand for all of the route behind it.
    pub(super) fn finish(mut self, resumes_filed: bool, notes: &mut Notes) -> Vec<String> {
        self.drop_destination();
        if self.is_loadable && !self.is_as_filed && !self.has_route() {
            notes
                .remarks
                .push("The route is only in the message to load".to_owned());
            notes.unread.append(&mut self.words);
            return Vec::new();
        }
        if let Some(point) = self.rejoin.take() {
            self.end_at(&point);
            self.join_filed("", notes);
        }
        self.close_change(notes);
        if !self.words.is_empty() {
            self.keep_filed_way(notes);
        }
        if resumes_filed {
            self.resume_behind_direct(notes);
        }
        if self.is_without_departure && is_procedure(self.words.first()) {
            self.words.remove(0);
        }
        self.put_front(notes);
        self.drop_destination();
        if self.words.len() > 1 && self.last().is_some_and(|word| word == "DCT") {
            self.words.pop();
        }
        self.words
    }

    fn drop_destination(&mut self) {
        if self.last().is_some_and(|word| self.is_destination(word)) {
            self.words.pop();
        }
    }

    /// More than the departure and its transition.
    fn has_route(&self) -> bool {
        match self.words.as_slice() {
            [] => false,
            [first] | [first, _] => !is_procedure_name(first),
            _ => true,
        }
    }
}

fn is_procedure(word: Option<&String>) -> bool {
    word.is_some_and(|word| is_procedure_name(word))
}
