//! Reading lists from the Aviation Weather Center data API.

use serde::de::DeserializeOwned;

use crate::civil_time::civil_to_unix;
use crate::error::TerminalError;

/// Reads a JSON list. The API answers a search without matches with an empty body.
pub(crate) fn parse_list<T: DeserializeOwned>(
    bytes: &[u8],
    product: &'static str,
) -> Result<Vec<T>, TerminalError> {
    if bytes.trim_ascii().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_slice(bytes).map_err(|source| TerminalError::Json { product, source })
}

/// Reads the `YYYY-MM-DDTHH:MM:SS.sssZ` form the API writes.
pub(crate) fn iso_to_unix(text: &str) -> Option<i64> {
    let part = |range: std::ops::Range<usize>| text.get(range)?.parse::<u8>().ok();
    text.ends_with('Z').then_some(())?;
    civil_to_unix(
        text.get(0..4)?.parse().ok()?,
        part(5..7)?,
        part(8..10)?,
        part(11..13)?,
        part(14..16)?,
        part(17..19)?,
    )
}
