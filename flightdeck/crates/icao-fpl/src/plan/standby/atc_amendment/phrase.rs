//! The phrases of a clearance: ICAO Doc 4444 (PANS-ATM) 4.5.7.2 and 12.3.2 to 12.3.3, and the
//! shorter forms that printed clearances use.

use super::level::{level, level_alone};
use super::words::{FILED_BETWEEN, has_letter};
use crate::clearance::{ClearanceLimit, FrequencyKhz, SquawkCode};
use crate::icao::{CruisingLevel, RouteToken, is_procedure_name};

/// What a phrase says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Phrase {
    /// `THE`, `AND`, `AIRPORT`: nothing by themselves.
    Connective,
    /// `ROUTE:` and the like, in front of a route.
    Label,
    /// `CLEARED`, `PROCEED`: an instruction starts. `is_amended` after `RECLEARED`.
    Cleared { is_amended: bool },
    /// `VIA`, `THEN`: the route goes on.
    Onward,
    /// `CLEARED [FROM x] TO y`.
    Limit {
        is_amended: bool,
        from: Option<String>,
        to: ClearanceLimit,
    },
    /// `DIRECT [TO]`.
    Direct,
    /// `AS FILED`, `FLIGHT PLANNED ROUTE`, `REST OF CLEARANCE UNCHANGED`.
    AsFiled,
    /// The filed route between two points of a dotted route.
    FiledBetween,
    /// `PORTT FOUR DEPARTURE`, as `PORTT4`.
    Departure(String),
    /// `BLARE TRANSITION`.
    Transition(String),
    /// `BLUEZ THREE ARRIVAL`, as `BLUEZ3`.
    Arrival(String),
    /// `MAINTAIN 5000`.
    Maintain(CruisingLevel),
    /// `CLIMB VIA SID`, with its top level.
    ClimbViaSid(Option<CruisingLevel>),
    /// `EXPECT 6000 10 MINUTES AFTER DEPARTURE`.
    Expect(CruisingLevel, Option<u16>),
    /// `EXPECT ROUTE`, in front of a route that is not cleared yet.
    ExpectRoute,
    /// `DEPARTURE FREQUENCY 132.425`.
    Frequency(FrequencyKhz),
    /// `SQUAWK 4321`.
    Squawk(SquawkCode),
    /// `RADAR VECTORS TO`, `WHEN ABLE`: how the next words are flown, which a route cannot say.
    Aside,
}

impl Phrase {
    /// True when the phrase starts an instruction of its own, so words in front of it that could
    /// not be read are complete.
    pub(super) const fn starts_anew(&self) -> bool {
        !matches!(
            self,
            Self::Connective
                | Self::Label
                | Self::Direct
                | Self::Departure(_)
                | Self::Transition(_)
                | Self::Arrival(_)
        )
    }
}

/// Words that clearances are made of. Outside a phrase they are not read, and never a point.
///
/// `CLR`, `DEP`, and `MIN` are not here: navaids have such names, so these count only in a phrase.
pub(super) const VOCABULARY: &str = "ABLE ABOVE ACROSS ACTIVE ADVISE ADVISED AERODROME AFTER ALTITUDE APPROACH APPROVED ARRIVAL \
    AS AT ATIS AVAILABLE BEFORE BELOW BETWEEN BLOCK BY CALL CANCEL CENTER CENTRE CHANGE \
    CLEARANCE CLEARS CLIMB CONTACT CONTROL CROSS CROSSING DECIMAL DEGREES DELAY DELIVERY DEPART \
    DEPARTURE DESCEND DUE EAST EDCT EIGHT ENTER EXCEPT EXPECT FEET FILED FINAL FIVE FIX FL \
    FLIGHT FLY FOR FOUR FREQ FREQUENCY FROM FT FULL FURTHER GROUND HEADING HOLD HOLDING HUNDRED \
    IF ILS IN INFORMATION INITIAL INITIALLY INTERCEPT INTERSECTION IS JOIN LAND LEAVE LEFT LEVEL \
    LIMIT LOWER MAINT MAINTAIN MINS MINUTES MONITOR MSL NINE NINER NORTH NOT OF OFF ON ONE OR \
    ORBIT OUTBOUND OWN PASSING PLAN PLANNED POINT RADAR RADIAL RATE REACHING READ REJOIN RELEASE \
    RELEASED REMAIN REMAINDER REMARKS REPORT REST RESUME RIGHT RNAV RUNWAY RWY SEVEN SID SIX SOUTH \
    SPEED SQUAWK STAND STANDARD STANDBY STAR TAXI TEN THOUSAND THREE TIME TO TOWER TRACK TRANS \
    TRANSITION TURN TWO UNABLE UNCHANGED UNLESS UNTIL VECTOR VECTORS VOID WEST WHEN WIND WITH \
    WITHIN ZERO";

