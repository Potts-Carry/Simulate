//! The 3D view, the airspace sheet and the vertical profile show one airspace at one height.

use flightdeck_ownship::planet::PlanetaryReference;
use flightdeck_ownship::telemetry::{FEET_TO_METRES, OwnshipState};
use world_core::DecimalYear;

use super::super::{AirspacePoint, RouteSample, trace_crossings};
use super::{DecodedAirspaceFeature, b_feat, d_feat, rect_poly};
use crate::airspace::AirspaceCoordinator;

const GROUND_FT: f64 = 200.0;
const LAT_DEG: f64 = 40.78;

/// Class D with a class B shelf over its eastern part, cut the way the airspace pack has it.
fn class_d_under_a_class_b_shelf() -> Vec<DecodedAirspaceFeature> {
    let west = rect_poly(40.7, -74.5, 40.9, -74.35);
    let east = rect_poly(40.7, -74.35, 40.9, -74.3);
    vec![
        d_feat("full", 0, 2_700, false, 2_700, west),
        d_feat("full", 0, 1_800, true, 1_800, east),
        b_feat(
            "full",
            1_800,
            false,
            7_000,
            rect_poly(40.6, -74.35, 40.9, -74.2),
        ),
    ]
}

/// Lowest and highest point of the walls the 3D view draws around a position, by airspace key.
fn drawn_limits_ft(
    features: &[DecodedAirspaceFeature],
    raw_key: &str,
    lon_deg: f64,
) -> Option<(f64, f64)> {
    let point = AirspacePoint::new(LAT_DEG, lon_deg)?;
    let mut view = AirspaceCoordinator::new();
    view.extend_volumes(
        features
            .iter()
            .filter(|feature| feature.raw_airspace_key == raw_key && point.is_inside(feature))
            .map(|feature| feature.volume.clone())
            .collect(),
    )
    .ok()?;
    let ownship = OwnshipState {
        latitude_deg: Some(LAT_DEG),
        longitude_deg: Some(lon_deg),
        gnss_altitude_m: Some(0.0),
        gnss_valid: true,
        ..OwnshipState::default()
    };
    let (volumes, _) = view.snapshot(
        &ownship,
        &PlanetaryReference::earth_wgs84_egm96(),
        GROUND_FT * FEET_TO_METRES,
        DecimalYear(2026.9),
    );
    volumes
        .iter()
        .flat_map(|volume| &volume.wall_positions_enu_m)
        .map(|corner| f64::from(corner[2]) / FEET_TO_METRES)
        .fold(None, |held: Option<(f64, f64)>, height_ft| {
            Some(held.map_or((height_ft, height_ft), |(low, high)| {
                (low.min(height_ft), high.max(height_ft))
            }))
        })
}

#[test]
fn one_airspace_has_one_height_in_every_view() {
    let features = class_d_under_a_class_b_shelf();
    let route: Vec<RouteSample> = (0..=30)
        .map(|step| RouteSample {
            distance_nm: f64::from(step) * 0.5,
            lat_deg: LAT_DEG,
            lon_deg: -74.52 + f64::from(step) * 0.011,
        })
        .collect();
    let sheet = |lat_deg, lon_deg| {
        AirspacePoint::new(lat_deg, lon_deg)
            .map(|point| point.nasr_hits(&features))
            .unwrap_or_default()
    };
    let crossings = trace_crossings(&route, |sample| sheet(sample.lat_deg, sample.lon_deg));
    let shelves: Vec<(&str, f64, f64)> = crossings
        .iter()
        .map(|crossing| {
            (
                crossing.airspace_key.as_str(),
                crossing.floor.msl_ft(GROUND_FT).round(),
                crossing.ceiling.msl_ft(GROUND_FT).round(),
            )
        })
        .collect();
    assert_eq!(
        shelves,
        [
            ("MMU D", 200.0, 2_700.0),
            ("MMU D", 200.0, 1_800.0),
            ("JFK B", 1_800.0, 7_000.0),
        ]
    );
    for (crossing, (key, floor_ft, ceiling_ft)) in crossings.iter().zip(shelves) {
        // A shelf opens the sheet of the same airspace with the same words.
        let on_sheet = sheet(crossing.inside.lat_deg, crossing.inside.lon_deg);
        assert!(
            on_sheet
                .iter()
                .any(|hit| hit.airspace_key == key
                    && hit.altitude_summary == crossing.altitude_summary),
            "{key}: {on_sheet:?}"
        );
        let (low, high) = drawn_limits_ft(&features, key, crossing.inside.lon_deg).unwrap();
        assert!(
            (low - floor_ft).abs() < 1.0 && (high - ceiling_ft).abs() < 1.0,
            "{key} is {floor_ft} to {ceiling_ft} on the profile and {low} to {high} in 3D"
        );
    }
}
