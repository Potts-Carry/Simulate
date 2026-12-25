//! Verification of the Mitsubishi A6M2 Zero package (`vehicles/a6m2`): its test card
//! against the validation record, and a take-off with the moving parts.
//! The package is read from its folder; the application does not embed it yet.

use jsbsim::Fdm;
use mbd_airdata::{ISA_P0_PA, impact_pressure_from_cas_pa};
use sim_pack::{CalibrationReport, DirectoryPackageSource, LoadedSyspack, evaluate_package};
use syspack::InstrumentMechanism;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const PACKAGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vehicles/a6m2");
const RECORD: &str = include_str!("../../../vehicles/a6m2/performance/validation.json");
const PROVENANCE: &str = include_str!("../../../instruments/ijn-1941-fighter/PROVENANCE.md");
/// Frames of the flight model in one second.
const RATE_HZ: u32 = 120;

fn package() -> TestResult<LoadedSyspack> {
    Ok(LoadedSyspack::load(&DirectoryPackageSource::new(PACKAGE))?)
}

/// Every card row as `(name, residual, passed)`, named as in the record.
fn card_rows(report: &CalibrationReport) -> Vec<(String, f64, bool)> {
    let stalls = report
        .stalls
        .iter()
        .map(|r| (r.label.clone(), r.residual_kcas, r.passed));
    let climbs = report.climbs.iter().map(|r| {
        let name = format!("climb {:.0} ft", r.pressure_alt_ft);
        (name, r.residual_fpm, r.passed)
    });
    let cruises = report.cruises.iter().map(|r| {
        let name = format!(
            "cruise {:.0} ft {:.0} rpm",
            r.pressure_alt_ft, r.commanded_rpm
        );
        (name, r.residual_ktas, r.passed)
    });
    stalls.chain(climbs).chain(cruises).collect()
}

/// The Navy calibration chart of c/n 4593: 125.4 kt calibrated shows 120 kt and
/// 251.3 kt shows 240 kt, through the pack's own airspeed indicator.
#[test]
fn a6m2_airspeed_indicator_reproduces_the_navy_calibration() -> TestResult {
    const KT_TO_M_S: f64 = 0.514_444;
    let zero = package()?;
    let pec = zero.pitot_static_calibration().ok_or("no calibration")?;
    let spec = zero
        .instrument_pack()
        .and_then(|pack| pack.instrument("airspeed"))
        .ok_or("no airspeed indicator")?;
    for (kcas, kias) in [(125.4, 120.0), (251.3, 240.0)] {
        let sensed = pec.kcas_to_kias(0.0, kcas) * KT_TO_M_S;
        let total = ISA_P0_PA + impact_pressure_from_cas_pa(kcas * KT_TO_M_S);
        let InstrumentMechanism::Airspeed(mut dial) = spec.mechanism()? else {
            return Err("not an airspeed indicator".into());
        };
        dial.reset(total, total - impact_pressure_from_cas_pa(sensed));
        let shown = dial
            .step(0.01, total, total - impact_pressure_from_cas_pa(sensed))
            .indicated;
        assert!((shown - kias).abs() < 1.0, "{shown} kt for {kias} kt");
    }
    Ok(())
}

/// Every instrument builds its mechanism and has a row in the source notes.
#[test]
fn a6m2_instruments_are_complete_and_sourced() -> TestResult {
    let zero = package()?;
    let pack = zero.instrument_pack().ok_or("no instrument pack")?;
    for item in &pack.instruments {
        item.mechanism()?;
        assert!(
            PROVENANCE.contains(&format!("| `{}` |", item.id)),
            "{} has no source row",
            item.id
        );
        assert!(pack.layout.iter().any(|slot| slot.instrument == item.id));
    }
    Ok(())
}

