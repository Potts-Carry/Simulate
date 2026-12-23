//! How far up an advisory reaches, in the reference it is published in.
//!
//! Heights in advisories are above mean sea level and flight levels from 18,000 ft, except where
//! the hazard is defined by its height above the ground (NWS Instruction 10-811, sections 4 and
//! 7.1).

use serde::{Deserialize, Serialize};

use super::Hazard;
use crate::assessment::wording::{FIRST_FLIGHT_LEVEL_FT, altitude_msl, feet};

/// Base of an advisory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AdvisoryBase {
    /// The surface, or not published.
    Surface,
    /// The freezing level, which the forecaster puts between these heights in the area.
    #[serde(rename_all = "camelCase")]
    FreezingLevel {
        /// Lowest in feet MSL, zero for the surface.
        lowest_ft: i32,
        /// Highest in feet MSL, when published.
        highest_ft: Option<i32>,
    },
    /// Feet MSL.
    Feet(i32),
}

impl AdvisoryBase {
    /// Height in feet MSL where a model puts the freezing level at `freezing_ft`. Without a model
    /// the lowest published one counts, which can only warn too much.
    pub(super) fn resolved_ft(self, freezing_ft: Option<f64>) -> f64 {
        match self {
            Self::Surface => 0.0,
            Self::Feet(feet) => f64::from(feet),
            Self::FreezingLevel {
                lowest_ft,
                highest_ft,
            } => freezing_ft
                .map_or(f64::from(lowest_ft), |ft| ft.max(f64::from(lowest_ft)))
                .min(highest_ft.map_or(f64::MAX, f64::from)),
        }
    }
}

/// Top of an advisory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AdvisoryTop {
    /// Not published, as for low ceilings and obscured mountains.
    Unpublished,
    /// Feet MSL.
    Feet(i32),
    /// Higher than this in feet MSL, as in "tops above FL450".
    Above(i32),
}

impl AdvisoryTop {
    /// Published height in feet MSL.
    pub(super) const fn feet(self) -> Option<i32> {
        match self {
            Self::Unpublished => None,
            Self::Feet(feet) | Self::Above(feet) => Some(feet),
        }
    }

    /// Orders tops by how far up they may reach.
    pub(super) const fn rank(self) -> (i32, bool) {
        match self {
            Self::Unpublished => (i32::MAX, true),
            Self::Feet(feet) => (feet, false),
            Self::Above(feet) => (feet, true),
        }
    }
}

impl Hazard {
    /// Height above the ground up to which the hazard is defined, zero for one that is at the
    /// surface only, `None` for one with published limits.
    pub(super) const fn layer_ft(self) -> Option<f64> {
        match self {
            Self::LowLevelWindShear => Some(2_000.0),
            Self::StrongSurfaceWind => Some(0.0),
            _ => None,
        }
    }
}

/// `surface to 2,000 ft AGL`, `freezing level to 12,000 ft MSL` or `from the surface, top not
/// published`.
pub(super) fn words(hazard: Hazard, base: AdvisoryBase, floor_ft: f64, top: AdvisoryTop) -> String {
    match hazard.layer_ft() {
        Some(height_ft) if height_ft > 0.0 => {
            return format!("surface to {} AGL", feet(height_ft));
        }
        Some(_) => return "at the surface".to_owned(),
        None => {}
    }
    let named_floor = match base {
        AdvisoryBase::FreezingLevel { .. } => Some("freezing level"),
        _ if floor_ft < 100.0 => Some("surface"),
        _ => None,
    };
    let Some(top_ft) = top.feet().map(f64::from) else {
        let floor =
            named_floor.map_or_else(|| altitude_msl(floor_ft), |name| format!("the {name}"));
        return format!("from {floor}, top not published");
    };
    let floor = named_floor.map_or_else(
        || {
            // One reference is enough for both when both are in feet.
            if top_ft < FIRST_FLIGHT_LEVEL_FT {
                feet(floor_ft)
            } else {
                altitude_msl(floor_ft)
            }
        },
        str::to_owned,
    );
    let above = if matches!(top, AdvisoryTop::Above(_)) {
        "above "
    } else {
        ""
    };
    format!("{floor} to {above}{}", altitude_msl(top_ft))
}
