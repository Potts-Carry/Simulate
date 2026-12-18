//! FAA Graphic TFR index, XNOTAM area schedules and chart geometry for both EFB hosts.

mod presentation;
mod schedule;
#[cfg(test)]
mod tests;
mod xml;

pub use presentation::TfrOverlay;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use xml::Area;

/// FAA endpoints are independent of the displayed route and aircraft position.
pub const INDEX_PATH: &str = "/tfrapi/getTfrList";

/// Error decoding a Graphic TFR index. The host may still show a marked, stale cache.
#[derive(Debug, thiserror::Error)]
pub enum TfrError {
    /// List data was unreadable.
    #[error("Invalid FAA Graphic TFR index: {0}")]
    Index(#[from] serde_json::Error),
    /// The reply cannot be a complete index.
    #[error("Invalid FAA Graphic TFR index size ({0} notices)")]
    Count(usize),
    /// FDC identifiers must be unambiguous before constructing download paths.
    #[error("Invalid or duplicate FDC identifier {0}")]
    Identifier(String),
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
struct Listing {
    notam_id: String,
    facility: String,
    #[serde(rename = "type")]
    category: String,
    #[serde(default)]
    mod_abs_time: String,
}

impl Listing {
    fn valid(&self) -> bool {
        matches!(self.notam_id.as_bytes(), [b'0'..=b'9', b'/', rest @ ..]
            if rest.len() == 4 && rest.iter().all(u8::is_ascii_digit))
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Notice {
    listing: Listing,
    // None means the detail still needs fetching. Some(empty) is a published
    // notice without usable geometry, which should not be fetched on every poll.
    areas: Option<Vec<Area>>,
}

/// Normalized, cacheable snapshot. Reconcile against a complete index to remove cancellations.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct TfrCatalog {
    checked_at: i64,
    notices: Vec<Notice>,
}

/// A missing or changed FAA detail document.
#[derive(Clone, Debug, Serialize)]
pub struct TfrRequest {
    /// FDC identifier, e.g. `6/3491`.
    pub id: String,
    /// Absolute path on the FAA TFR host or the same-origin EFB proxy.
    pub path: String,
}

impl TfrCatalog {
    /// Replace the index, reusing only details with the same FDC identifier and modification stamp.
    pub fn reconcile(&self, index: &str, checked_at: i64) -> Result<Self, TfrError> {
        let listings: Vec<Listing> = serde_json::from_str(index)?;
        if listings.is_empty() || listings.len() > 2048 {
            return Err(TfrError::Count(listings.len()));
        }
        let mut ids = BTreeSet::new();
        let previous: BTreeMap<_, _> = self
            .notices
            .iter()
            .map(|n| (n.listing.notam_id.as_str(), n))
            .collect();
        let mut notices = Vec::with_capacity(listings.len());
        for listing in listings {
            if !listing.valid() || !ids.insert(listing.notam_id.clone()) {
                return Err(TfrError::Identifier(listing.notam_id));
            }
            let areas = previous
                .get(listing.notam_id.as_str())
                .filter(|n| !listing.mod_abs_time.is_empty() && n.listing == listing)
                .and_then(|n| n.areas.clone());
            notices.push(Notice { listing, areas });
        }
        Ok(Self {
            checked_at,
            notices,
        })
    }

    /// Returns pending downloads without sending location or route data to the FAA.
    #[must_use]
    pub fn pending(&self) -> Vec<TfrRequest> {
        self.notices
            .iter()
            .filter(|n| n.areas.is_none() && n.listing.valid())
            .map(|n| {
                let id = &n.listing.notam_id;
                TfrRequest {
                    id: id.clone(),
                    path: format!("/download/detail_{}.xml", id.replace('/', "_")),
                }
            })
            .collect()
    }

    /// Accept a matching XNOTAM document. Bad or missing responses remain pending.
    pub fn supply(&mut self, id: &str, detail: &str) -> bool {
        let Some(notice) = self.notices.iter_mut().find(|n| n.listing.notam_id == id) else {
            return false;
        };
        let Some(areas) = xml::areas(detail, id) else {
            return false;
        };
        notice.areas = Some(areas);
        true
    }

    /// Unix UTC time of the last complete index response, independent of the map's time override.
    #[must_use]
    pub fn checked_at(&self) -> i64 {
        self.checked_at
    }
}