#[test]
fn a6m2_card_matches_the_validation_record() -> TestResult {
    let report = evaluate_package(&package()?)?;
    let md = report.to_markdown();
    let record: serde_json::Value = serde_json::from_str(RECORD)?;
    let rows = card_rows(&report);
    for (key, passed) in [("passing", true), ("failing", false)] {
        let mut flown: Vec<&str> = rows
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
        flown.sort_unstable();
        listed.sort_unstable();
        assert_eq!(flown, listed, "{key} rows:\n{md}");
    }
    for (name, residual, _) in &rows {
        let recorded = record["row_residuals"][name.as_str()]
            .as_f64()
            .ok_or_else(|| format!("no recorded residual for {name}"))?;
        // Feet per minute for climbs, knots for the rest.
        let slack = if name.starts_with("climb") { 10.0 } else { 0.5 };
        assert!(
            (residual - recorded).abs() <= slack,
            "{name}: residual {residual:.1}, recorded {recorded:.1}\n{md}"
        );
    }
    Ok(())
}

/// The aircraft standing on its wheels with the engine idling.
fn parked() -> TestResult<Fdm> {
    let package = package()?;
    let files = package.build_jsbsim_resolver()?;
    let (path, model) = package.jsbsim_model()?;
    let mut fdm = Fdm::new()?;
    fdm.load_model(&files, path, model)?;
    for (property, value) in [
        ("ic/terrain-elevation-ft", 0.0),
        ("ic/h-sl-ft", 6.2),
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

fn run(fdm: &mut Fdm, seconds: u32) -> TestResult {
    for _ in 0..seconds * RATE_HZ {
        fdm.run()?;
    }
    Ok(())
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
    } else if kcas < 72.0 {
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
    fdm.set_property(
        "fcs/rudder-cmd-norm",
        (yaw * 6.0 + r * 3.0).clamp(-1.0, 1.0),
    )?;
    let phi = fdm.get_property("attitude/phi-rad")?;
    let p = fdm.get_property("velocities/p-rad_sec")?;
    fdm.set_property("fcs/aileron-cmd-norm", (-phi * 3.0 - p).clamp(-1.0, 1.0))?;
    fdm.run()?;
    Ok(())
}

#[test]
fn a6m2_takes_off_straight_and_moves_its_parts() -> TestResult {
    let mut fdm = parked()?;
    let theta = fdm.get_property("attitude/theta-deg")?;
    assert!((theta - 11.3).abs() < 0.5, "parked pitch {theta:.2} deg");
    assert!(
        fdm.get_property("velocities/vg-fps")? < 0.05,
        "it rolls on its brakes"
    );
    assert!(
        fdm.get_property("systems/door[1]/pos-norm")? > 0.99,
        "cowl flaps stand open on the ground"
    );

    for brake in ["fcs/left-brake-cmd-norm", "fcs/right-brake-cmd-norm"] {
        fdm.set_property(brake, 0.0)?;
    }
    fdm.set_property("fcs/throttle-cmd-norm", 0.97)?;
    let psi0 = fdm.get_property("attitude/psi-rad")?;
    let mut worst_deg: f64 = 0.0;
    let mut airborne = false;
    for _ in 0..40 * RATE_HZ {
        hold(&mut fdm, psi0)?;
        worst_deg = worst_deg.max(turned_deg(&mut fdm, psi0)?.abs());
        airborne = fdm.get_property("position/h-agl-ft")? > 56.0;
        if airborne {
            break;
        }
    }
    // IIS No. 85 p. 5 reports no tendency to ground loop.
    assert!(airborne, "not at 50 ft in 40 s; turned {worst_deg:.0} deg");
    assert!(worst_deg < 10.0, "swung {worst_deg:.0} deg on the run");

    fdm.set_property("gear/gear-cmd-norm", 0.0)?;
    fdm.set_property("systems/hook-cmd-norm", 1.0)?;
    for _ in 0..15 * RATE_HZ {
        hold(&mut fdm, psi0)?;
    }
    for (property, want) in [
        ("gear/gear-pos-norm", 0.0),
        ("systems/door[7]/pos-norm", 1.0),
        ("systems/door[1]/pos-norm", 0.0),
    ] {
        let at = fdm.get_property(property)?;
        assert!(
            (at - want).abs() < 0.01,
            "{property} at {at:.2}, not {want}"
        );
    }
    Ok(())
}
