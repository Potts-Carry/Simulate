//! Airspace over, under and beside the planned path, one entry for each airspace.
//!
//! The limits come from the lookup that answers a touch on the map, where airspace under a class B
//! or C shelf already ends at the shelf (14 CFR 71.9). Nothing here decides which of two
//! overlapping airspaces applies.

use flightdeck_map::airspace::query::{AirspaceCrossing, is_restriction};
use serde::{Deserialize, Serialize};

use crate::corridor::Abeam;
use crate::navlog::TrackPoint;
use crate::profile::{GroundUnder, altitude_at};
use crate::silhouette::{Ground, Outline, Silhouette, Slab, Stop, outlines};

/// Airspace found along each lane of a corridor.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CorridorAirspace {
    /// False when no airspace data is installed.
    pub is_charted: bool,
    /// Offset of each lane from the path in nautical miles, with what it crosses.
    pub lanes: Vec<(f64, Vec<AirspaceCrossing>)>,
}

/// Airspace along a path, and whether there was anything to look it up in.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AirspaceAlong {
    /// False when no airspace data is installed. Then an empty list says nothing.
    pub airspace_charted: bool,
    /// Airspace and flight restrictions in the order they are met.
    pub airspaces: Vec<AirspaceArea>,
}

/// One airspace with all its sectors.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AirspaceArea {
    /// Stable airspace key.
    pub airspace_key: String,
    /// Display name without a sector.
    pub name: String,
    /// Single-token class such as `B`, `D`, `R` or `MOA`.
    pub class_code: String,
    /// Subtype, or for a temporary restriction whether it is in effect.
    pub local_type: String,
    /// Times of use, when published.
    pub hours: String,
    /// Controlling agency, when published.
    pub agency: String,
    /// Distance from departure where it begins, on the path when the path crosses it.
    pub start_nm: f64,
    /// Distance from departure where it ends.
    pub end_nm: f64,
    /// Where it lies when the path does not cross its boundary.
    pub abeam: Option<Abeam>,
    /// The stretch the planned path is inside it, also in altitude.
    pub entered: Option<Entered>,
    /// Feet between the path and the airspace it passes over (positive) or under (negative).
    pub passes_by_ft: Option<f64>,
    /// Sectors in the order they are met, on the path or where it comes closest.
    pub shelves: Vec<AirspaceShelf>,
    /// Its shape.
    pub shape: Silhouette,
}

/// One sector with its own limits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AirspaceShelf {
    /// Distance from departure at entry in nautical miles.
    pub start_nm: f64,
    /// Distance from departure at exit in nautical miles.
    pub end_nm: f64,
    /// Published vertical limits in words.
    pub altitude_summary: String,
    /// Latitude of a position inside, where an inspection finds the same sector.
    pub latitude_deg: f64,
    /// Longitude of that position.
    pub longitude_deg: f64,
    /// Its part of the shape.
    pub shape: Vec<Outline>,
}

/// A stretch of the path inside an airspace.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entered {
    /// Distance from departure at entry in nautical miles.
    pub start_nm: f64,
    /// Distance from departure at exit in nautical miles.
    pub end_nm: f64,
    /// Planned altitude at entry in feet.
    pub altitude_ft: f64,
}

impl AirspaceArea {
    /// True for areas that must be stayed out of.
    #[must_use]
    pub fn is_restriction(&self) -> bool {
        is_restriction(&self.class_code)
    }
}

/// Gathers what the lanes found into one entry for each airspace.
#[must_use]
pub fn airspace_along(
    track: &[TrackPoint],
    found: &CorridorAirspace,
    ground: &Ground<'_>,
) -> AirspaceAlong {
    let mut groups: Vec<Vec<(f64, &AirspaceCrossing)>> = Vec::new();
    for (offset_nm, crossing) in found
        .lanes
        .iter()
        .flat_map(|(offset_nm, crossings)| crossings.iter().map(|c| (*offset_nm, c)))
    {
        let group = groups.iter_mut().find(|group| {
            group.first().is_some_and(|(_, first)| {
                first.airspace_key == crossing.airspace_key
                    && first.class_code == crossing.class_code
            })
        });
        match group {
            Some(group) => group.push((offset_nm, crossing)),
            None => groups.push(vec![(offset_nm, crossing)]),
        }
    }
    let mut airspaces: Vec<AirspaceArea> = groups
        .iter()
        .filter_map(|group| area(track, group, ground))
        .collect();
    airspaces.sort_by(|a, b| a.start_nm.total_cmp(&b.start_nm));
    AirspaceAlong {
        airspace_charted: found.is_charted,
        airspaces,
    }
}

