//! Follows a clearance word by word and collects what it changes.

use super::level::{could_be_an_airway, level, level_alone, level_text};
use super::phrase::{Phrase, is_place, is_route_word, is_vocabulary, phrase};
use super::plain_words::{KnownNames, is_airway};
use super::way::{Notes, Way};
use super::words::Word;
use super::{FiledFlight, ParsedAtcAmendment};
use crate::clearance::ClearanceLimit;
use crate::icao::{CruisingLevel, RouteToken};
use crate::plan::WrittenCruise;
use crate::plan::airways::RouteData;

/// The procedure whose published levels the flight follows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Profile {
    Departure,
    Arrival,
}

/// Reads one text. Fields hold what the words so far have said.
pub(super) struct Reader<'a> {
    aircraft_id: Option<String>,
    data: &'a dyn RouteData,
    way: Way<'a>,
    notes: Notes,
    is_amended: bool,
    /// An instruction has started, so later words are not whom the text is addressed to.
    is_under_way: bool,
    /// `ROUTE:` announces a whole route, and not an instruction about the one flown.
    is_labelled: bool,
    /// The word before was part of the route.
    is_on_route: bool,
    /// The word before was the last of its sentence.
    is_new_sentence: bool,
    new_departure: Option<String>,
    limit: Option<ClearanceLimit>,
    maintain: Option<CruisingLevel>,
    expect: Option<CruisingLevel>,
    initial: Option<CruisingLevel>,
    profile: Option<(Profile, Option<CruisingLevel>)>,
}

impl<'a> Reader<'a> {
    pub(super) fn new(filed: &FiledFlight<'_>, data: &'a dyn RouteData) -> Self {
        let ident = |raw: Option<&str>| {
            raw.map(|s| s.trim().to_ascii_uppercase())
                .filter(|s| !s.is_empty())
        };
        Self {
            aircraft_id: ident(filed.aircraft_id.as_deref()),
            data,
            way: Way::new(
                [ident(filed.departure), ident(filed.destination)],
                filed.route,
                data,
            ),
            notes: Notes::default(),
            is_amended: false,
            is_under_way: false,
            is_labelled: false,
            is_on_route: false,
            is_new_sentence: false,
            new_departure: None,
            limit: None,
            maintain: None,
            expect: None,
            initial: None,
            profile: None,
        }
    }

    pub(super) fn read(mut self, words: &[Word]) -> ParsedAtcAmendment {
        let texts: Vec<&str> = words.iter().map(|word| word.text.as_str()).collect();
        let ends = [self.way.departure(), self.way.destination()].map(|end| end.map(str::to_owned));
        let names = KnownNames::between(ends[0].as_deref(), ends[1].as_deref(), self.data);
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
                Some((Phrase::Change(old), after)) => {
                    self.is_under_way = true;
                    if self.way.start_change(old.as_deref()) {
                        rest.len().saturating_sub(after.len())
                    } else {
                        self.leave_clause(rest, ahead)
                    }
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
            Phrase::Label => {
                self.is_under_way = true;
                self.is_labelled = true;
            }
            Phrase::Onward | Phrase::ExpectRoute | Phrase::Change(_) => {}
            Phrase::Cleared { is_amended } => self.start(is_amended),
            Phrase::Limit {
                is_amended,
                from,
                to,
            } => {
                self.start(is_amended);
                self.new_departure = from.or(self.new_departure.take());
                self.take_limit(to);
            }
            Phrase::Leaving(point) => self.way.leave_at(&point, said, &mut self.notes),
            Phrase::Loadable => {
                self.start(false);
                let ends_at = self.take_limiting_fix();
                self.way.load_from_message(ends_at);
            }
            Phrase::Direct => {
                self.way.go_direct();
                self.is_on_route = true;
            }
            Phrase::RadialFix(fix) => self.push(&fix),
            Phrase::AsFiled => {
                self.is_under_way = true;
                self.way.join_filed(said, &mut self.notes);
            }
            Phrase::RestAsFiled(point) => {
                self.is_under_way = true;
                let point = point.or_else(|| self.take_limiting_fix());
                self.way.join_rest(point, said, &mut self.notes);
            }
            Phrase::FiledBetween => self.way.open_join(said, &mut self.notes),
            Phrase::Departure(name, to) => {
                self.way.depart_by(name);
                if let Some(point) = to {
                    self.take_transition(point);
                }
            }
            Phrase::NoDeparture => {
                self.way.depart_without_procedure();
                self.notes.remarks.push("No SID".to_owned());
            }
            Phrase::Transition(point) => self.take_transition(point),
            Phrase::Arrival(name) => self.way.arrive_by(name, &mut self.notes),
            Phrase::Aside => self.notes.unread.push(said.to_owned()),
            level_or_radio => self.take_level_or_radio(level_or_radio, said),
        }
    }

