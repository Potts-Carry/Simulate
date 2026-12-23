use super::*;
use crate::navlog::FlightPhase;
use crate::profile::TerrainSample;
use flightdeck_map::airspace::ChartedLimit;
use flightdeck_map::airspace::query::RouteSample;

const SEA: Ground<'static> = Ground::new(&[], 0.0);

/// 40 NM at one altitude.
fn track(altitude_ft: f64) -> Vec<TrackPoint> {
    (0..=40)
        .map(|nm| TrackPoint {
            distance_nm: f64::from(nm),
            latitude_deg: 40.6,
            longitude_deg: -74.7 + f64::from(nm) / 45.6,
            altitude_ft,
            course_true_deg: 90.0,
            at_unix: 0,
            phase: FlightPhase::Cruise,
        })
        .collect()
}

fn crossing(
    (key, name, class_code): (&str, &str, &str),
    floor: (&str, i32),
    ceiling: (&str, i32),
    (start_nm, end_nm): (f64, f64),
) -> AirspaceCrossing {
    AirspaceCrossing {
        airspace_key: key.to_owned(),
        name: name.to_owned(),
        class_code: class_code.to_owned(),
        local_type: String::new(),
        hours: String::new(),
        altitude_summary: format!("{floor:?} to {ceiling:?}"),
        floor: ChartedLimit::new(floor.0, floor.1),
        ceiling: ChartedLimit::new(ceiling.0, ceiling.1),
        agency: String::new(),
        start_nm,
        end_nm,
        inside: RouteSample {
            distance_nm: f64::midpoint(start_nm, end_nm),
            lat_deg: 40.6,
            lon_deg: -74.0,
        },
    }
}

const NEW_YORK: (&str, &str, &str) = ("JFK B", "NEW YORK CLASS B", "B");
const TETERBORO: (&str, &str, &str) = ("TEB D", "TETERBORO CLASS D", "D");
const P_75: (&str, &str, &str) = ("P-75", "P-75 NEW YORK, NY", "P");

fn new_york_shelves() -> Vec<AirspaceCrossing> {
    [(3_000, (10.0, 18.0)), (1_800, (18.0, 25.0))]
        .map(|(floor, nm)| crossing(NEW_YORK, ("msl", floor), ("msl", 7_000), nm))
        .into_iter()
        .chain([crossing(NEW_YORK, ("sfc", 0), ("msl", 7_000), (25.0, 40.0))])
        .collect()
}

fn found(lanes: Vec<(f64, Vec<AirspaceCrossing>)>) -> CorridorAirspace {
    CorridorAirspace {
        is_charted: true,
        lanes,
    }
}

fn along(altitude_ft: f64, lanes: Vec<(f64, Vec<AirspaceCrossing>)>) -> Vec<AirspaceArea> {
    airspace_along(&track(altitude_ft), &found(lanes), &SEA).airspaces
}

#[test]
fn shelves_of_one_airspace_are_one_entry_with_one_outline() {
    let areas = along(2_500.0, vec![(0.0, new_york_shelves())]);
    assert_eq!(areas.len(), 1);
    let area = &areas[0];
    assert_eq!((area.start_nm, area.end_nm), (10.0, 40.0));
    assert_eq!(area.shelves.len(), 3);
    assert_eq!(area.shape.on_path.len(), 1);
    assert!(area.shape.in_corridor.is_empty());
    // At 2,500 ft the path is under the first shelf and inside the second.
    let entered = area.entered.unwrap();
    assert_eq!((entered.start_nm, entered.end_nm), (18.0, 40.0));
}

#[test]
fn sectors_with_their_own_names_are_still_one_airspace() {
    let sector = |name, nm| crossing(("LAX B", name, "B"), ("msl", 2_000), ("msl", 10_000), nm);
    let areas = along(
        5_000.0,
        vec![(
            0.0,
            vec![
                sector("LOS ANGELES CLASS B AREA A", (5.0, 9.0)),
                sector("LOS ANGELES CLASS B AREA E", (9.0, 15.0)),
            ],
        )],
    );
    assert_eq!(areas.len(), 1);
    assert_eq!(areas[0].name, "LOS ANGELES CLASS B");
}