pub(super) fn is_vocabulary(word: &str) -> bool {
    VOCABULARY.split(' ').any(|known| known == word)
}

type Words<'w, 't> = &'w [&'t str];
type Found<'w, 't> = Option<(Phrase, Words<'w, 't>)>;

/// The phrase that `words` start with, and the words after it.
pub(super) fn phrase<'w, 't>(words: Words<'w, 't>) -> Found<'w, 't> {
    limit(words)
        .or_else(|| way(words))
        .or_else(|| levels(words))
        .or_else(|| radio(words))
        .or_else(|| procedure(words))
        .or_else(|| lead(words))
}

/// True for a word that Item 15 can hold: a point, an airway, a procedure, a change of level.
///
/// English words of up to seven letters pass for procedures by their spelling, so a longer name
/// must have the digit that every published procedure has.
pub(super) fn is_route_word(word: &str) -> bool {
    if is_vocabulary(word) || is_runway(word) {
        return false;
    }
    match RouteToken::parse(word) {
        Ok(RouteToken::Identifier(name)) => {
            has_letter(&name) && (name.len() <= 5 || name.contains(|c: char| c.is_ascii_digit()))
        }
        Ok(_) => true,
        Err(_) => is_decimal_position(word),
    }
}

/// `40.58/-74.70`.
fn is_decimal_position(word: &str) -> bool {
    word.split_once('/')
        .is_some_and(|(lat, lon)| lat.parse::<f64>().is_ok() && lon.parse::<f64>().is_ok())
}

/// An identifier that could limit a clearance.
pub(super) fn is_place(word: &str) -> bool {
    (2..=5).contains(&word.len())
        && word.bytes().all(|b| b.is_ascii_alphanumeric())
        && has_letter(word)
        && !is_vocabulary(word)
        && level_alone(word).is_none()
}

fn limit<'w, 't>(words: Words<'w, 't>) -> Found<'w, 't> {
    let (is_amended, rest) = match words {
        ["CLEARED" | "CLRD" | "CLR", rest @ ..] | ["CLEARS", _, rest @ ..] => (false, rest),
        ["RECLEARED", rest @ ..] => (true, rest),
        _ => return None,
    };
    let (from, rest) = match rest {
        ["FROM", from, rest @ ..] if is_place(from) => (Some((*from).to_owned()), rest),
        _ => (None, rest),
    };
    let (["TO", "THE", place, rest @ ..] | ["TO", place, rest @ ..]) = rest else {
        return None;
    };
    let (to, rest) = limit_place(place, rest)?;
    let phrase = Phrase::Limit {
        is_amended,
        from,
        to,
    };
    Some((phrase, rest))
}

/// Tells an airport from a fix. Five letters are a fix, or the name of a town that more words
/// belong to, as in `DOVER AIRPORT`; such a name is not an identifier.
fn limit_place<'w, 't>(
    place: &str,
    rest: Words<'w, 't>,
) -> Option<(ClearanceLimit, Words<'w, 't>)> {
    if !is_place(place) {
        return None;
    }
    let ident = place.to_owned();
    let is_code = place.len() <= 4;
    match rest {
        ["AIRPORT" | "ARPT" | "AERODROME", rest @ ..] => {
            is_code.then_some((ClearanceLimit::Airport { ident }, rest))
        }
        ["VOR" | "VORTAC" | "NDB" | "FIX" | "INTERSECTION", rest @ ..] => {
            Some((ClearanceLimit::Fix { ident }, rest))
        }
        _ if is_code => Some((ClearanceLimit::Airport { ident }, rest)),
        _ => (rest.is_empty() || phrase(rest).is_some_and(|(next, _)| next.starts_anew()))
            .then_some((ClearanceLimit::Fix { ident }, rest)),
    }
}