    fn take_level_or_radio(&mut self, phrase: Phrase, said: &str) {
        let remark = match phrase {
            Phrase::Maintain(level) => return self.take_level(level),
            Phrase::ClimbVia(name, top) => {
                if let Some(name) = name {
                    self.way.depart_by(name);
                }
                self.initial = top.or(self.initial);
                self.profile = Some((Profile::Departure, top));
                return;
            }
            Phrase::DescendVia(name) => {
                if let Some(name) = name {
                    self.way.arrive_by(name, &mut self.notes);
                }
                self.profile = Some((Profile::Arrival, None));
                return;
            }
            Phrase::ExceptMaintain(level) => {
                match &mut self.profile {
                    Some((profile, limit)) => {
                        *limit = Some(level);
                        if *profile == Profile::Departure {
                            self.initial = Some(level);
                        }
                    }
                    None => self.notes.unread.push(said.to_owned()),
                }
                return;
            }
            Phrase::Cruise(level) => {
                self.take_level(level);
                format!("Cruise {}", level_text(level))
            }
            Phrase::Expect(level, when) => {
                self.expect = Some(level);
                let when = when.map_or_else(String::new, |when| format!(" {when}"));
                format!("Expect {}{when}", level_text(level))
            }
            Phrase::Frequency(frequency) => format!("Departure {frequency}"),
            Phrase::FrequencyOnChart => "Departure frequency on the SID chart".to_owned(),
            Phrase::Squawk(code) => format!("Squawk {}", code.as_str()),
            _ => return,
        };
        self.notes.remarks.push(remark);
    }

    /// Words in front of the first instruction name the aircraft and the unit, not the route.
    fn start(&mut self, is_amended: bool) {
        self.is_amended |= is_amended;
        if !self.is_under_way {
            self.is_under_way = true;
            self.notes.unread.append(&mut self.way.take_address());
        }
    }

    /// A limit without its kind can be the destination by its short name, `DCA` for `KDCA`.
    fn take_limit(&mut self, to: ClearanceLimit) {
        let destination = self.way.destination();
        let to = match to {
            ClearanceLimit::Fix { ident }
                if destination.is_some_and(|place| place.strip_prefix('K') == Some(&ident)) =>
            {
                ClearanceLimit::Airport {
                    ident: format!("K{ident}"),
                }
            }
            other => other,
        };
        if let ClearanceLimit::Airport { ident } = &to {
            self.way.end_at_airport(ident);
        }
        self.limit = Some(to);
    }

    /// The limit, when the words after it make it a point on the way.
    fn take_limiting_fix(&mut self) -> Option<String> {
        let ident = match &self.limit {
            Some(ClearanceLimit::Airport { ident })
                if self.way.destination() != Some(ident) && self.way.passes(ident) =>
            {
                ident.clone()
            }
            Some(ClearanceLimit::Fix { ident }) => ident.clone(),
            _ => return None,
        };
        self.limit = None;
        Some(ident)
    }

    fn take_transition(&mut self, point: String) {
        self.way.take_transition(point);
        self.is_on_route = true;
    }

