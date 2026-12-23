use super::*;

use crate::advisories::AdvisoryCoverage;
use crate::airspace::{AirspaceArea, AirspaceShelf, Entered};
use crate::aloft::AloftSeries;
use crate::corridor::Abeam;
use crate::navlog::{
    NavLogInput, PlannedFlight, PlanningPerformance, ReserveRule, RouteFix, plan_flight,
};
use crate::silhouette::Silhouette;

const DEPARTURE: i64 = 1_798_045_200;

struct Case {
    flight: PlannedFlight,
    departure: AirportOutlook,
    destination: AirportOutlook,
    daylight: Daylight,
    airspace: AirspaceAlong,
}

impl Case {
    fn new(cruise_altitude_ft: f64) -> Self {
        let fix = |ident: &str, latitude_deg, longitude_deg| RouteFix {
            ident: ident.to_owned(),
            latitude_deg,
            longitude_deg,
        };
        let input = NavLogInput {
            fixes: vec![
                fix("KEWR", 40.6925, -74.1687),
                fix("KABE", 40.6521, -75.4408),
            ],
            departure_elevation_ft: 17.0,
            destination_elevation_ft: 393.0,
            cruise_altitude_ft,
            departure_unix: DEPARTURE,
            performance: PlanningPerformance::from_cruise(120.0, 9.0),
            fuel_on_board_gal: Some(40.0),
            alternate: None,
            reserve_rule: ReserveRule::VfrDay,
        };
        let outlook = |fix: &RouteFix| {
            AirportOutlook::new(fix, 0.0, DEPARTURE, DEPARTURE, [].iter(), [].iter())
        };
        Self {
            flight: plan_flight(&input, &AloftSeries::default()).unwrap(),
            departure: outlook(&input.fixes[0]),
            destination: outlook(&input.fixes[1]),
            daylight: Daylight::at(40.65, -75.44, DEPARTURE + 1_800),
            airspace: charted(Vec::new()),
        }
    }

    fn evidence(&self) -> Evidence<'_> {
        Evidence {
            rules: FlightRules::Vfr,
            log: &self.flight.log,
            track: &self.flight.track,
            departure: &self.departure,
            destination: &self.destination,
            alternate_required: None,
            alternate_planned: false,
            arrival_daylight: &self.daylight,
            elevations_ft: (17.0, 393.0),
            terrain: &[],
            corridor_width_nm: 8.0,
            airspace: &self.airspace,
            hazards: &[],
            advisory_coverage: AdvisoryCoverage::Complete,
            freezing_level: &[],
            air: &[],
        }
    }
}

fn ridge(elevation_ft: f64) -> Vec<TerrainSample> {
    (0..=58)
        .map(|nm| TerrainSample {
            distance_nm: f64::from(nm),
            elevation_ft: if nm == 30 { elevation_ft } else { 300.0 },
            corridor_ft: if nm == 30 { elevation_ft } else { 300.0 },
        })
        .collect()
}

/// An airspace the path is inside of between two distances, at the altitude it has there.
fn entered(name: &str, class_code: &str, nm: (f64, f64)) -> AirspaceArea {
    AirspaceArea {
        entered: Some(Entered {
            start_nm: nm.0,
            end_nm: nm.1,
            altitude_ft: 2_300.0,
        }),
        ..passed(name, class_code, nm)
    }
}

fn passed(name: &str, class_code: &str, nm: (f64, f64)) -> AirspaceArea {
    AirspaceArea {
        airspace_key: name.to_owned(),
        name: name.to_owned(),
        class_code: class_code.to_owned(),
        local_type: String::new(),
        hours: String::new(),
        agency: String::new(),
        start_nm: nm.0,
        end_nm: nm.1,
        abeam: None,
        entered: None,
        passes_by_ft: None,
        shelves: vec![AirspaceShelf {
            start_nm: nm.0,
            end_nm: nm.1,
            altitude_summary: "Surface to 1,000 ft AGL".to_owned(),
            latitude_deg: 40.0,
            longitude_deg: -74.0,
            shape: Vec::new(),
        }],
        shape: Silhouette::default(),
    }
}

fn charted(airspaces: Vec<AirspaceArea>) -> AirspaceAlong {
    AirspaceAlong {
        airspace_charted: true,
        airspaces,
    }
}

fn by_subject(findings: &[Finding], subject: Subject) -> Vec<&Finding> {
    findings.iter().filter(|f| f.subject == subject).collect()
}

