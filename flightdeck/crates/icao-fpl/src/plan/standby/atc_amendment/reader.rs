//! Follows a clearance word by word and collects what it changes.

use super::level::{could_be_an_airway, level, level_alone, level_text};
use super::phrase::{Phrase, is_place, is_route_word, is_vocabulary, phrase};
use super::plain_words::{KnownNames, is_airway};
use super::words::{FILED_BETWEEN, Word};
use super::{FiledFlight, ParsedAtcAmendment};
use crate::clearance::ClearanceLimit;
use crate::icao::{CruisingLevel, RouteToken, is_procedure_name};
use crate::plan::WrittenCruise;
use crate::plan::airways::{RouteData, continue_as_filed, point_name, route_from, route_to};

/// Reads one text. Fields hold what the words so far have said.
pub(super) struct Reader<'a> {
    aircraft_id: Option<String>,
    departure: Option<String>,
    destination: Option<String>,
    filed_route: Vec<String>,
    data: &'a dyn RouteData,
    route: Vec<String>,
    /// The route in front of `./.`, until the next point says how far to follow the filed one.
    open_join: Option<Vec<String>>,
    is_as_filed: bool,
    is_amended: bool,
    /// The text itself names points or airways, and not only procedures.
    has_way: bool,
    /// An instruction has started, so later words are not whom the text is addressed to.
    is_under_way: bool,
    /// The word before was part of the route.
    is_on_route: bool,
    /// The word before was the last of its sentence.
    is_new_sentence: bool,
    new_departure: Option<String>,
    limit: Option<ClearanceLimit>,
    maintain: Option<CruisingLevel>,
    expect: Option<CruisingLevel>,
    initial: Option<CruisingLevel>,
    climb: Option<String>,
    remarks: Vec<String>,
    unread: Vec<String>,
}

impl<'a> Reader<'a> {
    pub(super) fn new(filed: &FiledFlight<'_>, data: &'a dyn RouteData) -> Self {
        let ident = |raw: Option<&str>| {
            raw.map(|s| s.trim().to_ascii_uppercase())
                .filter(|s| !s.is_empty())
        };
        Self {
            aircraft_id: ident(filed.aircraft_id.as_deref()),
            departure: ident(filed.departure),
            destination: ident(filed.destination),
            filed_route: filed
                .route
                .split_whitespace()
                .map(str::to_ascii_uppercase)
                .collect(),
            data,
            route: Vec::new(),
            open_join: None,
            is_as_filed: false,
            is_amended: false,
            has_way: false,
            is_under_way: false,
            is_on_route: false,
            is_new_sentence: false,
            new_departure: None,
            limit: None,
            maintain: None,
            expect: None,
            initial: None,
            climb: None,
            remarks: Vec::new(),
            unread: Vec::new(),
        }
    }

    pub(super) fn read(mut self, words: &[Word]) -> ParsedAtcAmendment {
        let texts: Vec<&str> = words.iter().map(|word| word.text.as_str()).collect();
        let (departure, destination) = (self.departure.as_deref(), self.destination.as_deref());
        let names = KnownNames::between(departure, destination, self.data);
        let mut at = 0_usize;
        while let Some(rest) = texts.get(at..).filter(|rest| !rest.is_empty()) {
            let ahead = words.get(at..).unwrap_or_default();
            self.is_new_sentence = at
                .checked_sub(1)
                .and_then(|last| words.get(last))
                .is_some_and(|last| last.ends_sentence);
            let read = match phrase(rest) {
                Some((Phrase::ExpectRoute, after)) => {
                    let said = rest.len().saturating_sub(after.len());
                    said.saturating_add(self.expect_route(ahead.get(said..).unwrap_or_default()))
                }
                Some((phrase, after)) => {
                    let said = rest.len().saturating_sub(after.len());
                    self.take(phrase, &rest.get(..said).unwrap_or_default().join(" "));
                    said
                }
                None => self.take_word(rest, ahead, &names),
            };
            at = at.saturating_add(read.max(1));
        }
        self.finish()
    }