fn area(
    track: &[TrackPoint],
    group: &[(f64, &AirspaceCrossing)],
    ground: &Ground<'_>,
) -> Option<AirspaceArea> {
    let nearest = group
        .iter()
        .map(|(offset_nm, _)| *offset_nm)
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))?;
    let abeam = Abeam::from_offset(nearest);
    let mut closest: Vec<&AirspaceCrossing> = group
        .iter()
        .filter(|(offset_nm, _)| *offset_nm == nearest)
        .map(|(_, crossing)| *crossing)
        .collect();
    closest.sort_by(|a, b| a.start_nm.total_cmp(&b.start_nm));
    let first = closest.first()?;
    let slabs: Vec<(f64, Slab)> = group
        .iter()
        .map(|(offset_nm, crossing)| (*offset_nm, slab(*offset_nm, crossing, ground)))
        .collect();
    let (entered, passes_by_ft) = if abeam.is_none() {
        meeting(track, &closest, ground)
    } else {
        (None, None)
    };
    Some(AirspaceArea {
        airspace_key: first.airspace_key.clone(),
        name: without_sector(&first.name).to_owned(),
        class_code: first.class_code.clone(),
        local_type: first.local_type.clone(),
        hours: first.hours.clone(),
        agency: first.agency.clone(),
        start_nm: first.start_nm,
        end_nm: closest.iter().map(|c| c.end_nm).fold(0.0, f64::max),
        abeam,
        entered,
        passes_by_ft,
        shelves: closest
            .iter()
            .map(|crossing| AirspaceShelf {
                start_nm: crossing.start_nm,
                end_nm: crossing.end_nm,
                altitude_summary: crossing.altitude_summary.clone(),
                latitude_deg: crossing.inside.lat_deg,
                longitude_deg: crossing.inside.lon_deg,
                shape: outlines(&[slab(nearest, crossing, ground)]),
            })
            .collect(),
        shape: Silhouette::new(&slabs),
    })
}

/// Limits of a crossing at every stop of the ground below it.
fn slab(offset_nm: f64, crossing: &AirspaceCrossing, ground: &Ground<'_>) -> Slab {
    // The ground beside the path is only known as the highest of the corridor. That can draw a
    // ceiling too high, never too low.
    let under_ceiling = if offset_nm == 0.0 {
        GroundUnder::Path
    } else {
        GroundUnder::Corridor
    };
    let stops = ground
        .stops(crossing.start_nm, crossing.end_nm)
        .map(|distance_nm| Stop {
            distance_nm,
            floor_ft: crossing
                .floor
                .msl_ft(ground.elevation_ft(distance_nm, GroundUnder::Path)),
            ceiling_ft: crossing
                .ceiling
                .msl_ft(ground.elevation_ft(distance_nm, under_ceiling)),
        });
    Slab::above_ground(stops, ground)
}

/// Where the path is inside the sectors it crosses, or else how far over or under them it stays.
fn meeting(
    track: &[TrackPoint],
    crossed: &[&AirspaceCrossing],
    ground: &Ground<'_>,
) -> (Option<Entered>, Option<f64>) {
    let mut entered: Option<Entered> = None;
    let mut passes_by_ft: Option<f64> = None;
    for crossing in crossed {
        let between = track
            .iter()
            .map(|point| point.distance_nm)
            .filter(|nm| (crossing.start_nm..=crossing.end_nm).contains(nm));
        let stops = std::iter::once(crossing.start_nm)
            .chain(between)
            .chain(std::iter::once(crossing.end_nm));
        for distance_nm in stops {
            let Some(altitude_ft) = altitude_at(track, distance_nm) else {
                continue;
            };
            // A floor above ground is compared as if the ground were at sea level, and a ceiling
            // above ground as if it were as high as the highest nearby. Both can only report an
            // airspace too many.
            let under_ft = crossing.floor.msl_ft(altitude_ft.min(0.0)) - altitude_ft;
            let elevation_ft = ground.elevation_ft(distance_nm, GroundUnder::Path);
            let over_ft = altitude_ft - crossing.ceiling.msl_ft(elevation_ft);
            if under_ft > 0.0 || over_ft > 0.0 {
                let gap = if over_ft > 0.0 { over_ft } else { -under_ft };
                if passes_by_ft.is_none_or(|least| gap.abs() < least.abs()) {
                    passes_by_ft = Some(gap);
                }
                continue;
            }
            let stretch = entered.get_or_insert(Entered {
                start_nm: distance_nm,
                end_nm: distance_nm,
                altitude_ft,
            });
            stretch.end_nm = distance_nm;
        }
    }
    (entered, passes_by_ft.filter(|_| entered.is_none()))
}

/// Drops the sector from a name such as `LOS ANGELES CLASS B AREA A`.
fn without_sector(name: &str) -> &str {
    name.split_once(" AREA ").map_or(name, |(base, _)| base)
}

#[cfg(test)]
mod tests;
