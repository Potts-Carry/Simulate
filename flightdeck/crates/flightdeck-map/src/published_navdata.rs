//! The navigation data that Flightbag publishes: which edition is in force, whether a file is the
//! listed one, and the opened data that route text is read with.
//!
//! Whoever calls this fetches [`INDEX_PATH`] and then the files of a [`PublishedEdition`], and
//! keeps them if it likes. A file can only be opened after its digest was checked.

use flightdeck_ownship::planet::PlanetaryReference;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::cifp::CifpDatabase;
use crate::navdata::{NavdataCycleWindow, NavdataStore};
use crate::rfc3339::parse_rfc3339_unix_s;
use crate::route_reading::RouteSources;

#[cfg(test)]
mod tests;

/// Path of the index below the root of the publisher's site.
pub const INDEX_PATH: &str = "cycles.json";
/// The version of the index that is understood. In another one the same words can mean other things.
const INDEX_VERSION: u32 = 4;

/// Why published navigation data cannot be used.
#[derive(Debug, Error)]
pub enum PublishedNavdataError {
    /// The text is not an index of editions.
    #[error("the list of published navigation data cannot be read")]
    Index(#[source] serde_json::Error),
    /// The index is written in a way that is not understood.
    #[error("the list of published navigation data has version {found}, not {INDEX_VERSION}")]
    IndexVersion {
        /// The version it says it has.
        found: u32,
    },
    /// No edition of the points is in force.
    #[error("no published navigation data is in force now")]
    NotInForce,
    /// A file is not the one that the index lists.
    #[error("{path} is not the published file")]
    NotAsListed {
        /// Path of the file on the publisher's site.
        path: String,
    },
    /// A file is the listed one, but holds something else than it should.
    #[error("{path} does not hold the navigation data of cycle {airac_code}")]
    Contents {
        /// Path of the file on the publisher's site.
        path: String,
        /// The cycle that the index lists it for.
        airac_code: String,
    },
}

/// Read before the rest, because only the version says whether the rest is as expected.
#[derive(Deserialize)]
struct Version {
    schema_version: u32,
}

#[derive(Deserialize)]
struct Index {
    editions: Authorities,
}

/// The authorities that a route needs. The index lists more of them.
#[derive(Deserialize)]
struct Authorities {
    faa_nasr_waypoints: Option<Editions>,
    faa_cifp: Option<Editions>,
}

#[derive(Deserialize)]
struct Editions {
    current: Option<Entry>,
    upcoming: Option<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    effective_date: String,
    airac_code: String,
    effective_from_utc: String,
    effective_until_utc: String,
    size_bytes: u64,
    sha256_hex: String,
    site_path: String,
}

/// A published file of one cycle.
#[derive(Clone, Debug, PartialEq)]
pub struct PublishedFile {
    path: String,
    size_bytes: u64,
    sha256_hex: String,
    cycle: NavdataCycleWindow,
}

/// A file with the size and the digest that the index lists for it.
#[derive(Clone, Debug)]
pub struct CheckedFile {
    path: String,
    cycle: NavdataCycleWindow,
    bytes: Vec<u8>,
}

impl PublishedFile {
    fn listed(entry: Entry) -> Option<Self> {
        let time = |text: &str| parse_rfc3339_unix_s(text).map(|unix_s| unix_s as f64);
        let is_digest = entry.sha256_hex.len() == 64
            && entry
                .sha256_hex
                .bytes()
                .all(|digit| digit.is_ascii_hexdigit());
        (is_digest && is_site_path(&entry.site_path)).then_some(())?;
        Some(Self {
            cycle: NavdataCycleWindow {
                effective_from_utc_s: time(&entry.effective_from_utc)?,
                effective_until_utc_s: time(&entry.effective_until_utc)?,
                airac_code: entry.airac_code,
                effective_date: entry.effective_date,
            },
            path: entry.site_path,
            size_bytes: entry.size_bytes,
            sha256_hex: entry.sha256_hex.to_ascii_lowercase(),
        })
    }

    /// Path and query of the file below the root of the publisher's site.
    ///
    /// A corrected file takes the place of the one before it. The digest in the query keeps every
    /// cache on the way from answering with the file that was there.
    #[must_use]
    pub fn path_and_query(&self) -> String {
        format!("{}?sha256={}", self.path, self.sha256_hex)
    }

