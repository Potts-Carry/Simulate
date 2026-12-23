use super::*;
use crate::navlog::FlightPhase;

const GAIRMET: &[u8] = include_bytes!("../../fixtures/gairmet.json");
const SIGMET: &[u8] = include_bytes!("../../fixtures/airsigmet.json");
const PIREP: &[u8] = include_bytes!("../../fixtures/pirep.json");
/// 2026-12-23 12:00Z, the valid time of the G-AIRMET fixture.
const NOON_Z: i64 = 1_798_027_200;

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

/// A box from 10 to 20 NM along the track.
fn advisory(hazard: Hazard, base: AdvisoryBase, top_ft: Option<i32>) -> Advisory {
    let (east, west) = (-74.0 - 9.5 / 46.0, -74.0 - 20.5 / 46.0);
    Advisory {
        name: "G-AIRMET Zulu 1C".to_owned(),
        hazard,
        is_sigmet: false,
        from_unix: NOON_Z - 5_400,
        to_unix: NOON_Z + 5_400,
        base,
        top_ft,
        text: None,
        outline: vec![(39.0, east), (41.0, east), (41.0, west), (39.0, west)],
    }
}

#[test]
fn live_gairmets_read_hazard_base_and_validity() {
    let snapshots = parse_gairmets(GAIRMET).unwrap();
    assert_eq!(snapshots.valid_unix, [NOON_Z]);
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
    assert_eq!(advisories[0].top_ft, Some(31_000));
    assert!(advisories[0].is_sigmet);
}

#[test]
fn a_hazard_is_on_the_path_only_at_the_flown_altitude() {
    let icing = advisory(Hazard::Icing, AdvisoryBase::Feet(8_000), Some(14_000));
    let below = hazards_along(&track(30, 6_000.0), std::slice::from_ref(&icing), |_| None);
    assert_eq!((below[0].start_nm, below[0].end_nm), (10.0, 20.0));
    assert!(!below[0].on_path);
    let inside = hazards_along(&track(30, 9_000.0), &[icing], |_| None);
    assert!(inside[0].on_path);
}

#[test]
fn a_freezing_level_base_is_resolved_along_the_route() {
    let icing = advisory(Hazard::Icing, AdvisoryBase::FreezingLevel, Some(14_000));
    let clear = hazards_along(&track(30, 6_000.0), std::slice::from_ref(&icing), |_| {
        Some(9_600.0)
    });
    assert_eq!(clear[0].floor_ft, 9_600.0);
    assert!(!clear[0].on_path);
    // Without a freezing level the advisory has to count from the ground.
    let unknown = hazards_along(&track(30, 6_000.0), &[icing], |_| None);
    assert!(unknown[0].on_path);
}

#[test]
fn an_advisory_that_ended_is_not_met() {
    let mut turbulence = advisory(Hazard::Turbulence, AdvisoryBase::Surface, Some(8_000));
    turbulence.to_unix = NOON_Z + 9 * 60;
    assert_eq!(
        hazards_along(&track(30, 5_000.0), &[turbulence], |_| None),
        []
    );
}

#[test]
fn low_level_shear_is_met_near_the_airports_and_not_in_cruise() {
    let shear = advisory(Hazard::LowLevelWindShear, AdvisoryBase::Surface, None);
    let cruise = hazards_along(&track(30, 6_000.0), std::slice::from_ref(&shear), |_| None);
    assert_eq!(cruise[0].ceiling_ft, Some(3_000.0));
    assert!(!cruise[0].on_path);
    let low = hazards_along(&track(30, 2_500.0), &[shear], |_| None);
    assert!(low[0].on_path);
}

#[test]
fn successive_snapshots_of_one_advisory_are_one_span() {
    let first = Advisory {
        to_unix: NOON_Z + 15 * 60,
        ..advisory(Hazard::Turbulence, AdvisoryBase::Surface, Some(8_000))
    };
    let second = Advisory {
        from_unix: NOON_Z + 15 * 60,
        ..first.clone()
    };
    let second = Advisory {
        to_unix: NOON_Z + 10_800,
        ..second
    };
    let spans = hazards_along(&track(30, 5_000.0), &[second, first], |_| None);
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