#[test]
fn terrain_clearance_is_measured_against_the_flown_altitude() {
    let case = Case::new(4_500.0);
    for (elevation, severity) in [
        (1_700.0, Severity::Clear),
        (3_800.0, Severity::Caution),
        (4_600.0, Severity::Stop),
    ] {
        let terrain = ridge(elevation);
        let findings = assess(&Evidence {
            terrain: &terrain,
            ..case.evidence()
        });
        let found = by_subject(&findings, Subject::Terrain);
        assert_eq!(found[0].severity, severity, "{found:?}");
    }
}

#[test]
fn a_gap_in_the_terrain_is_never_all_clear() {
    let case = Case::new(4_500.0);
    let mut terrain = ridge(1_000.0);
    terrain.retain(|sample| sample.distance_nm < 40.0);
    let findings = assess(&Evidence {
        terrain: &terrain,
        ..case.evidence()
    });
    let found = by_subject(&findings, Subject::Terrain);
    assert_eq!(found[0].severity, Severity::Caution);
    assert!(found[0].detail.contains("no elevation data"), "{found:?}");
}

#[test]
fn airspace_is_reported_when_the_path_enters_it() {
    let case = Case::new(4_500.0);
    let airspace = charted(vec![
        entered("NEW YORK CLASS B", "B", (0.0, 20.0)),
        passed("OVERHEAD MOA", "MOA", (20.0, 40.0)),
        entered("R-5001", "R", (25.0, 30.0)),
    ]);
    let evidence = Evidence {
        airspace: &airspace,
        ..case.evidence()
    };
    let findings = assess(&evidence);
    let found = by_subject(&findings, Subject::Airspace);
    let titles: Vec<&str> = found.iter().map(|f| f.title.as_str()).collect();
    assert_eq!(titles, ["R-5001", "NEW YORK CLASS B"]);
    assert!(
        found[1]
            .detail
            .contains("From 0 to 20 NM, entered at 2,300 ft"),
        "{found:?}"
    );
    // ATC clears an IFR flight through class B.
    let ifr = assess(&Evidence {
        rules: FlightRules::Ifr,
        ..evidence
    });
    assert_eq!(by_subject(&ifr, Subject::Airspace).len(), 1);
}

#[test]
fn a_prohibited_area_is_named_even_when_the_path_stays_out() {
    let case = Case::new(4_500.0);
    let beside = |offset_nm| AirspaceArea {
        abeam: Abeam::from_offset(offset_nm),
        ..passed("P-75 NEW YORK, NY", "P", (35.0, 37.0))
    };
    let above = |gap| AirspaceArea {
        passes_by_ft: Some(gap),
        ..passed("P-75 NEW YORK, NY", "P", (35.0, 37.0))
    };
    for (area, severity, words) in [
        (
            beside(-7.2),
            Severity::Note,
            "7 NM left of the path, 35 NM out",
        ),
        (beside(1.5), Severity::Caution, "2 NM right of the path"),
        (
            above(1_900.0),
            Severity::Note,
            "The path is 1,900 ft above it",
        ),
        (
            above(300.0),
            Severity::Caution,
            "The path is 300 ft above it",
        ),
        (
            above(-2_000.0),
            Severity::Note,
            "The path is 2,000 ft below it",
        ),
    ] {
        let findings = assess(&Evidence {
            airspace: &charted(vec![area]),
            ..case.evidence()
        });
        let found = by_subject(&findings, Subject::Airspace)[0];
        assert_eq!(found.severity, severity, "{found:?}");
        assert!(found.detail.starts_with(words), "{found:?}");
        assert!(
            found.detail.contains("Surface to 1,000 ft AGL"),
            "{found:?}"
        );
    }
    // Class D beside the path asks nothing of the pilot.
    let delta = AirspaceArea {
        abeam: Abeam::from_offset(1.0),
        ..passed("CALDWELL CLASS D", "D", (5.0, 9.0))
    };
    let findings = assess(&Evidence {
        airspace: &charted(vec![delta]),
        ..case.evidence()
    });
    assert_eq!(
        by_subject(&findings, Subject::Airspace)[0].severity,
        Severity::Clear
    );
}

#[test]
fn high_ground_beside_the_path_is_not_called_ground_under_it() {
    let case = Case::new(4_500.0);
    let mut terrain = ridge(1_000.0);
    for sample in &mut terrain {
        sample.corridor_ft = if sample.distance_nm == 30.0 {
            3_900.0
        } else {
            300.0
        };
    }
    let evidence = Evidence {
        terrain: &terrain,
        ..case.evidence()
    };
    for (rules, severity) in [
        (FlightRules::Ifr, Severity::Caution),
        (FlightRules::Vfr, Severity::Note),
    ] {
        let findings = assess(&Evidence { rules, ..evidence });
        let found = by_subject(&findings, Subject::Terrain);
        let beside = found.iter().find(|f| f.title.contains("beside")).unwrap();
        assert_eq!(beside.severity, severity);
        assert!(beside.detail.contains("within 4 NM"), "{beside:?}");
        let under = found.iter().find(|f| f.title.contains("Clears")).unwrap();
        assert_eq!(under.severity, Severity::Clear, "{under:?}");
    }
}

