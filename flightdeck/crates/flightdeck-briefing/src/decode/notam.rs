//! Turns the contractions of FAA/ICAO notices into words.

use super::DecodedAviationReport;

mod words;

use words::{DIRECTIONS, UNITS, WEATHER_WORDS, WORDS};

/// A domestic notice: `!EWR 12/069 EWR RWY 11/29 CLSD 2612230400-2612232200`.
struct Notice<'a> {
    /// What is said, without the number of the notice and without its times.
    body: Vec<&'a str>,
    /// When it applies, in words.
    window: Option<String>,
}

impl<'a> Notice<'a> {
    fn read(raw: &'a str) -> Self {
        let mut body: Vec<&str> = raw.split_whitespace().collect();
        if let [office, number, _place, ..] = body.as_slice()
            && office.starts_with('!')
            && is_notice_number(number)
        {
            body.drain(..3);
        }
        let window = body.last().and_then(|last| window_words(last));
        if window.is_some() {
            body.pop();
        }
        Self { body, window }
    }
}

pub(super) fn decode_notam_report(raw_notam: &str) -> DecodedAviationReport {
    let notice = Notice::read(raw_notam);
    let mut fields = Vec::new();
    let mut decoded_text = sentence(&notice.body, false);
    if let Some(window) = notice.window {
        super::push_field(&mut fields, "Effective", window.clone());
        if !decoded_text.is_empty() && !decoded_text.ends_with('.') {
            decoded_text.push('.');
        }
        decoded_text = format!("{decoded_text} In effect {window}.")
            .trim_start()
            .to_owned();
    }
    DecodedAviationReport {
        decoded_text,
        fields,
    }
}

/// What a notice says, for a place that gives its number and its times itself.
pub(super) fn notice_words(raw_notam: &str) -> String {
    sentence(&Notice::read(raw_notam).body, false)
}

/// Text of a weather advisory, where `LGT` is "light" and not "lighting".
pub(super) fn weather_words(raw: &str) -> String {
    sentence(&raw.split_whitespace().collect::<Vec<_>>(), true)
}

fn is_notice_number(token: &str) -> bool {
    token.split_once('/').is_some_and(|(month, number)| {
        let is_digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        is_digits(month) && is_digits(number)
    })
}

/// `2612230400-2612232200`, `2612230400-2612232200EST` or `2612230400-PERM`.
fn window_words(token: &str) -> Option<String> {
    let (start, end) = token.split_once('-')?;
    let start = instant_words(start)?;
    if end == "PERM" {
        return Some(format!("from {start} until further notice"));
    }
    let (end, is_estimated) = end.strip_suffix("EST").map_or((end, false), |e| (e, true));
    let end = instant_words(end)?;
    let estimated = if is_estimated { " (estimated)" } else { "" };
    Some(format!("from {start} until {end}{estimated}"))
}

/// `2612230400` as `23 Dec 04:00Z`.
fn instant_words(digits: &str) -> Option<String> {
    if digits.len() != 10 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let part = |from: usize| digits.get(from..from + 2)?.parse::<u32>().ok();
    let (month, day, hour, minute) = (part(2)?, part(4)?, part(6)?, part(8)?);
    if !(1..=31).contains(&day) || hour > 24 || minute > 59 {
        return None;
    }
    let name = super::month_name(month)?;
    Some(format!("{day} {name} {hour:02}:{minute:02}Z"))
}

fn sentence(tokens: &[&str], is_weather: bool) -> String {
    let mut out: Vec<String> = Vec::with_capacity(tokens.len());
    let mut previous = "";
    for (index, token) in tokens.iter().enumerate() {
        let next = tokens.get(index.wrapping_add(1)).copied().unwrap_or("");
        // "AD AP" is the keyword for the airport itself.
        if !(*token == "AD" && next == "AP") {
            out.push(word(token, previous, next, is_weather));
        }
        previous = token;
    }
    let mut text = out.join(" ");
    if let Some(first) = text.get(..1).map(str::to_ascii_uppercase) {
        text.replace_range(..1, &first);
    }
    text
}

fn word(token: &str, previous: &str, next: &str, is_weather: bool) -> String {
    let core = token
        .trim_start_matches(['(', '[', '"', '\''])
        .trim_end_matches([',', ';', '.', ')', ']', '"', '\'']);
    let Some((lead, trail)) = token.split_once(core).filter(|_| !core.is_empty()) else {
        return token.to_owned();
    };
    let looked_up = |table: &[(&str, &'static str)]| {
        table
            .iter()
            .find(|(code, _)| *code == core)
            .map(|(_, words)| *words)
    };
    let is_state = core == "WI" && previous.ends_with(',');
    let replaced = if is_state {
        None
    } else {
        is_weather
            .then(|| looked_up(WEATHER_WORDS))
            .flatten()
            .or_else(|| looked_up(WORDS))
            .or_else(|| {
                let is_beside_distance = distance(previous).is_some() || distance(next).is_some();
                let is_name = matches!(previous, "TWY" | "TWYS" | "RWY" | "AND" | "RAMP" | "APRON");
                (is_beside_distance && !is_name)
                    .then(|| looked_up(DIRECTIONS))
                    .flatten()
            })
            .map(str::to_owned)
            .or_else(|| distance(core))
    };
    replaced.map_or_else(|| token.to_owned(), |words| format!("{lead}{words}{trail}"))
}

/// `650FT` as `650 ft`.
fn distance(token: &str) -> Option<String> {
    let token = token
        .trim_start_matches(['('])
        .trim_end_matches([',', '.', ')']);
    UNITS.iter().find_map(|(code, unit)| {
        let number = token.strip_suffix(code)?;
        let is_number = number.starts_with(|c: char| c.is_ascii_digit())
            && number.bytes().all(|b| b.is_ascii_digit() || b == b'.');
        is_number.then(|| format!("{number} {unit}"))
    })
}

#[cfg(test)]
mod tests;