#[test]
fn overlapping_airspaces_keep_their_own_shapes() {
    // The lookup has already ended the class D at the class B shelf over it.
    let mut path = new_york_shelves();
    path.push(crossing(
        TETERBORO,
        ("sfc", 0),
        ("msl", 1_800),
        (19.0, 23.0),
    ));
    let areas = along(1_500.0, vec![(0.0, path)]);
    let names: Vec<&str> = areas.iter().map(|area| area.class_code.as_str()).collect();
    assert_eq!(names, ["B", "D"]);
    let delta = &areas[1].shape.on_path[0];
    let bravo = &areas[0].shape.on_path[0];
    assert_eq!(delta.ceiling[0].altitude_ft.round(), 1_800.0);
    assert!(
        bravo
            .floor
            .iter()
            .any(|point| point.altitude_ft.round() == 1_800.0)
    );
    assert!(areas[1].entered.is_some());
}

#[test]
fn what_is_only_beside_the_path_is_not_entered() {
    let delta = crossing(TETERBORO, ("sfc", 0), ("msl", 2_500), (19.0, 23.0));
    let nearer = crossing(TETERBORO, ("sfc", 0), ("msl", 2_500), (20.0, 22.0));
    let areas = along(
        1_500.0,
        vec![(0.0, vec![]), (-2.0, vec![nearer]), (-2.5, vec![delta])],
    );
    assert_eq!(areas.len(), 1);
    assert_eq!(areas[0].abeam, Abeam::from_offset(-2.0));
    assert_eq!(areas[0].entered, None);
    assert_eq!((areas[0].start_nm, areas[0].end_nm), (20.0, 22.0));
    assert!(areas[0].shape.on_path.is_empty());
    assert_eq!(areas[0].shape.in_corridor.len(), 1);
}

#[test]
fn a_lower_floor_beside_the_path_widens_only_the_corridor_shape() {
    let beside = crossing(NEW_YORK, ("sfc", 0), ("msl", 7_000), (20.0, 40.0));
    let areas = along(
        2_500.0,
        vec![(0.0, new_york_shelves()), (3.0, vec![beside])],
    );
    assert_eq!(areas[0].abeam, None);
    let floor_at_20 = |outline: &Outline| {
        outline
            .floor
            .iter()
            .filter(|point| point.distance_nm <= 20.0)
            .map(|point| point.altitude_ft)
            .fold(f64::MAX, f64::min)
    };
    assert_eq!(floor_at_20(&areas[0].shape.on_path[0]).round(), 1_800.0);
    assert_eq!(floor_at_20(&areas[0].shape.in_corridor[0]).round(), 0.0);
}

#[test]
fn a_ceiling_above_ground_is_measured_from_the_ground() {
    let terrain: Vec<TerrainSample> = (0..=40)
        .map(|nm| TerrainSample {
            distance_nm: f64::from(nm),
            elevation_ft: 1_600.0,
            corridor_ft: 1_600.0,
        })
        .collect();
    let ground = Ground::new(&terrain, 0.0);
    let p_75 = crossing(P_75, ("sfc", 0), ("agl", 1_000), (35.0, 37.0));
    let lookup = found(vec![(0.0, vec![p_75])]);
    // 2,500 ft MSL is 900 ft above this ground, and so inside.
    let low = airspace_along(&track(2_500.0), &lookup, &ground).airspaces;
    assert!(low[0].entered.is_some(), "{low:?}");
    let high = airspace_along(&track(4_500.0), &lookup, &ground).airspaces;
    assert_eq!(high[0].entered, None);
    assert_eq!(high[0].passes_by_ft.map(f64::round), Some(1_900.0));
    let shape = &high[0].shape.on_path[0];
    assert_eq!(shape.floor[0].altitude_ft.round(), 1_600.0);
    assert_eq!(shape.ceiling[0].altitude_ft.round(), 2_600.0);
}

#[test]
fn take_off_from_inside_a_surface_area_counts_as_entered() {
    // The highest ground near the runway is above the runway.
    let terrain = [0.0, 40.0].map(|distance_nm| TerrainSample {
        distance_nm,
        elevation_ft: 300.0,
        corridor_ft: 600.0,
    });
    let ground = Ground::new(&terrain, 0.0);
    let core = crossing(NEW_YORK, ("sfc", 0), ("msl", 7_000), (0.0, 8.0));
    let areas = airspace_along(&track(20.0), &found(vec![(0.0, vec![core])]), &ground);
    let entered = areas.airspaces[0].entered.unwrap();
    assert_eq!((entered.start_nm, entered.altitude_ft), (0.0, 20.0));
}