    /// Takes the bytes of the file if they are the listed ones.
    ///
    /// # Errors
    ///
    /// [`PublishedNavdataError::NotAsListed`] if the size or the digest is another one.
    pub fn check(&self, bytes: Vec<u8>) -> Result<CheckedFile, PublishedNavdataError> {
        let is_listed = u64::try_from(bytes.len()) == Ok(self.size_bytes)
            && hex(&Sha256::digest(&bytes)) == self.sha256_hex;
        if !is_listed {
            return Err(PublishedNavdataError::NotAsListed {
                path: self.path.clone(),
            });
        }
        Ok(CheckedFile {
            path: self.path.clone(),
            cycle: self.cycle.clone(),
            bytes,
        })
    }
}

impl CheckedFile {
    /// The bytes of the file.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    fn is_not_what_it_should_be(&self) -> PublishedNavdataError {
        PublishedNavdataError::Contents {
            path: self.path.clone(),
            airac_code: self.cycle.airac_code.clone(),
        }
    }
}

/// Whether a path leads to a file below the root of the site, and nowhere else.
fn is_site_path(path: &str) -> bool {
    path.split('/').all(|part| {
        !part.is_empty()
            && !part.starts_with('.')
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
    })
}

fn hex(digest: &[u8]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The files of the cycle that is in force.
#[derive(Clone, Debug, PartialEq)]
pub struct PublishedEdition {
    /// Airports, navaids and fixes.
    pub points: PublishedFile,
    /// Airways and procedures of the same cycle, if they are published.
    pub procedures: Option<PublishedFile>,
}

impl PublishedEdition {
    /// The edition that the index at [`INDEX_PATH`] lists for the time `now_utc_s`. The next one is
    /// listed before it is in force.
    ///
    /// # Errors
    ///
    /// The index cannot be read, or lists no points for that time.
    pub fn in_force(index: &[u8], now_utc_s: f64) -> Result<Self, PublishedNavdataError> {
        let Version { schema_version } =
            serde_json::from_slice(index).map_err(PublishedNavdataError::Index)?;
        if schema_version != INDEX_VERSION {
            return Err(PublishedNavdataError::IndexVersion {
                found: schema_version,
            });
        }
        let Index { editions } =
            serde_json::from_slice(index).map_err(PublishedNavdataError::Index)?;
        let in_force = |editions: Option<Editions>| {
            let Editions { current, upcoming } = editions?;
            let mut files = [current, upcoming].into_iter().flatten();
            files.find_map(|entry| {
                PublishedFile::listed(entry).filter(|file| file.cycle.is_valid_at(now_utc_s))
            })
        };
        let points =
            in_force(editions.faa_nasr_waypoints).ok_or(PublishedNavdataError::NotInForce)?;
        let procedures = in_force(editions.faa_cifp)
            .filter(|file| file.cycle.airac_code == points.cycle.airac_code);
        Ok(Self { points, procedures })
    }
}

/// Opened navigation data of one cycle, to read route text with. The default has none.
#[derive(Clone, Debug, Default)]
pub struct RouteNavdata {
    points: NavdataStore,
    procedures: Option<CifpDatabase>,
    cycle: Option<NavdataCycleWindow>,
}

impl RouteNavdata {
    /// Opens the files of a [`PublishedEdition`].
    ///
    /// # Errors
    ///
    /// [`PublishedNavdataError::Contents`] if a file holds something else.
    pub fn open(
        points: &CheckedFile,
        procedures: Option<CheckedFile>,
    ) -> Result<Self, PublishedNavdataError> {
        let mut store = NavdataStore::default();
        if !store.load_simwpt(&points.bytes, points.cycle.clone()) {
            return Err(points.is_not_what_it_should_be());
        }
        let procedures = procedures
            .map(|file| {
                let error = file.is_not_what_it_should_be();
                CifpDatabase::from_bytes(file.bytes)
                    .filter(|database| database.metadata().airac_code == points.cycle.airac_code)
                    .ok_or(error)
            })
            .transpose()?;
        Ok(Self {
            points: store,
            procedures,
            cycle: Some(points.cycle.clone()),
        })
    }

    /// The cycle that the data is of.
    #[must_use]
    pub const fn cycle(&self) -> Option<&NavdataCycleWindow> {
        self.cycle.as_ref()
    }

    /// Whether there is data, and it is in force at `now_utc_s`.
    #[must_use]
    pub fn is_in_force(&self, now_utc_s: f64) -> bool {
        self.cycle
            .as_ref()
            .is_some_and(|cycle| cycle.is_valid_at(now_utc_s))
    }

    /// Whether airways and procedures are among the data.
    #[must_use]
    pub const fn has_procedures(&self) -> bool {
        self.procedures.is_some()
    }

    /// What route text on Earth is looked up in at `now_utc_s`. Data that is not in force is not
    /// looked at.
    #[must_use]
    pub fn sources(&self, now_utc_s: f64) -> RouteSources<'_> {
        RouteSources {
            navdata: &self.points,
            procedures: self
                .procedures
                .as_ref()
                .filter(|_| self.is_in_force(now_utc_s)),
            planet: PlanetaryReference::earth_wgs84_egm96(),
        }
    }
}
