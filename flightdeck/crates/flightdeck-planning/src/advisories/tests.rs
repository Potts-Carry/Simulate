use super::*;
use crate::corridor::{Abeam, lanes};
use crate::navlog::FlightPhase;
use crate::profile::TerrainSample;
use crate::silhouette::{Ground, Silhouette};

const GAIRMET: &[u8] = include_bytes!("../../fixtures/gairmet.json");
const SIGMET: &[u8] = include_bytes!("../../fixtures/airsigmet.json");
const PIREP: &[u8] = include_bytes!("../../fixtures/pirep.json");
/// 2026-12-23 12:00Z, the valid time of the G-AIRMET fixture.
const NOON_Z: i64 = 1_798_027_200;
const FREEZING_LEVEL: AdvisoryBase = AdvisoryBase::FreezingLevel {
    lowest_ft: 0,
    highest_ft: None,
};

/// Westbound at 40° N from 74° W, one point per nautical mile and minute.
fn track(points: u32, altitude_ft: f64) -> Vec<TrackPoint> {
    (0..=points)
        .map(|nm| TrackPoint {
            distance_nm: f64::from(nm),
            latitude_deg: 40.0,
            longitude_deg: -74.0 - f64::from(nm) / 46.0,
            altitude_ft: if nm == 0 || nm == points {
                1_000.0
            } else {
                altitude_ft
            },
            course_true_deg: 270.0,
            at_unix: NOON_Z + i64::from(nm) * 60,
            phase: FlightPhase::Cruise,
        })
        .collect()
}

/// Hazards within 4 NM of a track between airports at 1,000 ft.
fn along(
    track: &[TrackPoint],
    advisories: &[Advisory],
    freezing_ft: Option<f64>,
) -> Vec<HazardSpan> {
    let ground = Ground::new(&[], 1_000.0);
    hazards_along(track, &lanes(track, 4.0), advisories, &ground, |_| {
        freezing_ft
    })
}

/// A box from 10 to 20 NM along the track.
fn advisory(hazard: Hazard, base: AdvisoryBase, top: AdvisoryTop) -> Advisory {
    let (east, west) = (-74.0 - 9.5 / 46.0, -74.0 - 20.5 / 46.0);
    Advisory {
        name: "G-AIRMET Zulu 1C".to_owned(),
        hazard,
        is_sigmet: false,
        from_unix: NOON_Z - 5_400,
        to_unix: NOON_Z + 5_400,
        base,
        top,
        text: None,
        outline: vec![(39.0, east), (41.0, east), (41.0, west), (39.0, west)],
    }
}

#[test]
fn live_gairmets_read_hazard_base_and_validity() {
    let snapshots = parse_gairmets(GAIRMET).unwrap();
    assert!(snapshots.issued_unix.keys().eq([&NOON_Z]));
    let advisories = snapshots.advisories;
    let shear = &advisories[0];
    assert_eq!(shear.name, "G-AIRMET Tango 3W");
    assert_eq!(shear.hazard, Hazard::LowLevelWindShear);
    assert_eq!(shear.from_unix, NOON_Z - 5_400);
    assert!(shear.text.as_ref().unwrap().contains("BELOW 2000 FT AGL"));
    let turbulence = advisories
        .iter()
        .find(|a| a.hazard == Hazard::Turbulence)
        .unwrap();
    assert!(matches!(turbulence.base, AdvisoryBase::Feet(feet) if feet >= 15_000));
    // Contours of the freezing level are lines, not areas to avoid.
    assert!(advisories.iter().all(|a| a.outline.len() >= 3));
    assert!(advisories.iter().all(|a| a.hazard != Hazard::Other));
}

#[test]
fn live_sigmets_are_named_with_their_series() {
    let advisories = parse_sigmets(SIGMET).unwrap();
    assert_eq!(advisories[0].name, "Convective SIGMET 14E");
    assert_eq!(advisories[0].hazard, Hazard::Convection);
    assert_eq!(advisories[0].top, AdvisoryTop::Feet(31_000));
    assert!(advisories[0].is_sigmet);
}

#[test]
fn a_hazard_is_on_the_path_only_at_the_flown_altitude() {
    let icing = advisory(
        Hazard::Icing,
        AdvisoryBase::Feet(8_000),
        AdvisoryTop::Feet(14_000),
    );
    let below = along(&track(30, 6_000.0), std::slice::from_ref(&icing), None);
    assert_eq!((below[0].start_nm, below[0].end_nm), (10.0, 20.0));
    assert!(!below[0].on_path);
    let inside = along(&track(30, 9_000.0), &[icing], None);
    assert!(inside[0].on_path);
}

#[test]
fn a_freezing_level_base_is_resolved_along_the_route() {
    let icing = advisory(Hazard::Icing, FREEZING_LEVEL, AdvisoryTop::Feet(14_000));
    let clear = along(
        &track(30, 6_000.0),
        std::slice::from_ref(&icing),
        Some(9_600.0),
    );
    assert_eq!(clear[0].floor_ft, 9_600.0);
    assert!(!clear[0].on_path);
    // Without a freezing level the advisory has to count from the ground.
    let unknown = along(&track(30, 6_000.0), &[icing], None);
    assert!(unknown[0].on_path);
}

