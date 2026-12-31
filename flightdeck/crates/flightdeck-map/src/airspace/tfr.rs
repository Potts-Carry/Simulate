//! FAA Graphic TFR index, XNOTAM area schedules and chart geometry for both EFB hosts.

mod presentation;
pub use presentation::broadcast::BroadcastArea;
mod schedule;
#[cfg(test)]
mod tests;
mod xml;

use crate::airspace::query::GeoBounds;
pub use presentation::{TfrAreaSnapshot, TfrOverlay};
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
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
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

    /// The notices with an area that meets the box, to look up many positions in it.
    #[must_use]
    pub fn near(&self, bounds: &GeoBounds) -> Self {
        let is_near = |notice: &&Notice| {
            notice.areas.iter().flatten().any(|area| {
                bounds.meets(&GeoBounds::around(
                    area.ring.iter().map(|&[lon, lat]| (lat, lon)),
                ))
            })
        };
        Self {
            checked_at: self.checked_at,
            notices: self.notices.iter().filter(is_near).cloned().collect(),
        }
    }

    /// Outer rings of all areas, in longitude and latitude.
    pub fn rings_lon_lat(&self) -> impl Iterator<Item = &[[f64; 2]]> {
        self.notices
            .iter()
            .flat_map(|notice| notice.areas.iter().flatten())
            .map(|area| area.ring.as_slice())
    }

    /// True when a notice with this FDC identifier is held.
    #[must_use]
    pub fn lists(&self, id: &str) -> bool {
        self.notices.iter().any(|n| n.listing.notam_id == id)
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

    /// Returns all normalized FDC identifiers currently held in this catalog.
    #[must_use]
    pub fn notice_ids(&self) -> Vec<String> {
        self.notices
            .iter()
            .map(|n| n.listing.notam_id.clone())
            .collect()
    }

    /// Returns whether `fdc_id` (e.g. `"6/3491"`) is present in this catalog.
    #[must_use]
    pub fn has_notice(&self, fdc_id: &str) -> bool {
        self.notices.iter().any(|n| n.listing.notam_id == fdc_id)
    }

    /// Returns raw listing + XML areas JSON string for a given FDC identifier, if cached.
    #[must_use]
    pub fn serialize_notice_entry(&self, fdc_id: &str) -> Option<Vec<u8>> {
        self.notices
            .iter()
            .find(|n| n.listing.notam_id == fdc_id)
            .and_then(|n| serde_json::to_vec(n).ok())
    }

    /// Replaces the catalog from cached serialized notice entries and `checked_at` UTC timestamp.
    pub fn from_cached_entries(checked_at: i64, entries: &[Vec<u8>]) -> Self {
        let mut notices = Vec::with_capacity(entries.len());
        for raw in entries {
            if let Ok(notice) = serde_json::from_slice::<Notice>(raw)
                && notice.listing.valid()
            {
                notices.push(notice);
            }
        }
        Self {
            checked_at,
            notices,
        }
    }

    /// Serializes every cached notice entry as `(fdc_id, json_bytes)` for persistent cache storage.
    #[must_use]
    pub fn export_entries(&self) -> Vec<(String, Vec<u8>)> {
        self.notices
            .iter()
            .filter_map(|n| {
                serde_json::to_vec(n)
                    .ok()
                    .map(|bytes| (n.listing.notam_id.clone(), bytes))
            })
            .collect()
    }
}