#[test]
fn airspace_is_called_clear_only_when_there_was_data_to_check() {
    let mut case = Case::new(4_500.0);
    let checked = assess(&case.evidence());
    assert_eq!(
        by_subject(&checked, Subject::Airspace)[0].severity,
        Severity::Clear
    );
    case.airspace = AirspaceAlong::default();
    let unchecked = assess(&case.evidence());
    let found = by_subject(&unchecked, Subject::Airspace);
    assert_eq!(found[0].severity, Severity::Caution);
    assert_eq!(found[0].title, "Airspace not checked");
}

#[test]
fn a_restriction_in_effect_stops_the_flight() {
    let case = Case::new(4_500.0);
    let mut tfr = entered("BEDMINSTER", "TFR", (10.0, 20.0));
    for (status, severity) in [
        ("ACTIVE", Severity::Stop),
        ("SCHEDULED", Severity::Caution),
        ("STALE", Severity::Caution),
    ] {
        tfr.local_type = status.to_owned();
        let findings = assess(&Evidence {
            airspace: &charted(vec![tfr.clone()]),
            ..case.evidence()
        });
        assert_eq!(
            by_subject(&findings, Subject::Airspace)[0].severity,
            severity,
            "{status}"
        );
    }
}

#[test]
fn an_altitude_against_the_hemispheric_rule_is_named() {
    let wrong = Case::new(5_500.0);
    let findings = assess(&wrong.evidence());
    let found = by_subject(&findings, Subject::CruisingAltitude);
    assert!(
        found[0].detail.contains("even thousands plus 500 ft"),
        "{found:?}"
    );
    assert!(found[0].detail.contains("KEWR to KABE"), "{found:?}");
    let right = Case::new(4_500.0);
    assert!(by_subject(&assess(&right.evidence()), Subject::CruisingAltitude).is_empty());
}

#[test]
fn icing_needs_moisture_below_freezing_near_the_path() {
    let case = Case::new(8_500.0);
    let freezing = [ProfilePoint {
        distance_nm: 30.0,
        altitude_ft: 6_000.0,
    }];
    let sample = |relative_humidity_pct, altitude_ft| ProfileAirSample {
        distance_nm: 28.0,
        altitude_ft,
        from_true_deg: 270.0,
        from_magnetic_deg: 282.0,
        speed_kt: 20.0,
        headwind_kt: 20.0,
        temperature_c: -4.0,
        relative_humidity_pct: Some(relative_humidity_pct),
    };
    for (air, severity) in [
        (sample(95.0, 8_000.0), Severity::Caution),
        (sample(30.0, 8_000.0), Severity::Note),
        (sample(95.0, 14_000.0), Severity::Note),
    ] {
        let findings = assess(&Evidence {
            freezing_level: &freezing,
            air: &[air],
            ..case.evidence()
        });
        assert_eq!(by_subject(&findings, Subject::Icing)[0].severity, severity);
    }
}

#[test]
fn numbers_read_the_way_pilots_write_them() {
    assert_eq!(feet(7_049.0), "7,000 ft");
    assert_eq!(feet(12_951.0), "13,000 ft");
    assert_eq!(feet(340.0), "300 ft");
    assert_eq!(duration(6_000.0), "1 h 40 min");
    assert_eq!(duration(1_500.0), "25 min");
}

#[test]
fn missing_advisories_do_not_read_as_good_weather() {
    let case = Case::new(4_500.0);
    let gap = |advisory_coverage| {
        assess(&Evidence {
            advisory_coverage,
            ..case.evidence()
        })
        .into_iter()
        .find(|finding| finding.subject == Subject::Advisory)
        .map(|finding| finding.severity)
    };
    assert_eq!(gap(AdvisoryCoverage::Complete), None);
    assert_eq!(
        gap(AdvisoryCoverage::MissingGairmets),
        Some(Severity::Caution)
    );
    assert_eq!(gap(AdvisoryCoverage::NoSigmets), Some(Severity::Caution));
    assert_eq!(gap(AdvisoryCoverage::NotIssuedYet), Some(Severity::Note));
}