fn way<'w, 't>(words: Words<'w, 't>) -> Found<'w, 't> {
    Some(match words {
        ["DIRECT" | "DCT", "TO", rest @ ..] | ["DIRECT" | "DCT", rest @ ..] => {
            (Phrase::Direct, rest)
        }
        ["AS", "FILED", rest @ ..]
        | ["FLIGHT", "PLANNED", "ROUTE", rest @ ..]
        | [
            "REST" | "REMAINDER",
            "OF",
            "THE",
            "ROUTE" | "CLEARANCE",
            "UNCHANGED",
            rest @ ..,
        ]
        | [
            "REST" | "REMAINDER",
            "OF",
            "ROUTE" | "CLEARANCE",
            "UNCHANGED",
            rest @ ..,
        ]
        | [
            "REST" | "REMAINDER",
            "OF",
            "THE",
            "ROUTE",
            "AS",
            "FILED",
            rest @ ..,
        ]
        | [
            "REST" | "REMAINDER",
            "OF",
            "ROUTE",
            "AS",
            "FILED",
            rest @ ..,
        ] => (Phrase::AsFiled, rest),
        [between, rest @ ..] if *between == FILED_BETWEEN => (Phrase::FiledBetween, rest),
        ["RADAR", "VECTORS" | "VECTOR", "TO", rest @ ..]
        | ["RADAR", "VECTORS" | "VECTOR", rest @ ..]
        | ["WHEN", "ABLE", rest @ ..]
        | ["CTC", "GND" | "GROUND" | "TWR" | "TOWER", rest @ ..] => (Phrase::Aside, rest),
        _ => return None,
    })
}

fn levels<'w, 't>(words: Words<'w, 't>) -> Found<'w, 't> {
    match words {
        ["CLIMB" | "CLB", "VIA", "THE", "SID", rest @ ..]
        | ["CLIMB" | "CLB", "VIA", "SID", rest @ ..] => {
            let top = match rest {
                ["TO", rest @ ..] | ["EXCEPT" | "EXC", "MAINTAIN" | "MAINT", rest @ ..] => {
                    level(rest)
                }
                _ => None,
            };
            Some(
                top.map_or((Phrase::ClimbViaSid(None), rest), |(top, rest)| {
                    (Phrase::ClimbViaSid(Some(top)), rest)
                }),
            )
        }
        ["EXPECT" | "EXP", "ROUTE", "VIA", rest @ ..] | ["EXPECT" | "EXP", "ROUTE", rest @ ..] => {
            Some((Phrase::ExpectRoute, rest))
        }
        ["EXPECT" | "EXP", rest @ ..] => {
            let (expected, rest) = level(rest)?;
            let (minutes, rest) = minutes_after_departure(rest);
            Some((Phrase::Expect(expected, minutes), rest))
        }
        ["CLIMB" | "DESCEND", "AND", "MAINTAIN" | "MAINT", rest @ ..]
        | ["CLIMB" | "DESCEND", "TO", rest @ ..]
        | ["CLIMB" | "DESCEND" | "MAINTAIN" | "MAINT", rest @ ..] => {
            let (assigned, rest) = level(rest)?;
            Some((Phrase::Maintain(assigned), rest))
        }
        _ => None,
    }
}

fn minutes_after_departure<'w, 't>(words: Words<'w, 't>) -> (Option<u16>, Words<'w, 't>) {
    let unit = words
        .iter()
        .take(3)
        .position(|word| matches!(*word, "MINUTES" | "MINS" | "MIN"));
    if let Some(at) = unit
        && let Some(minutes) = words.get(..at).and_then(minutes_count)
        && let Some(["AFTER" | "AFT", "DEPARTURE" | "DEP" | "DP", rest @ ..]) =
            words.get(at.saturating_add(1)..)
    {
        return (Some(minutes), rest);
    }
    (None, words)
}

/// `10`, `TEN`, or `ONE ZERO`.
fn minutes_count(words: &[&str]) -> Option<u16> {
    match words {
        [] => None,
        ["TEN"] => Some(10),
        _ => words
            .iter()
            .map(|word| spoken_digit(word))
            .collect::<String>()
            .parse()
            .ok(),
    }
}

/// The digit of a spoken number, and any other word as it is.
fn spoken_digit(word: &str) -> &str {
    match word {
        "ZERO" => "0",
        "ONE" => "1",
        "TWO" => "2",
        "THREE" => "3",
        "FOUR" => "4",
        "FIVE" => "5",
        "SIX" => "6",
        "SEVEN" => "7",
        "EIGHT" => "8",
        "NINE" | "NINER" => "9",
        written => written,
    }
}