#[test]
fn an_advisory_that_ended_is_not_met() {
    let mut turbulence = advisory(
        Hazard::Turbulence,
        AdvisoryBase::Surface,
        AdvisoryTop::Feet(8_000),
    );
    turbulence.to_unix = NOON_Z + 9 * 60;
    assert_eq!(along(&track(30, 5_000.0), &[turbulence], None), []);
}

#[test]
fn low_level_shear_is_met_near_the_airports_and_not_in_cruise() {
    let shear = advisory(
        Hazard::LowLevelWindShear,
        AdvisoryBase::Surface,
        AdvisoryTop::Unpublished,
    );
    let cruise = along(&track(30, 6_000.0), std::slice::from_ref(&shear), None);
    assert_eq!(cruise[0].ceiling_ft, Some(3_000.0));
    assert!(!cruise[0].on_path);
    let low = along(&track(30, 2_500.0), &[shear], None);
    assert!(low[0].on_path);
}

#[test]
fn successive_snapshots_of_one_advisory_are_one_span() {
    let first = Advisory {
        to_unix: NOON_Z + 15 * 60,
        ..advisory(
            Hazard::Turbulence,
            AdvisoryBase::Surface,
            AdvisoryTop::Feet(8_000),
        )
    };
    let second = Advisory {
        from_unix: NOON_Z + 15 * 60,
        ..first.clone()
    };
    let second = Advisory {
        to_unix: NOON_Z + 10_800,
        ..second
    };
    let spans = along(&track(30, 5_000.0), &[second, first], None);
    assert_eq!(spans.len(), 1);
    assert_eq!((spans[0].start_nm, spans[0].end_nm), (10.0, 20.0));
}

#[test]
fn pilot_reports_are_offered_by_distance_from_the_path() {
    let reports = parse_pilot_reports(PIREP).unwrap();
    assert_eq!(reports[0].altitude_ft, Some(2_500.0));
    assert_eq!(reports[0].aircraft, "A320");
    // The fixture report is over Connecticut, 120 NM away.
    assert_eq!(reports_near(&track(30, 5_000.0), &reports), []);
    let mut near = reports[0].clone();
    (near.latitude_deg, near.longitude_deg) = (40.25, -74.0 - 10.0 / 46.0);
    let found = reports_near(&track(30, 5_000.0), &[near]);
    assert_eq!(found[0].along_nm, 10.0);
    assert!((found[0].offset_nm - 15.0).abs() < 0.2);
}

#[test]
fn a_level_that_is_not_a_number_is_not_the_ground() {
    let json = br#"[{"obsTime":1,"lat":38.0,"lon":-85.0,"fltLvl":0,"fltLvlType":"DURC",
        "acType":"B763","tbInt1":"LGT","icgInt1":"","rawOb":"SDF UA /FLDURC"}]"#;
    let report = parse_pilot_reports(json).unwrap().remove(0);
    assert_eq!(report.altitude_ft, None);
    assert_eq!(report.turbulence.as_deref(), Some("light"));
    assert_eq!(report.icing, None);
}

#[test]
fn a_hazard_from_the_surface_starts_at_the_ground() {
    let terrain: Vec<TerrainSample> = (0..=30)
        .map(|nm| TerrainSample {
            distance_nm: f64::from(nm),
            elevation_ft: 1_000.0 + 50.0 * f64::from(nm),
            corridor_ft: 3_000.0,
        })
        .collect();
    let track = track(30, 6_000.0);
    let shear = advisory(
        Hazard::LowLevelWindShear,
        AdvisoryBase::Surface,
        AdvisoryTop::Unpublished,
    );
    let ground = Ground::new(&terrain, 0.0);
    let spans = hazards_along(&track, &lanes(&track, 4.0), &[shear], &ground, |_| None);
    let shape = &spans[0].shape.on_path[0];
    assert_eq!(shape.floor[0].altitude_ft, 1_500.0);
    assert_eq!(shape.ceiling[0].altitude_ft, 3_500.0);
    assert_eq!(shape.floor.last().unwrap().altitude_ft, 2_000.0);
    assert_eq!(spans[0].floor_ft, 0.0);
    // The height above ground is the same everywhere, the one above the sea is not.
    assert_eq!(spans[0].limits, "surface to 2,000 ft AGL");
}

#[test]
fn a_surface_wind_has_no_height_and_is_met_at_the_airports_only() {
    let wind = advisory(
        Hazard::StrongSurfaceWind,
        AdvisoryBase::Surface,
        AdvisoryTop::Unpublished,
    );
    let passing = along(&track(30, 1_200.0), std::slice::from_ref(&wind), None);
    assert_eq!(passing[0].limits, "at the surface");
    assert_eq!(passing[0].shape, Silhouette::default());
    assert!(!passing[0].on_path);
    let landing = along(&track(15, 6_000.0), &[wind], None);
    assert!(landing[0].on_path);
}

