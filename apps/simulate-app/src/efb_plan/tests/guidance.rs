//! GPS NAV CDI and Direct-To scale tests for `EfbWorkspace`.

use super::{seeded_catalog_and_surface, unreachable_in_test};
use crate::efb_plan::EfbWorkspace;
use crate::efb_plan::navlog::{active_leg_summary, sequence_progress};
use crate::flight::Flight;
use flightdeck_ownship::RouteWaypoint;
use sim_geo::ecef_to_geodetic;
use sim_indicate::{NavFromTo, NavScale};

#[test]
fn single_waypoint_panel_direct_to_guides_and_completes() {
    let (catalog, surface) = seeded_catalog_and_surface();
    let mut flight =
        Flight::with_surface(surface).unwrap_or_else(|e| unreachable_in_test(&e.to_string()));
    flight
        .spawn_delaware()
        .unwrap_or_else(|e| unreachable_in_test(&e.to_string()));

    let start_geo = ecef_to_geodetic(flight.estimated_vehicle_state().position_ecef);
    let (t_lat, t_lon) = (start_geo.lat_deg(), start_geo.lon_deg() + 0.02);
    let mut ws = EfbWorkspace::default();
    let route = vec![RouteWaypoint {
        ident: "N51".to_owned(),
        latitude_deg: t_lat,
        longitude_deg: t_lon,
        has_coords: true,
        altitude_constraint: None,
    }];
    assert!(ws.apply_panel_route(&route, &catalog, true));
    assert_eq!(ws.export_panel_route().0.waypoints.len(), 1);
    assert!(
        active_leg_summary(
            &ws.tokens,
            ws.progress,
            [start_geo.lat_deg(), start_geo.lon_deg()],
            105.0
        )
        .is_some()
    );

    let est = flight.estimated_vehicle_state();
    let art = flight.articulation();
    assert!(
        ws.autopilot
            .step(&est, &art, &ws.tokens, ws.progress, None, -32.0, 1.0 / 60.0)
            .is_some()
    );
    assert!(sequence_progress(&ws.tokens, ws.progress, [t_lat, t_lon]).complete);
}

#[test]
fn gps_nav_guidance_tracks_leg_dtk_cdi_scales_and_direct_to() {
    let (catalog, _) = seeded_catalog_and_surface();
    let mut ws = EfbWorkspace::default();
    assert!(
        ws.active_gps_nav_guidance([40.0, -74.0], 1_000.0, None)
            .is_none()
    );

    // Multi-leg route: KDOV -> KEWR, aircraft 1.0 NM right of track close to dest (<30 NM -> TERM).
    let pos = |code: &str| -> (f64, f64) {
        let a = catalog
            .aerodromes
            .iter()
            .find(|e| e.code == code)
            .expect(code);
        (a.lat_deg.expect("lat"), a.lon_deg.expect("lon"))
    };
    let ((kdov_lat, kdov_lon), (kewr_lat, kewr_lon)) = (pos("KDOV"), pos("KEWR"));
    let route = vec![
        RouteWaypoint {
            ident: "KDOV".to_owned(),
            latitude_deg: kdov_lat,
            longitude_deg: kdov_lon,
            has_coords: true,
            altitude_constraint: None,
        },
        RouteWaypoint {
            ident: "KEWR".to_owned(),
            latitude_deg: kewr_lat,
            longitude_deg: kewr_lon,
            has_coords: true,
            altitude_constraint: None,
        },
    ];
    assert!(ws.apply_panel_route(&route, &catalog, true));
    let nav = ws
        .active_gps_nav_guidance([kewr_lat - 0.10, kewr_lon + 0.02], 1_200.0, None)
        .expect("multi-leg GPS guidance");
    assert_eq!(nav.to_ident.as_str(), "KEWR");
    assert_eq!(nav.from_ident.as_str(), "KDOV");
    assert_eq!(nav.fromto, NavFromTo::To);
    assert_eq!(nav.scale, NavScale::Terminal);
    assert!(nav.cross_track_m > 500.0);

    // Direct-To 1 waypoint clears from_ident and centers CDI.
    let single = vec![route[1].clone()];
    assert!(ws.apply_panel_route(&single, &catalog, true));
    let dto = ws
        .active_gps_nav_guidance([kewr_lat - 0.80, kewr_lon], 1_500.0, None)
        .expect("direct-to GPS guidance");
    assert_eq!(dto.to_ident.as_str(), "KEWR");
    assert!(dto.from_ident.is_empty());
    assert_eq!(dto.cross_track_m, 0.0);
    assert_eq!(dto.scale, NavScale::Enroute);
}

#[test]
fn the_active_leg_is_measured_on_the_great_circle() {
    let (catalog, _) = seeded_catalog_and_surface();
    let point = |ident: &str, latitude_deg: f64, longitude_deg: f64| RouteWaypoint {
        ident: ident.to_owned(),
        latitude_deg,
        longitude_deg,
        has_coords: true,
        altitude_constraint: None,
    };
    let mut ws = EfbWorkspace::default();
    // East along the equator, where a degree is 60.04 NM.
    let route = [
        point("AAA", 0.0, 0.0),
        point("BBB", 0.0, 10.0),
        point("CCC", 0.0, 12.0),
    ];
    assert!(ws.apply_panel_route(&route, &catalog, true));
    let to_second = active_leg_summary(&ws.tokens, ws.progress, [-0.1, 4.0], 120.0)
        .unwrap_or_else(|| unreachable_in_test("no leg"));
    assert!(
        (to_second.cross_track_m - 11_119.5).abs() < 2.0,
        "south is right of an east course"
    );
    assert!((to_second.distance_nm - 360.3).abs() < 0.1);
    assert!((to_second.bearing_deg - 89.0).abs() < 0.1);
    assert!((to_second.remaining_nm - 480.4).abs() < 0.1);

    let before_start = sequence_progress(&ws.tokens, ws.progress, [0.0, -9.0]);
    assert_eq!(before_start.to_fix, ws.progress.to_fix);
    let past_second = sequence_progress(&ws.tokens, ws.progress, [0.2, 10.1]);
    assert_eq!(past_second.to_fix, ws.progress.to_fix.map(|fix| fix + 1));
}
