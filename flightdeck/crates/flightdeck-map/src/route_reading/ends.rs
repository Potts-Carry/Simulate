//! Tells the aerodromes at the ends of a pasted route from the words between them.

use icao_fpl::icao::RouteToken;

/// Whether a word is formed like the designator of an aerodrome.
///
/// Airways and procedures can have as many letters. They have no point either when they do not fit
/// the route, and they are not taken for an aerodrome that is not known.
pub(super) fn is_aerodrome_name(word: &str) -> bool {
    let is_name = (3..=4).contains(&word.len()) && word.bytes().all(|b| b.is_ascii_alphanumeric());
    let is_procedure = word
        .strip_suffix(|c: char| c.is_ascii_digit())
        .is_some_and(|name| name.bytes().all(|b| b.is_ascii_uppercase()));
    is_name && !is_procedure && matches!(RouteToken::parse(word), Ok(RouteToken::Identifier(_)))
}

/// The aerodrome in a last word such as `KTEB/0130`, which also has a time.
pub(super) fn without_time(word: &str) -> &str {
    word.split_once('/')
        .filter(|(name, time)| {
            is_aerodrome_name(name) && time.len() == 4 && time.bytes().all(|b| b.is_ascii_digit())
        })
        .map_or(word, |(name, _)| name)
}

/// Whether the words between two aerodromes only say that the flight is direct.
pub(super) fn is_all_direct<'a>(words: impl IntoIterator<Item = &'a str>) -> bool {
    words
        .into_iter()
        .all(|word| word.eq_ignore_ascii_case("DCT"))
}
