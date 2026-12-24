//! SIGMETs and G-AIRMETs for the map, read by the same parser the flight plan uses.

use std::collections::BTreeMap;

use super::FlightDeckSession;
use flightdeck_link::airmass::{AreaAdvisory, AreaAdvisoryKind};
use flightdeck_ownship::error::FlightDeckError;
use flightdeck_planning::advisories::{
    Advisory, AdvisoryBase, AdvisoryTop, Hazard, parse_gairmets, parse_sigmets,
};
use flightdeck_planning::error::TerminalError;

impl FlightDeckSession {
    /// Takes in an AWC `airsigmet` response.
    pub(super) fn ingest_sigmets_json(
        &mut self,
        bytes: &[u8],
        now_utc_s: i64,
        now_ms: u64,
    ) -> Result<u32, FlightDeckError> {
        let current = parse_sigmets(bytes)
            .map_err(|error| unreadable("SIGMET", &error))?
            .into_iter()
            .filter(|advisory| advisory.to_unix > now_utc_s)
            .map(area_advisory)
            .collect();
        self.airmass.ingest_advisories(current, now_utc_s, now_ms)
    }

    /// Takes in the snapshot of an AWC `gairmet` response that is valid now.
    pub(super) fn ingest_gairmets_json(
        &mut self,
        bytes: &[u8],
        now_utc_s: i64,
        now_ms: u64,
    ) -> Result<u32, FlightDeckError> {
        let mut current: Vec<AreaAdvisory> = parse_gairmets(bytes)
            .map_err(|error| unreadable("G-AIRMET", &error))?
            .advisories
            .into_iter()
            .filter(|advisory| (advisory.from_unix..advisory.to_unix).contains(&now_utc_s))
            .map(area_advisory)
            .collect();
        number_repeated_ids(&mut current);
        self.airmass.ingest_advisories(current, now_utc_s, now_ms)
    }
}

/// One snapshot can hold several areas of the same hazard and tag, such as high and low
/// turbulence. The store keeps one advisory for each id, so the later ones get a number.
fn number_repeated_ids(advisories: &mut [AreaAdvisory]) {
    let mut seen: BTreeMap<String, u32> = BTreeMap::new();
    for advisory in advisories {
        let count = seen.entry(advisory.id.clone()).or_default();
        *count = count.saturating_add(1);
        if *count > 1 {
            advisory.id = format!("{} ({count})", advisory.id);
        }
    }
}

fn unreadable(product: &str, error: &TerminalError) -> FlightDeckError {
    FlightDeckError::Airmass {
        reason: format!("AWC {product} JSON: {error}"),
    }
}

fn area_advisory(advisory: Advisory) -> AreaAdvisory {
    let number = advisory.name.rsplit(' ').next().unwrap_or_default();
    let (kind, id) = match (advisory.is_sigmet, advisory.hazard) {
        (true, Hazard::Convection) => (AreaAdvisoryKind::ConvectiveSigmet, number.to_owned()),
        (true, _) => (AreaAdvisoryKind::Sigmet, number.to_owned()),
        // Tags start over for each product, so the hazard keeps them apart, and it is what the
        // pilot looks for on the map.
        (false, hazard) => (
            AreaAdvisoryKind::GAirmet,
            format!("{} {number}", hazard.label()),
        ),
    };
    AreaAdvisory {
        id,
        kind,
        from_unix: advisory.from_unix,
        to_unix: advisory.to_unix,
        base_ft: match advisory.base {
            AdvisoryBase::Feet(feet) => feet,
            // Where in its published range the freezing level is is not known here; the lowest can
            // only warn too much.
            AdvisoryBase::FreezingLevel { lowest_ft, .. } => lowest_ft,
            AdvisoryBase::Surface => 0,
        },
        top_ft: match advisory.top {
            AdvisoryTop::Feet(feet) => Some(feet),
            AdvisoryTop::Above(_) | AdvisoryTop::Unpublished => None,
        },
        outline: advisory.outline,
    }
}
