//! Area advisories decoded elsewhere, taken into the weather store.

use airmass_awc::{AwcAirmet, AwcHazardType, AwcSigmet};

use super::{AirmassCoordinator, SOURCE_AWC_ID};
use flightdeck_ownship::error::FlightDeckError;

/// Kind of an area advisory, which decides how strongly the map draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AreaAdvisoryKind {
    /// Convective SIGMET.
    ConvectiveSigmet,
    /// Any other SIGMET.
    Sigmet,
    /// G-AIRMET snapshot.
    GAirmet,
}

/// One advisory area.
#[derive(Clone, Debug, PartialEq)]
pub struct AreaAdvisory {
    /// Name unique among advisories of its kind; the map writes it after the kind.
    pub id: String,
    /// Kind.
    pub kind: AreaAdvisoryKind,
    /// Start of validity in Unix seconds.
    pub from_unix: i64,
    /// End of validity in Unix seconds.
    pub to_unix: i64,
    /// Base in feet MSL.
    pub base_ft: i32,
    /// Top in feet MSL. Without one the advisory concerns every altitude.
    pub top_ft: Option<i32>,
    /// Outline as latitude and longitude in degrees.
    pub outline: Vec<(f64, f64)>,
}

impl AirmassCoordinator {
    /// Takes in advisories received from the internet and returns how many the store accepted.
    ///
    /// # Errors
    ///
    /// Returns [`FlightDeckError`] when the store refuses the batch.
    pub fn ingest_advisories(
        &mut self,
        advisories: Vec<AreaAdvisory>,
        now_utc_s: i64,
        now_ms: u64,
    ) -> Result<u32, FlightDeckError> {
        let (airmets, sigmets): (Vec<_>, Vec<_>) = advisories
            .into_iter()
            .partition(|advisory| advisory.kind == AreaAdvisoryKind::GAirmet);
        let sigmets: Vec<AwcSigmet> = sigmets.into_iter().map(sigmet_row).collect();
        let airmets: Vec<AwcAirmet> = airmets.into_iter().map(airmet_row).collect();
        let accepted = self.ingest_sigmets(&sigmets, SOURCE_AWC_ID, now_utc_s, now_ms)?;
        Ok(accepted.saturating_add(self.ingest_airmets(
            &airmets,
            SOURCE_AWC_ID,
            now_utc_s,
            now_ms,
        )?))
    }
}

/// A top below the base is how a row says that the altitudes are not known.
fn top_or_unknown(advisory: &AreaAdvisory) -> i32 {
    advisory.top_ft.unwrap_or(-1)
}

fn sigmet_row(advisory: AreaAdvisory) -> AwcSigmet {
    AwcSigmet {
        top_ft: top_or_unknown(&advisory),
        id: advisory.id,
        // The store keeps only whether a SIGMET is convective.
        hazard: if advisory.kind == AreaAdvisoryKind::ConvectiveSigmet {
            AwcHazardType::Convection
        } else {
            AwcHazardType::Turbulence
        },
        valid_from: advisory.from_unix,
        valid_to: advisory.to_unix,
        base_ft: advisory.base_ft,
        severity: String::new(),
        polygon: advisory.outline,
        movement_dir_kt: None,
    }
}

fn airmet_row(advisory: AreaAdvisory) -> AwcAirmet {
    AwcAirmet {
        top_ft: top_or_unknown(&advisory),
        tag: advisory.id,
        hazard: AwcHazardType::Turbulence,
        valid_time: advisory.from_unix,
        duration_s: advisory.to_unix.saturating_sub(advisory.from_unix),
        base_ft: advisory.base_ft,
        freezing_level_ft: None,
        polygon: advisory.outline,
    }
}