#[test]
fn limits_are_worded_in_the_reference_they_are_published_in() {
    let limits = |hazard, base, top| {
        along(
            &track(30, 5_000.0),
            &[advisory(hazard, base, top)],
            Some(9_000.0),
        )[0]
        .limits
        .clone()
    };
    let feet = AdvisoryBase::Feet;
    let (surface, turbulence) = (AdvisoryBase::Surface, Hazard::Turbulence);
    assert_eq!(
        limits(turbulence, surface, AdvisoryTop::Feet(8_000)),
        "surface to 8,000 ft MSL"
    );
    assert_eq!(
        limits(turbulence, feet(8_000), AdvisoryTop::Feet(14_000)),
        "8,000 ft to 14,000 ft MSL"
    );
    assert_eq!(
        limits(turbulence, feet(15_000), AdvisoryTop::Feet(30_000)),
        "15,000 ft MSL to FL300"
    );
    assert_eq!(
        limits(Hazard::Icing, FREEZING_LEVEL, AdvisoryTop::Feet(18_000)),
        "freezing level to FL180"
    );
    assert_eq!(
        limits(Hazard::Convection, surface, AdvisoryTop::Above(45_000)),
        "surface to above FL450"
    );
    assert_eq!(
        limits(
            Hazard::InstrumentConditions,
            surface,
            AdvisoryTop::Unpublished
        ),
        "from the surface, top not published"
    );
}

#[test]
fn tops_above_a_height_have_no_upper_limit() {
    let json = br#"[{"seriesId":"21E","validTimeFrom":1798027200,"validTimeTo":1798030800,
        "hazard":"CONVECTIVE","altitudeHi1":45000,"altitudeHi2":45000,
        "altitudeLow1":null,"altitudeLow2":null,
        "rawAirSigmet":"AREA SEV TS MOV FROM 24040KT. TOPS ABV FL450.",
        "coords":[{"lat":39.0,"lon":-74.0},{"lat":41.0,"lon":-74.0},{"lat":41.0,"lon":-75.0}]}]"#;
    let storm = parse_sigmets(json).unwrap().remove(0);
    assert_eq!(storm.top, AdvisoryTop::Above(45_000));
    let mut over = advisory(storm.hazard, storm.base, storm.top);
    over.is_sigmet = true;
    let spans = along(&track(30, 47_000.0), &[over], None);
    assert!(spans[0].on_path);
    assert_eq!(spans[0].ceiling_ft, Some(45_000.0));
}

#[test]
fn the_published_range_of_the_freezing_level_bounds_the_model() {
    let json = br#"[{"tag":"1C","validTime":"2026-12-23T12:00:00.000Z","hazard":"ICE",
        "geom":"AREA","product":"ZULU","base":"FZL","top":"120","fzlbase":"040","fzltop":"060",
        "coords":[{"lat":"39.0","lon":"-74.0"},{"lat":"41.0","lon":"-74.0"},
        {"lat":"41.0","lon":"-75.0"}]}]"#;
    let base = parse_gairmets(json).unwrap().advisories[0].base;
    let floor_ft = |freezing_ft| {
        let icing = advisory(Hazard::Icing, base, AdvisoryTop::Feet(12_000));
        along(&track(30, 5_000.0), &[icing], freezing_ft)[0].floor_ft
    };
    assert_eq!(floor_ft(Some(5_100.0)), 5_100.0);
    assert_eq!(floor_ft(Some(9_000.0)), 6_000.0);
    assert_eq!(floor_ft(Some(1_000.0)), 4_000.0);
    assert_eq!(floor_ft(None), 4_000.0);
}

#[test]
fn a_hazard_beside_the_path_is_not_on_it() {
    let mut icing = advisory(
        Hazard::Icing,
        AdvisoryBase::Feet(4_000),
        AdvisoryTop::Feet(14_000),
    );
    // 2 NM north of the westbound track, which is to its right.
    for corner in &mut icing.outline {
        corner.0 = corner.0.max(40.0 + 1.8 / 60.0);
    }
    let spans = along(&track(30, 6_000.0), &[icing], None);
    assert_eq!(spans.len(), 1);
    assert!(!spans[0].on_path);
    assert_eq!(spans[0].abeam, Abeam::from_offset(2.0));
    assert!(spans[0].shape.on_path.is_empty());
    assert_eq!(spans[0].shape.in_corridor.len(), 1);
}

#[test]
fn an_area_beside_the_path_reaches_as_far_as_it_does_in_the_corridor() {
    let mut ceilings = advisory(
        Hazard::InstrumentConditions,
        AdvisoryBase::Surface,
        AdvisoryTop::Unpublished,
    );
    let (east, west) = (-74.0 - 9.5 / 46.0, -74.0 - 20.5 / 46.0);
    // Its corner nearest to the path is at 10 NM, and it widens away from the path.
    let north = |nm: f64| 40.0 + nm / 60.0;
    ceilings.outline = vec![(north(1.8), east), (north(8.0), east), (north(8.0), west)];
    let spans = along(&track(30, 6_000.0), &[ceilings], None);
    assert_eq!(spans[0].start_nm, 10.0);
    assert!(spans[0].end_nm > 12.0, "{}", spans[0].end_nm);
}