    fn take(&mut self, phrase: Phrase, said: &str) {
        let was_on_route = core::mem::take(&mut self.is_on_route);
        match phrase {
            Phrase::Connective => self.is_on_route = was_on_route,
            Phrase::Label => self.is_under_way = true,
            Phrase::Onward | Phrase::ExpectRoute => {}
            Phrase::Cleared { is_amended } => self.start(is_amended),
            Phrase::Limit {
                is_amended,
                from,
                to,
            } => {
                self.start(is_amended);
                self.new_departure = from.or(self.new_departure.take());
                self.limit = Some(to);
            }
            Phrase::Direct => {
                if self.route.last().is_none_or(|word| word != "DCT") {
                    self.route.push("DCT".to_owned());
                }
                self.has_way = true;
                self.is_on_route = true;
            }
            Phrase::AsFiled => self.join_filed(said),
            Phrase::FiledBetween => self.open_join(said),
            Phrase::Departure(name) => {
                self.route.retain(|word| *word != name);
                self.route.insert(0, name);
            }
            Phrase::Transition(point) => self.take_transition(point),
            Phrase::Arrival(name) => {
                self.keep_filed_way();
                let is_replaced = self.route.len() > 1;
                if is_replaced
                    && self
                        .route
                        .last()
                        .is_some_and(|word| is_procedure_name(word))
                {
                    self.route.pop();
                }
                self.route.push(name);
            }
            Phrase::Maintain(level) => self.take_level(level),
            Phrase::ClimbViaSid(top) => {
                self.initial = top.or(self.initial);
                self.climb = Some(top.map_or_else(
                    || "Climb via SID".to_owned(),
                    |top| format!("Climb via SID except maintain {}", level_text(top)),
                ));
            }
            Phrase::Expect(level, minutes) => {
                self.expect = Some(level);
                let when =
                    minutes.map_or_else(String::new, |n| format!(" {n} min after departure"));
                self.remarks
                    .push(format!("Expect {}{when}", level_text(level)));
            }
            Phrase::Frequency(frequency) => self.remarks.push(format!("Departure {frequency}")),
            Phrase::Squawk(code) => self.remarks.push(format!("Squawk {}", code.as_str())),
            Phrase::Aside => self.unread.push(said.to_owned()),
        }
    }

    /// Words in front of the first instruction name the aircraft and the unit, not the route.
    fn start(&mut self, is_amended: bool) {
        self.is_amended |= is_amended;
        if !self.is_under_way {
            self.is_under_way = true;
            self.unread.append(&mut self.route);
        }
    }

    /// `MAINTAIN 3000 … MAINTAIN FL240`: the first is a stop on the way to the second.
    fn take_level(&mut self, level: CruisingLevel) {
        if let Some(first) = self.maintain.replace(level) {
            self.initial.get_or_insert(first);
        }
    }

    /// Behind a departure, and in front of an arrival.
    fn take_transition(&mut self, point: String) {
        if self.route.contains(&point) {
            return;
        }
        let is_procedure = |word: Option<&String>| word.is_some_and(|word| is_procedure_name(word));
        let place = if self.route.len() > 1 && is_procedure(self.route.last()) {
            self.route.len().saturating_sub(1)
        } else if is_procedure(self.route.first()) {
            1
        } else {
            self.route.len()
        };
        self.route.insert(place, point);
        self.is_on_route = true;
    }

    /// A clearance that names only procedures leaves the rest of the route as filed. It does not
    /// say so, and the pilot has to know.
    fn keep_filed_way(&mut self) {
        if !self.has_way && !self.is_as_filed && !self.filed_route.is_empty() {
            self.join_filed("");
            self.remarks
                .push("No route given, so the rest is as filed".to_owned());
        }
    }

    fn join_filed(&mut self, said: &str) {
        self.is_under_way = true;
        if self.is_as_filed {
            return;
        }
        if self.filed_route.is_empty() {
            self.unread.push(said.to_owned());
            return;
        }
        if let Some(point) = continue_as_filed(&mut self.route, &self.filed_route, self.data) {
            self.remarks.push(format!(
                "{point} was not found on the filed route, so all of it follows"
            ));
        }
        self.is_as_filed = true;
    }