    /// `MAINTAIN 3000 … MAINTAIN FL240`: the first is a stop on the way to the second.
    fn take_level(&mut self, level: CruisingLevel) {
        if let Some(first) = self.maintain.replace(level) {
            self.initial.get_or_insert(first);
        }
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
            if self.way.passes(point) {
                self.way.join_filed(point, &mut self.notes);
            }
            return 2;
        }
        if self.way.is_departure(word) && !self.way.is_empty() {
            return self.take_departure_again(after);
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
            self.notes
                .remarks
                .push(format!("Speed {}", cruise.cruising_speed));
        } else if let Some(place) = place_with_time(word).filter(|_| !next_is_route) {
            self.take_airport_with_time(place);
        } else if is_route_word(word) {
            let before = self.route_word_before(was_on_route);
            if !names.is_plain_word(word, before, after) {
                self.push(word);
            } else if self.is_under_way || !self.way.is_empty() {
                return self.leave_clause(rest, ahead);
            } else {
                self.notes.unread.push(word.to_owned());
            }
        } else if is_vocabulary(word) {
            return self.leave_clause(rest, ahead);
        } else {
            self.notes.unread.push(word.to_owned());
        }
        1
    }

    /// The departure airport behind the start of a route: the whole route follows, or it is not
    /// part of one. A flight back to where it began has it at its end.
    fn take_departure_again(&mut self, after: &[&str]) -> usize {
        let is_round_trip = self.way.departure() == self.way.destination();
        let leads_on = after.first().is_some_and(|next| is_route_word(next))
            || matches!(phrase(after), Some((Phrase::Direct, _)));
        if leads_on && !is_round_trip {
            self.way.start_again();
            self.is_on_route = true;
        } else if !is_round_trip {
            let departure = self.way.departure().map(str::to_owned);
            self.notes.unread.extend(departure);
        }
        1
    }

    /// The word of the route that the next one follows. A sentence can stop behind `DIRECT`, but not
    /// behind an airway, which needs its end.
    fn route_word_before(&self, was_on_route: bool) -> Option<&str> {
        let last = self.way.last().filter(|_| was_on_route)?;
        (!self.is_new_sentence || is_airway(last)).then_some(last)
    }

    /// Leaves the words from the first of `rest` on that belong to it, and returns how many that are.
    fn leave_clause(&mut self, rest: &[&str], ahead: &[Word]) -> usize {
        let clause = clause_length(rest, ahead);
        let said = rest.get(..clause).unwrap_or_default().join(" ");
        self.notes.unread.push(said);
        clause
    }

    fn push(&mut self, word: &str) {
        self.is_on_route = true;
        self.way.push(word, &mut self.notes);
    }

    /// Item 13 and Item 16 write a time behind the airport. Behind the last word it is the
    /// destination with its flying time.
    fn take_airport_with_time(&mut self, place: &str) {
        if self.way.is_empty() && self.way.is_departure(place) {
            return;
        }
        if self.limit.is_none() {
            self.take_limit(ClearanceLimit::Airport {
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
            self.notes.unread.push("EXPECT ROUTE".to_owned());
        } else {
            self.notes
                .remarks
                .push(format!("Expect route {}", route.join(" ")));
        }
        route.len()
    }

    fn finish(mut self) -> ParsedAtcAmendment {
        let departure = self
            .new_departure
            .filter(|place| self.way.departure() != Some(place));
        let filed_destination = self.way.destination().map(str::to_owned);
        let is_instruction = self.is_under_way && !self.is_labelled && self.limit.is_none();
        let mut route = self.way.finish(is_instruction, &mut self.notes);
        let mut remarks = Vec::new();
        let mut destination = None;
        match self.limit.take() {
            Some(ClearanceLimit::Airport { ident }) => destination = Some(ident),
            Some(ClearanceLimit::Fix { ident }) => {
                remarks.push(format!("Cleared only to {ident}"));
                // The airway in front needs the point it is left at.
                if route.last().is_some_and(|word| is_airway(word)) {
                    route.push(ident);
                }
            }
            None => {}
        }
        // A level to expect makes the one to maintain a stop on the way to it.
        let (cruising_level, initial_level) = match self.expect {
            Some(expected) => (Some(expected), self.initial.or(self.maintain)),
            None => (self.maintain, self.initial),
        };
        remarks.extend(self.profile.map(profile_text).or_else(|| {
            initial_level.map(|level| format!("Maintain {} at first", level_text(level)))
        }));
        remarks.append(&mut self.notes.remarks);
        ParsedAtcAmendment {
            route_raw: route.join(" "),
            cruising_level,
            initial_level,
            departure,
            destination: destination.filter(|place| filed_destination.as_ref() != Some(place)),
            remarks,
            unread: self.notes.unread,
        }
    }
}

fn profile_text((profile, limit): (Profile, Option<CruisingLevel>)) -> String {
    let via = match profile {
        Profile::Departure => "Climb via SID",
        Profile::Arrival => "Descend via STAR",
    };
    limit.map_or_else(
        || via.to_owned(),
        |level| format!("{via} except maintain {}", level_text(level)),
    )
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
