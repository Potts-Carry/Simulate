//! Airspace epoch constant and geodesic polygon geometry helpers.

use core::f64::consts::TAU;
use flightbag_core::AirspacePolygon;
use flightdeck_ownship::error::FlightDeckError;
use world_core::{DecimalYear, GeodeticPosition, LocalTangentPlane, Ned};

/// Default evaluation epoch (`2026.86`, matching the `2026-10-29` AIRAC cycle and WMM2025 window).
pub const DEFAULT_EPOCH: DecimalYear = DecimalYear(2026.86);

/// Approximates a geodesic circle on WGS-84 as an `n`-gon [`AirspacePolygon`].
///
/// # Errors
///
/// Returns [`FlightDeckError::Airspace`] if tangent-plane projection fails.
pub fn circle_polygon(
    center: GeodeticPosition,
    radius_m: f64,
    segments: usize,
) -> Result<AirspacePolygon, FlightDeckError> {
    let exterior = circle_ring(center, radius_m, segments, false)?;
    Ok(AirspacePolygon {
        exterior,
        interiors: Vec::new(),
    })
}

fn circle_ring(
    center: GeodeticPosition,
    radius_m: f64,
    segments: usize,
    clockwise: bool,
) -> Result<Vec<GeodeticPosition>, FlightDeckError> {
    let count = segments.max(8);
    let plane = LocalTangentPlane::new(center).map_err(|e| FlightDeckError::Airspace {
        reason: format!("LTP error: {e:?}"),
    })?;
    let mut ring = Vec::with_capacity(count);
    for idx in 0..count {
        let frac = idx as f64 / count as f64;
        let angle = if clockwise { frac * TAU } else { -frac * TAU };
        let north_m = radius_m * libm::cos(angle);
        let east_m = radius_m * libm::sin(angle);
        ring.push(plane.to_geodetic(Ned {
            north_m,
            east_m,
            down_m: 0.0,
        }));
    }
    Ok(ring)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flightbag_core::{
        AirspaceClassification, AirspaceVolume, ControlledAirspaceClass, ControlledLocalType,
        SuaKind as StaticSuaKind, VerticalLimit,
    };

    #[test]
    fn realistic_nj_fixture_volumes_validate() {
        let kewr = GeodeticPosition::wgs84(40.6895, -74.1745, 0.0);
        let warren_grove_r5002 = GeodeticPosition::wgs84(39.7083, -74.3750, 0.0);
        let vols = vec![
            AirspaceVolume {
                airspace_key: "KEWR-B-SFC".to_owned(),
                ident: "EWR".to_owned(),
                name: "NEWARK CLASS B CORE".to_owned(),
                sector: Some("SFC-70".to_owned()),
                classification: AirspaceClassification::Controlled {
                    class: ControlledAirspaceClass::ClassB,
                    local_type: ControlledLocalType::ClassB,
                },
                lower: VerticalLimit::SURFACE,
                upper: VerticalLimit::msl_ft(7_000),
                hours_of_use: Some("CONT".to_owned()),
                controlling_agency: Some("NEW YORK TRACON".to_owned()),
                polygons: vec![circle_polygon(kewr, 11_112.0, 28).expect("kewr circle")],
            },
            AirspaceVolume {
                airspace_key: "R-5002".to_owned(),
                ident: "R-5002".to_owned(),
                name: "R-5002 WARREN GROVE".to_owned(),
                sector: None,
                classification: AirspaceClassification::SpecialUse(StaticSuaKind::Restricted),
                lower: VerticalLimit::msl_ft(500),
                upper: VerticalLimit::msl_ft(5_000),
                hours_of_use: Some("BY NOTAM".to_owned()),
                controlling_agency: Some("MCGUIRE APP".to_owned()),
                polygons: vec![
                    circle_polygon(warren_grove_r5002, 5_556.0, 20).expect("r5002 circle"),
                ],
            },
        ];
        for v in vols {
            assert!(v.validate().is_ok());
        }
    }
}
