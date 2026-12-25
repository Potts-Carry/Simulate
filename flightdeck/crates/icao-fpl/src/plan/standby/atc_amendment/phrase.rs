//! The phrases of a clearance: ICAO Doc 4444 (PANS-ATM) 4.5.7.2 and 12.3.2 to 12.3.3, FAA Order
//! JO 7110.65 4-2-1 to 4-7-1 and 14-1-3, and the text of data link clearances in the CPDLC guide
//! of the Data Communications Implementation Team (DCIT), chapter 6.

mod levels;
#[cfg(test)]
mod tests;
mod way;

use super::level::level_alone;
use super::words::has_letter;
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
    /// `ROUTE CLEARANCE`: the route is in the part of a data link message that is loaded.
    Loadable,
    /// `AT SMYRA` in front of a clearance: the flight leaves its route there.
    Leaving(String),
    /// `DIRECT [TO]`.
    Direct,
    /// `SBY 310 RADIAL 25 MILE FIX`, as `SBY310025`.
    RadialFix(String),
    /// `AS FILED`, `FLIGHT PLANNED ROUTE`.
    AsFiled,
    /// `REST OF CLEARANCE UNCHANGED`, with the point of `AFTER SMYRA` in front of it.
    RestAsFiled(Option<String>),
    /// The filed route between two points of a dotted route.
    FiledBetween,
    /// `CHANGE V29 DQO TO READ`, or `CHANGE ROUTE TO READ`, which does not say the old portion.
    Change(Option<Vec<String>>),
    /// `PORTT FOUR DEPARTURE [TO BLARE]`, as `PORTT4` and `BLARE`.
    Departure(String, Option<String>),
    /// `NO SID`.
    NoDeparture,
    /// `BLARE TRANSITION`.
    Transition(String),
    /// `BLUEZ THREE ARRIVAL`, as `BLUEZ3`.
    Arrival(String),
    /// `MAINTAIN 5000`.
    Maintain(CruisingLevel),
    /// `CRUISE 5000`: any level up to this one.
    Cruise(CruisingLevel),
    /// `CLIMB VIA SID`, with its name and its top level.
    ClimbVia(Option<String>, Option<CruisingLevel>),
    /// `DESCEND VIA BLUEZ THREE ARRIVAL`.
    DescendVia(Option<String>),
    /// `EXCEPT MAINTAIN 5000`, behind the name of the procedure to climb or descend by.
    ExceptMaintain(CruisingLevel),
    /// `EXPECT 6000 10 MINUTES AFTER DEPARTURE`, and when as display text.
    Expect(CruisingLevel, Option<String>),
    /// `EXPECT ROUTE`, in front of a route that is not cleared yet.
    ExpectRoute,
    /// `DEPARTURE FREQUENCY 132.425`.
    Frequency(FrequencyKhz),
    /// `DEPARTURE FREQUENCY SEE SID`.
    FrequencyOnChart,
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
                | Self::RadialFix(_)
                | Self::Departure(..)
                | Self::NoDeparture
                | Self::Transition(_)
                | Self::Arrival(_)
        )
    }
}