    fn open_join(&mut self, said: &str) {
        let meets_filed = self.route.last().is_none_or(|word| {
            route_from(&self.filed_route, &point_name(word), self.data).is_some()
        });
        if meets_filed && !self.filed_route.is_empty() {
            self.open_join = Some(self.route.clone());
            continue_as_filed(&mut self.route, &self.filed_route, self.data);
        } else {
            self.unread.push(said.to_owned());
        }
    }

    /// Ends the part joined by `./.` at `word`. A word that the filed route does not pass leaves
    /// open how far to follow it, so the part is not taken.
    fn close_join(&mut self, word: &str) -> bool {
        let Some(before) = self.open_join.take() else {
            return false;
        };
        if self.is_destination(word) {
            return false;
        }
        let start = before.len().saturating_sub(1);
        let joined = self.route.get(start..).unwrap_or_default();
        if let Some(flown) = route_to(joined, &point_name(word), self.data) {
            self.route.truncate(start);
            self.route.extend(flown);
            return true;
        }
        self.route = before;
        self.unread.push(FILED_BETWEEN.to_owned());
        false
    }

    /// Reads a word that starts no phrase, and returns how many words that took.
    fn take_word(&mut self, rest: &[&str], ahead: &[Word], names: &KnownNames<'_>) -> usize {
        let Some((&word, after)) = rest.split_first() else {
            return 1;
        };
        let was_on_route = core::mem::take(&mut self.is_on_route);
        if self.aircraft_id.as_deref() == Some(word) {
            return 1;
        }
        // The amended portion ends at a point of the route that stays: PANS-ATM 12.3.2.1 d).
        if self.is_amended
            && was_on_route
            && let ["TO", point, ..] = rest
            && is_route_word(point)
            && level_alone(point).is_none()
        {
            self.push(point);
            if route_from(&self.filed_route, &point_name(point), self.data).is_some() {
                self.join_filed(point);
            }
            return 2;
        }
        if let ["FLIGHT", "LEVEL", ..] | ["FL", ..] = rest
            && let Some((level, after)) = level(rest)
        {
            self.take_level(level);
            return rest.len().saturating_sub(after.len());
        }
        let next_is_route = after.first().is_some_and(|next| is_route_word(next));
        let is_airway = was_on_route && next_is_route && could_be_an_airway(word);
        if let Some(level) = level_alone(word).filter(|_| !is_airway) {
            self.take_level(level);
        } else if let Some(cruise) = WrittenCruise::parse(word) {
            self.take_level(cruise.cruising_level);
            self.remarks
                .push(format!("Speed {}", cruise.cruising_speed));
        } else if let Some(place) = place_with_time(word).filter(|_| !next_is_route) {
            self.take_airport_with_time(place);
        } else if is_route_word(word) {
            let before = self.route_word_before(was_on_route);
            if !names.is_plain_word(word, before, after) {
                self.push(word);
            } else if self.is_under_way || !self.route.is_empty() {
                return self.leave_clause(rest, ahead);
            } else {
                self.unread.push(word.to_owned());
            }
        } else if is_vocabulary(word) {
            return self.leave_clause(rest, ahead);
        } else {
            self.unread.push(word.to_owned());
        }
        1
    }

    /// The word of the route that the next one follows. A sentence can stop behind `DIRECT`, but not
    /// behind an airway, which needs its end.
    fn route_word_before(&self, was_on_route: bool) -> Option<&str> {
        let last = self.route.last().filter(|_| was_on_route)?;
        (!self.is_new_sentence || is_airway(last)).then_some(last)
    }

    /// Leaves the words from the first of `rest` on that belong to it, and returns how many that are.
    fn leave_clause(&mut self, rest: &[&str], ahead: &[Word]) -> usize {
        let clause = clause_length(rest, ahead);
        let said = rest.get(..clause).unwrap_or_default().join(" ");
        self.unread.push(said);
        clause
    }