fn radio<'w, 't>(words: Words<'w, 't>) -> Found<'w, 't> {
    if let ["SQUAWK" | "SQK", code, rest @ ..] = words {
        return Some((Phrase::Squawk(SquawkCode::new(code).ok()?), rest));
    }
    // A frequency without its unit can be that of ground or tower, so it is not read.
    let (["DEPARTURE" | "DEP", "FREQUENCY" | "FREQ", rest @ ..]
    | ["DEPARTURE" | "DEP" | "DPFRQ", rest @ ..]) = words
    else {
        return None;
    };
    let (["IS" | "ON", megahertz, rest @ ..] | [megahertz, rest @ ..]) = rest else {
        return None;
    };
    Some((Phrase::Frequency(frequency(megahertz)?), rest))
}

/// `132.425`, or `126.82` for the 25 kHz channel 126.825.
fn frequency(megahertz: &str) -> Option<FrequencyKhz> {
    let (whole, decimals) = megahertz.split_once('.')?;
    let last_digit = match decimals.len() {
        2 if decimals.ends_with(['2', '7']) => "5",
        1..=3 => "",
        _ => return None,
    };
    let khz = format!("{whole}{:0<3}", format!("{decimals}{last_digit}"));
    (whole.len() == 3)
        .then(|| khz.parse().ok())
        .flatten()
        .and_then(|khz| FrequencyKhz::new(khz).ok())
}

fn procedure<'w, 't>(words: Words<'w, 't>) -> Found<'w, 't> {
    if let [point, "TRANSITION" | "TRANS", rest @ ..] = words {
        return is_route_word(point).then(|| (Phrase::Transition((*point).to_owned()), rest));
    }
    let (name, kind, rest) = match words {
        [name, kind, rest @ ..] if is_published_name(name) => ((*name).to_owned(), kind, rest),
        [stem, number, kind, rest @ ..] => (spoken_name(stem, number)?, kind, rest),
        _ => return None,
    };
    match *kind {
        "DEPARTURE" | "DEP" => Some((Phrase::Departure(name), rest)),
        "ARRIVAL" | "ARR" => Some((Phrase::Arrival(name), rest)),
        _ => None,
    }
}

fn is_published_name(name: &str) -> bool {
    name.len() <= 7 && is_procedure_name(name) && !is_runway(name)
}

/// `RWY22L` and `ILS4R`, which are said next to a procedure and are no part of a route.
fn is_runway(word: &str) -> bool {
    let number = ["RWY", "RW", "ILS", "LOC", "RNAV"]
        .iter()
        .find_map(|kind| word.strip_prefix(kind))
        .map(|end| end.trim_end_matches(['L', 'R', 'C']));
    number.is_some_and(|n| (1..=2).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()))
}

/// `PORTT FOUR` and `PORTT 4` as the published `PORTT4`.
fn spoken_name(stem: &str, number: &str) -> Option<String> {
    let number = spoken_digit(number);
    let name = format!("{stem}{number}");
    (!is_vocabulary(stem)
        && !stem.contains(|c: char| c.is_ascii_digit())
        && is_published_name(&name))
    .then_some(name)
}

fn lead<'w, 't>(words: Words<'w, 't>) -> Found<'w, 't> {
    Some(match words {
        ["RECLEARED", rest @ ..] => (Phrase::Cleared { is_amended: true }, rest),
        ["CLEARED" | "CLRD" | "PROCEED", rest @ ..] => {
            (Phrase::Cleared { is_amended: false }, rest)
        }
        // An abbreviation this short is also a navaid.
        ["CLR", rest @ ..]
            if matches!(rest.first(), Some(&("DIRECT" | "VIA" | "AS" | "FLIGHT"))) =>
        {
            (Phrase::Cleared { is_amended: false }, rest)
        }
        ["VIA" | "THEN", rest @ ..] => (Phrase::Onward, rest),
        ["FULL", "ROUTE", "CLEARANCE", rest @ ..]
        | ["AMENDED", "CLEARANCE", rest @ ..]
        | ["ROUTE" | "REROUTE" | "AMENDED" | "PDC", rest @ ..] => (Phrase::Label, rest),
        ["THE" | "AND" | "AIRPORT" | "ARPT", rest @ ..] => (Phrase::Connective, rest),
        _ => return None,
    })
}
