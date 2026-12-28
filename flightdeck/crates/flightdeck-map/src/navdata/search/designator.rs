//! Tells whether a published name exists, whatever it names.

use crate::navdata::NavdataStore;
use crate::navdata::simwpt::{NavPointKind, NavPointRecord, SimWptIndex};

use super::route_point::has_designator;

/// Records whose identifiers start with one name.
const MAX_NAMESAKES: usize = 200;

impl NavdataStore {
    /// Whether an airport, a navaid or a fix has this designator. Airports are known without
    /// navigation data, and all over the world.
    #[must_use]
    pub fn has_designator(&self, name: &str, now_utc_s: f64) -> bool {
        self.namesakes(name, now_utc_s).next().is_some()
            || flightbag_airports::builtin()
                .by_code(name)
                .is_some_and(|(_, record)| has_designator(record, name))
    }

    /// Whether the navigation data itself has this airport, and so the navaids and fixes of its
    /// country.
    #[must_use]
    pub fn publishes_airport(&self, designator: &str, now_utc_s: f64) -> bool {
        self.namesakes(designator, now_utc_s).any(|record| {
            matches!(
                record.kind,
                NavPointKind::Airport | NavPointKind::Heliport | NavPointKind::SeaplaneBase
            )
        })
    }

    fn namesakes<'a>(
        &'a self,
        name: &'a str,
        now_utc_s: f64,
    ) -> impl Iterator<Item = &'a NavPointRecord> {
        let index: Option<&SimWptIndex> = self
            .index
            .as_deref()
            .filter(|_| self.is_valid_at(now_utc_s));
        index
            .map_or_else(Vec::new, |index| index.search_prefix(name, MAX_NAMESAKES))
            .into_iter()
            .filter(move |record| record.ident.eq_ignore_ascii_case(name))
    }
}