/// Words that clearances are made of. Outside a phrase they are not read, and never a point.
///
/// `CLR`, `DEP`, and `MIN` are not here: navaids have such names, so these count only in a phrase.
/// So do `MILES` and `KNOTS`, which are fixes.
pub(super) const VOCABULARY: &str = "ABLE ABOVE ACROSS ACTIVE ADVISE ADVISED AERODROME AFTER ALTITUDE AMEND APPROACH APPROVED \
    ARRIVAL AS AT ATIS AVAILABLE BEFORE BELOW BETWEEN BLOCK BY CALL CANCEL CENTER CENTRE CHANGE \
    CLEARANCE CLEARS CLIMB CONTACT CONTROL CROSS CROSSING CRUISE DECIMAL DEGREES DELAY DELIVERY \
    DEPART DEPARTURE DESCEND DEVIATE DISCRETION DPFREQ DPFRQ DUE EAST EDCT EIGHT ENTER EXCEPT \
    EXPECT FEET FILED FINAL FIVE FIX FL FLIGHT FLY FOR FOUR FREQ FREQUENCY FROM FT FULL FURTHER \
    GROUND HEADING HOLD HOLDING HUNDRED IF ILS IN INBOUND INFORMATION INITIAL INITIALLY INTERCEPT \
    INTERSECTION IS JOIN LAND LANDING LEAVE LEFT LEVEL LIMIT LOAD LOWER MAINT MAINTAIN MINS \
    MINUTES MONITOR MSL NINE NINER NORTH NOT OBSTACLE OF OFF OFFSET ON ONE OR ORBIT OUTBOUND OWN \
    PASSING PLAN PLANNED POINT RADAR RADIAL RATE REACHING READ REJOIN RELEASE RELEASED REMAIN \
    REMAINDER REMARKS REPORT REST RESUME RIGHT RNAV RUNWAY RWY SEVEN SID SIX SOUTH SPEED SQUAWK \
    STAND STANDARD STANDBY STAR SUBSTITUTE TAXI TEN THOUSAND THREE THROUGH TIME TO TOWER TRACK \
    TRANS TRANSITION TRSN TURN TWO UNABLE UNCHANGED UNCHNGD UNLESS UNTIL VECTOR VECTORS VOID \
    WAYPOINT WEST WHEN WIND WITH WITHIN ZERO";

pub(super) fn is_vocabulary(word: &str) -> bool {
    VOCABULARY.split(' ').any(|known| known == word)
}

type Words<'w, 't> = &'w [&'t str];
type Found<'w, 't> = Option<(Phrase, Words<'w, 't>)>;

/// The phrase that `words` start with, and the words after it.
pub(super) fn phrase<'w, 't>(words: Words<'w, 't>) -> Found<'w, 't> {
    limit(words)
        .or_else(|| way::way(words))
        .or_else(|| levels::levels(words))
        .or_else(|| radio(words))
        .or_else(|| way::procedure(words))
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
/// belong to, as in `DOVER AIRPORT`; such a name is not an identifier. Up to three letters are a
/// navaid, because an airport with such a code has `AIRPORT` behind it: JO 7110.65 4-2-1.
fn limit_place<'w, 't>(
    place: &str,
    rest: Words<'w, 't>,
) -> Option<(ClearanceLimit, Words<'w, 't>)> {
    if !is_place(place) {
        return None;
    }
    let ident = place.to_owned();
    let is_code = place.len() <= 4;
    let is_navaid = place.len() < 4 && place.bytes().all(|b| b.is_ascii_alphabetic());
    match rest {
        ["AIRPORT" | "ARPT" | "AERODROME", rest @ ..] => {
            is_code.then_some((ClearanceLimit::Airport { ident }, rest))
        }
        [
            "VOR" | "VORTAC" | "VOR/DME" | "TACAN" | "NDB" | "FIX" | "INTERSECTION" | "WAYPOINT",
            rest @ ..,
        ] => Some((ClearanceLimit::Fix { ident }, rest)),
        _ if is_navaid => Some((ClearanceLimit::Fix { ident }, rest)),
        _ if is_code => Some((ClearanceLimit::Airport { ident }, rest)),
        _ => (rest.is_empty() || phrase(rest).is_some_and(|(next, _)| next.starts_anew()))
            .then_some((ClearanceLimit::Fix { ident }, rest)),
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
    | ["DEPARTURE" | "DEP" | "DPFRQ" | "DPFREQ", rest @ ..]) = words
    else {
        return None;
    };
    if let ["SEE", "SID", rest @ ..] = rest {
        return Some((Phrase::FrequencyOnChart, rest));
    }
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
        | ["AMEND", "ROUTE" | "ALTITUDE", rest @ ..]
        | ["ROUTE" | "REROUTE" | "AMENDED" | "PDC", rest @ ..] => (Phrase::Label, rest),
        ["DESTINATION", "AS", "FILED", rest @ ..]
        | ["THE" | "AND" | "AIRPORT" | "ARPT", rest @ ..] => (Phrase::Connective, rest),
        _ => return None,
    })
}
