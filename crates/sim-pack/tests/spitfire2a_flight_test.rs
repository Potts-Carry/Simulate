//! Verification of the Spitfire Mk IIa package (`vehicles/spitfire2a`): its test card against
//! the validation record, the climbs with the radiator flap open, and a take-off with the
//! moving parts. The package is read from its folder; the application does not embed it.

use jsbsim::Fdm;
use sim_pack::{
    CalibrationReport, CalibrationSuite, DirectoryPackageSource, HandbookProperty, LoadedSyspack,
    evaluate_package, evaluate_package_against,
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const PACKAGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vehicles/spitfire2a");
const CARD: &str = include_str!("../../../vehicles/spitfire2a/performance/poh_benchmarks.json");
const RECORD: &str = include_str!("../../../vehicles/spitfire2a/performance/validation.json");
/// Frames of the flight model in one second.
const RATE_HZ: u32 = 120;

fn package() -> TestResult<LoadedSyspack> {
    Ok(LoadedSyspack::load(&DirectoryPackageSource::new(PACKAGE))?)
}

/// The climbs of the card with the radiator flap open. The trials do not state the flap; the
/// Pilot's Notes open it for take-off and keep its minimum-drag position for level flight.
fn climbs_flap_open(package: &LoadedSyspack) -> TestResult<CalibrationReport> {
    let mut suite = CalibrationSuite::from_json_bytes(CARD.as_bytes())?;
    suite.stalls.clear();
    suite.cruise_points.clear();
    suite.takeoff_points.clear();
    suite.handbook_configuration.push(HandbookProperty {
        property: "fcs/coolant-flap-right-norm".to_owned(),
        value: 1.0,
    });
    Ok(evaluate_package_against(package, &suite)?)
}

/// Every row as `(name, residual, passed)`, named as in the record.
fn rows(card: &CalibrationReport, flap_open: &CalibrationReport) -> Vec<(String, f64, bool)> {
    let mut out: Vec<_> = card
        .stalls
        .iter()
        .map(|r| (r.label.clone(), r.residual_kcas, r.passed))
        .collect();
    for (report, flap) in [(card, ""), (flap_open, " flap open")] {
        out.extend(report.climbs.iter().map(|r| {
            let name = format!("climb {:.0} ft{flap}", r.pressure_alt_ft);
            (name, r.residual_fpm, r.passed)
        }));
    }
    out.extend(card.cruises.iter().map(|r| {
        let name = format!("level {:.0} ft", r.pressure_alt_ft);
        (name, r.residual_ktas, r.passed)
    }));
    // The distance to 50 ft; the row passes only when the ground run is in tolerance too.
    out.extend(card.takeoffs.iter().map(|r| {
        let residual_ft = r.sim_total_ft - r.target_total_ft;
        (r.label.clone(), residual_ft, r.passed)
    }));
    out
}

#[test]
#[ignore = "prints every row for calibration work"]
fn print_spitfire2a_card() -> TestResult {
    use std::io::Write as _;
    let spitfire = package()?;
    let (card, flown) = (evaluate_package(&spitfire)?, climbs_flap_open(&spitfire)?);
    let mut out = std::io::stdout().lock();
    writeln!(out, "{}", card.to_markdown())?;
    for (name, residual, passed) in rows(&card, &flown) {
        writeln!(out, "ROW|{name}|{residual:.2}|{passed}")?;
    }
    Ok(())
}

#[test]
fn spitfire2a_card_matches_the_validation_record() -> TestResult {
    let spitfire = package()?;
    let (card, flap_open) = (evaluate_package(&spitfire)?, climbs_flap_open(&spitfire)?);
    let record: serde_json::Value = serde_json::from_str(RECORD)?;
    let flown = rows(&card, &flap_open);
    for (key, passed) in [("passing", true), ("failing", false)] {
        let mut got: Vec<&str> = flown
            .iter()
            .filter(|r| r.2 == passed)
            .map(|r| r.0.as_str())
            .collect();
        let mut listed: Vec<&str> = record[key]
            .as_array()
            .ok_or("missing row list")?
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect();
        got.sort_unstable();
        listed.sort_unstable();
        assert_eq!(got, listed, "{key} rows");
    }
    for (name, residual, _) in &flown {
        let recorded = record["row_residuals"][name.as_str()]
            .as_f64()
            .ok_or_else(|| format!("no recorded residual for {name}"))?;
        // Feet per minute for climbs, feet for the take-off, knots for the rest.
        let slack = if name.starts_with("climb") || name.starts_with("Take-off") {
            10.0
        } else {
            0.5
        };
        assert!(
            (residual - recorded).abs() <= slack,
            "{name}: residual {residual:.1}, recorded {recorded:.1}"
        );
    }
    Ok(())
}

fn run(fdm: &mut Fdm, seconds: u32) -> TestResult {
    for _ in 0..seconds * RATE_HZ {
        fdm.run()?;
    }
    Ok(())
}

/// The aircraft standing on its wheels with the engine idling and the brakes on.
fn parked() -> TestResult<Fdm> {
    let package = package()?;
    let files = package.build_jsbsim_resolver()?;
    let (path, model) = package.jsbsim_model()?;
    let mut fdm = Fdm::new()?;
    fdm.load_model(&files, path, model)?;
    for (property, value) in [
        ("ic/terrain-elevation-ft", 0.0),
        ("ic/h-sl-ft", 5.8),
        ("ic/vt-fps", 0.0),
        ("ic/theta-deg", 11.0),
        ("fcs/mixture-cmd-norm", 1.0),
        ("fcs/advance-cmd-norm", 1.0),
        ("propulsion/magneto_cmd", 3.0),
        ("propulsion/set-running", -1.0),
        ("gear/gear-cmd-norm", 1.0),
        ("gear/gear-pos-norm", 1.0),
        ("fcs/left-brake-cmd-norm", 1.0),
        ("fcs/right-brake-cmd-norm", 1.0),
    ] {
        fdm.set_property(property, value)?;
    }
    fdm.run_ic()?;
    run(&mut fdm, 15)?;
    Ok(fdm)
}

/// Degrees the nose has turned from `from_rad`, in `-180..180`.
fn turned_deg(fdm: &mut Fdm, from_rad: f64) -> TestResult<f64> {
    let turned = (fdm.get_property("attitude/psi-rad")? - from_rad).to_degrees();
    Ok((turned + 180.0).rem_euclid(360.0) - 180.0)
}

/// One frame of a plain pilot: tail up at 45 kt, then the climb attitude.
fn hold(fdm: &mut Fdm, psi0: f64) -> TestResult {
    let kcas = fdm.get_property("velocities/vc-kts")?;
    let want = if kcas < 45.0 {
        11.0
    } else if kcas < 78.0 {
        3.0
    } else {
        9.0
    };
    let pitch_error = fdm.get_property("attitude/theta-deg")? - want;
    let q = fdm.get_property("velocities/q-rad_sec")?;
    let elevator = if kcas < 40.0 {
        -0.4
    } else {
        (pitch_error * 0.06 + q * 0.6).clamp(-1.0, 1.0)
    };
    fdm.set_property("fcs/elevator-cmd-norm", elevator)?;
    let yaw = turned_deg(fdm, psi0)?.to_radians();
    let r = fdm.get_property("velocities/r-rad_sec")?;
    let rudder = (yaw * 6.0 + r * 3.0).clamp(-1.0, 1.0);
    fdm.set_property("fcs/rudder-cmd-norm", rudder)?;
    let phi = fdm.get_property("attitude/phi-rad")?;
    let p = fdm.get_property("velocities/p-rad_sec")?;
    fdm.set_property("fcs/aileron-cmd-norm", (-phi * 3.0 - p).clamp(-1.0, 1.0))?;
    fdm.run()?;
    Ok(())
}

/// The aircraft stands at 12.6 degrees in the solved photographs of P7350; NACA's drawing of a
/// Mk Va prints 11.2. The trials give a run of 230 yards in 9.5 s and 400 yards to 50 ft. The boost used is not stated; this flies the +12.5 lb/sq in of the Pilot's Notes.
#[test]
fn spitfire2a_takes_off_and_moves_its_parts() -> TestResult {
    let mut fdm = parked()?;
    let theta = fdm.get_property("attitude/theta-deg")?;
    assert!((theta - 12.6).abs() < 0.5, "parked pitch {theta:.2} deg");
    let crept = fdm.get_property("velocities/vg-fps")?;
    assert!(crept < 0.05, "it rolls on its brakes at {crept} ft/s");
    for door in [2, 3] {
        // The drawn legs stand 43 mm into their 125 mm of travel.
        let oleo = fdm.get_property(&format!("systems/door[{door}]/pos-norm"))?;
        assert!((oleo - 0.34).abs() < 0.10, "door {door}: oleo at {oleo:.2}");
    }
    for brake in ["fcs/left-brake-cmd-norm", "fcs/right-brake-cmd-norm"] {
        fdm.set_property(brake, 0.0)?;
    }
    fdm.set_property("fcs/throttle-cmd-norm", 1.0)?;
    let psi0 = fdm.get_property("attitude/psi-rad")?;
    let (mut worst_deg, mut run_s, mut turned): (f64, f64, bool) = (0.0, 0.0, false);
    let mut airborne = false;
    for _ in 0..40 * RATE_HZ {
        hold(&mut fdm, psi0)?;
        worst_deg = worst_deg.max(turned_deg(&mut fdm, psi0)?.abs());
        let rolling = fdm.get_property("gear/unit[1]/WOW")? > 0.5;
        if rolling {
            run_s = fdm.get_property("simulation/sim-time-sec")? - 15.0;
        }
        turned |= (0.3..0.7).contains(&fdm.get_property("systems/door[4]/pos-norm")?);
        airborne = fdm.get_property("position/h-agl-ft")? > 56.0;
        if airborne {
            break;
        }
    }
    assert!(airborne, "not at 50 ft in 40 s; turned {worst_deg:.0} deg");
    assert!(worst_deg < 12.0, "swung {worst_deg:.0} deg on the run");
    // Slower than the 9.5 s of the trials: listed under `failing_checks` in the record.
    let record: serde_json::Value = serde_json::from_str(RECORD)?;
    let recorded = record["take_off_run_s"]["model"]
        .as_f64()
        .ok_or("no recorded take-off run")?;
    assert!(
        (run_s - recorded).abs() < 0.5,
        "left the ground after {run_s:.1} s, recorded {recorded:.1}"
    );
    assert!(turned, "the main wheels did not turn");

    fdm.set_property("gear/gear-cmd-norm", 0.0)?;
    fdm.set_property("fcs/coolant-flap-right-norm", 1.0)?;
    for _ in 0..15 * RATE_HZ {
        hold(&mut fdm, psi0)?;
    }
    for (property, want) in [
        ("gear/gear-pos-norm", 0.0),
        ("gear/unit[1]/pos-norm", 0.0),
        ("gear/unit[2]/pos-norm", 0.0),
        ("systems/door[1]/pos-norm", 1.0),
        ("systems/door[2]/pos-norm", 0.0),
    ] {
        let at = fdm.get_property(property)?;
        assert!(
            (at - want).abs() < 0.01,
            "{property} at {at:.2}, not {want}"
        );
    }
    Ok(())
}