    fn push(&mut self, word: &str) {
        self.is_on_route = true;
        if self.route.is_empty() && self.departure.as_deref() == Some(word) {
            return;
        }
        self.has_way = true;
        // An amended portion can repeat the point where it meets the rest.
        let is_repeated = self.route.last().is_some_and(|last| last == word);
        if !is_repeated && !self.close_join(word) {
            self.route.push(word.to_owned());
        }
    }

    /// Item 13 and Item 16 write a time behind the airport. Behind the last word it is the
    /// destination with its flying time.
    fn take_airport_with_time(&mut self, place: &str) {
        if self.route.is_empty() && self.departure.as_deref() == Some(place) {
            return;
        }
        if self.limit.is_none() {
            self.limit = Some(ClearanceLimit::Airport {
                ident: place.to_owned(),
            });
        }
        self.push(place);
    }

    /// Takes the route behind `EXPECT ROUTE` as a remark, and returns how many words that took.
    fn expect_route(&mut self, ahead: &[Word]) -> usize {
        let mut route: Vec<&str> = Vec::new();
        for word in ahead {
            if !is_route_word(&word.text) {
                break;
            }
            route.push(&word.text);
            if word.ends_sentence {
                break;
            }
        }
        if route.is_empty() {
            self.unread.push("EXPECT ROUTE".to_owned());
        } else {
            self.remarks
                .push(format!("Expect route {}", route.join(" ")));
        }
        route.len()
    }

    fn is_destination(&self, word: &str) -> bool {
        let limit = match &self.limit {
            Some(ClearanceLimit::Airport { ident }) => Some(ident.as_str()),
            _ => None,
        };
        self.destination.as_deref() == Some(word) || limit == Some(word)
    }

    fn finish(mut self) -> ParsedAtcAmendment {
        if !self.route.is_empty() {
            self.keep_filed_way();
        }
        if self
            .route
            .last()
            .is_some_and(|word| self.is_destination(word))
        {
            self.route.pop();
        }
        if self.route.len() > 1 && self.route.last().is_some_and(|word| word == "DCT") {
            self.route.pop();
        }
        let mut remarks = Vec::new();
        let mut destination = None;
        match self.limit.take() {
            Some(ClearanceLimit::Airport { ident }) => destination = Some(ident),
            Some(ClearanceLimit::Fix { ident }) => {
                remarks.push(format!("Cleared only to {ident}"));
                // The airway in front needs the point it is left at.
                if self.route.last().is_some_and(|word| is_airway(word)) {
                    self.route.push(ident);
                }
            }
            None => {}
        }
        // A level to expect makes the one to maintain a stop on the way to it.
        let (cruising_level, initial_level) = match self.expect {
            Some(expected) => (Some(expected), self.initial.or(self.maintain)),
            None => (self.maintain, self.initial),
        };
        remarks.extend(self.climb.or_else(|| {
            initial_level.map(|level| format!("Maintain {} at first", level_text(level)))
        }));
        remarks.append(&mut self.remarks);
        ParsedAtcAmendment {
            route_raw: self.route.join(" "),
            cruising_level,
            initial_level,
            departure: self
                .new_departure
                .filter(|place| self.departure.as_ref() != Some(place)),
            destination: destination.filter(|place| self.destination.as_ref() != Some(place)),
            remarks,
            unread: self.unread,
        }
    }
}

/// The airport of `KDOV/0045`.
fn place_with_time(word: &str) -> Option<&str> {
    let (place, time) = word.split_once('/')?;
    let is_time = time.len() == 4
        && time.bytes().all(|b| b.is_ascii_digit())
        && time.get(2..).is_some_and(|minutes| minutes < "60");
    (is_time && is_place(place) && RouteToken::parse(word).is_err()).then_some(place)
}

/// How many words an instruction takes that is not understood: to the end of its sentence, or to
/// the next one that is.
fn clause_length(rest: &[&str], ahead: &[Word]) -> usize {
    let sentence = ahead
        .iter()
        .position(|word| word.ends_sentence)
        .map_or(rest.len(), |last| last.saturating_add(1));
    (1..sentence)
        .find(|at| {
            rest.get(*at..)
                .and_then(phrase)
                .is_some_and(|(next, _)| next.starts_anew())
        })
        .unwrap_or(sentence)
}
