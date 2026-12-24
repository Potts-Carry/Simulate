//! How the WP-3D swings in yaw after a kick of the rudder, and what the yaw damper of its
//! automatic flight control system does about it.

use nalgebra::{SMatrix, SVector};
use sim_core::{
    Block, ControlInputs, EngineStartMode, JSBSIM_DEFAULT_PERIOD, JsbsimFdmBlock, JsbsimFdmConfig,
    KinematicInput, SystemControls,
};
use sim_geo::{Geodetic, LocalFrame, ecef_to_geodetic};
use sim_pack::builtin_wp3d_package;

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;

/// Height and speed from the approach to a fast cruise.
const ENVELOPE: [[f64; 2]; 4] = [
    [300.0, 80.0],
    [3_048.0, 120.0],
    [3_048.0, 150.0],
    [6_500.0, 165.0],
];

/// The Orion trimmed in level flight, and the controls that hold it there.
fn cruising(
    [height_m, speed_m_s]: [f64; 2],
    damped: bool,
) -> Outcome<(JsbsimFdmBlock, ControlInputs)> {
    let package = builtin_wp3d_package()?;
    let files = package.build_jsbsim_resolver()?;
    let (aircraft_path, model) = package.jsbsim_model()?;
    let mut block = JsbsimFdmBlock::new(&JsbsimFdmConfig {
        resolver: &files,
        aircraft_path,
        model,
        period: JSBSIM_DEFAULT_PERIOD,
        initial: Geodetic::from_degrees(27.9889, -82.0186, height_m),
        heading_rad: 0.0,
        speed_m_s,
        alpha_rad: 0.03,
        engine_start: EngineStartMode::Running,
    })?;
    block.set_system_controls(SystemControls {
        gear_down: false,
        yaw_damper: damped,
        ..SystemControls::running_defaults()
    });
    let trim = block.trim_level_flight()?;
    Ok((block, trim))
}

fn dt_s() -> f64 {
    JSBSIM_DEFAULT_PERIOD.as_seconds()
}

fn steps(seconds: f64) -> u32 {
    (seconds / dt_s()) as u32
}

/// Rudder that sets the aircraft swinging: a second to one side, a second to the other.
fn doublet(t_s: f64) -> f64 {
    match t_s {
        t if t < 1.0 => 0.2,
        t if t < 2.0 => -0.2,
        _ => 0.0,
    }
}

/// Angle by which the air comes from the right of the nose, radians.
fn sideslip(block: &JsbsimFdmBlock) -> f64 {
    let state = block.output();
    let through_air = state.attitude.inverse() * state.velocity_ecef;
    through_air.y.atan2(through_air.x)
}

/// Aileron of a pilot who holds the aircraft at `bank_rad` to the right.
fn aileron(block: &JsbsimFdmBlock, bank_rad: f64) -> f64 {
    let [bank, _] = bank_and_heading(block);
    let roll_rate = block.output().angular_rate_body.x;
    (1.5 * (bank_rad - bank) - roll_rate).clamp(-1.0, 1.0)
}

/// Sideslip, roll rate, yaw rate and bank, and the yaw rate as the damper's washout hands it
/// on: all that the sideways motion of the aircraft and its damper depends on.
type Sideways = SVector<f64, 5>;

/// Seconds between the samples that the motion is fitted to.
const SAMPLE_S: f64 = 0.1;
/// Break frequency of the washout in the flight controls, radians per second.
const WASHOUT_RAD_S: f64 = 0.25;

/// The motion after a kick of the rudder, hands off.
fn sideways_motion(block: &mut JsbsimFdmBlock, trim: ControlInputs) -> Outcome<Vec<Sideways>> {
    let mut track = Vec::new();
    let (mut washed, mut last_rate) = (0.0, 0.0);
    let every = steps(SAMPLE_S);
    for step in 0..steps(16.0) {
        let t_s = f64::from(step) * dt_s();
        let controls = ControlInputs {
            yaw: trim.yaw + 0.5 * doublet(t_s),
            ..trim
        };
        block.step(&KinematicInput { controls })?;
        let rate = block.output().angular_rate_body;
        washed = (washed + rate.z - last_rate) / (1.0 + WASHOUT_RAD_S * dt_s());
        last_rate = rate.z;
        if t_s >= 2.0 && step % every == 0 {
            let [bank, _] = bank_and_heading(block);
            track.push(Sideways::new(sideslip(block), rate.x, rate.z, bank, washed));
        }
    }
    Ok(track)
}

/// Damping ratio of the fastest mode that swings: the Dutch roll.
///
/// The linear motion that fits `track` best gives every mode by itself, so neither the slow
/// spiral nor the drift back from the kick passes for damping.
fn dutch_roll_damping(track: &[Sideways]) -> Outcome<f64> {
    let (mut now, mut next) = (SMatrix::<f64, 5, 5>::zeros(), SMatrix::<f64, 5, 5>::zeros());
    for (was, is) in track.iter().zip(track.iter().skip(1)) {
        now += was * was.transpose();
        next += is * was.transpose();
    }
    let step = next * now.try_inverse().ok_or("the motion shows too few modes")?;
    step.complex_eigenvalues()
        .iter()
        .map(|per_sample| per_sample.ln() / SAMPLE_S)
        .max_by(|a, b| a.im.total_cmp(&b.im))
        .filter(|mode| mode.im > 0.1)
        .map(|mode| -mode.re / mode.norm())
        .ok_or_else(|| "nothing swings".into())
}

/// Bank to the right and heading, radians.
fn bank_and_heading(block: &JsbsimFdmBlock) -> [f64; 2] {
    let state = block.output();
    let frame = LocalFrame::at(&ecef_to_geodetic(state.position_ecef));
    let ned = |body| frame.ecef_to_ned_vector(state.attitude * body);
    let (nose, right, down) = (
        ned(glam::DVec3::X),
        ned(glam::DVec3::Y),
        ned(glam::DVec3::Z),
    );
    [right.z.atan2(down.z), nose.y.atan2(nose.x)]
}

#[test]
fn the_damper_stops_a_swing_that_the_bare_airframe_keeps_up() -> Outcome<()> {
    for point in ENVELOPE {
        let ratio = |damped| -> Outcome<f64> {
            let (mut block, trim) = cruising(point, damped)?;
            dutch_roll_damping(&sideways_motion(&mut block, trim)?)
        };
        let (bare, damped) = (ratio(false)?, ratio(true)?);
        assert!(bare < 0.20, "{point:?}: {bare:.3} without the damper");
        assert!(damped > 0.30, "{point:?}: {damped:.3} with it");
    }
    Ok(())
}

/// Heading change over the last 20 s of a minute at 20 degrees of bank.
fn turned(damped: bool) -> Outcome<f64> {
    let (mut block, trim) = cruising(ENVELOPE[1], damped)?;
    let mut start = 0.0;
    for step in 0..steps(60.0) {
        if step == steps(40.0) {
            start = bank_and_heading(&block)[1];
        }
        let pitch_rate = block.output().angular_rate_body.y;
        let controls = ControlInputs {
            roll: aileron(&block, 20.0_f64.to_radians()),
            pitch: (trim.pitch + 0.05 - 0.6 * pitch_rate).clamp(-1.0, 1.0),
            ..trim
        };
        block.step(&KinematicInput { controls })?;
    }
    Ok((bank_and_heading(&block)[1] - start).rem_euclid(std::f64::consts::TAU))
}

#[test]
fn a_steady_turn_goes_on_as_if_there_were_no_damper() -> Outcome<()> {
    let (bare, damped) = (turned(false)?, turned(true)?);
    assert!(bare > 0.2, "{bare:.3} rad is no turn");
    assert!(
        (damped - bare).abs() < 0.03 * bare,
        "{damped:.3} rad against {bare:.3}"
    );
    Ok(())
}

/// Sideslip that a rudder held for 40 s has brought about, wings level: what a pilot does
/// against a dead engine.
fn held_slip(damped: bool) -> Outcome<f64> {
    let (mut block, trim) = cruising(ENVELOPE[1], damped)?;
    for _ in 0..steps(40.0) {
        let controls = ControlInputs {
            yaw: trim.yaw + 0.2,
            roll: aileron(&block, 0.0),
            ..trim
        };
        block.step(&KinematicInput { controls })?;
    }
    Ok(sideslip(&block))
}

#[test]
fn a_held_rudder_keeps_its_whole_effect() -> Outcome<()> {
    let (bare, damped) = (held_slip(false)?, held_slip(true)?);
    assert!(bare.abs() > 0.02, "{bare:.4} rad is no sideslip");
    assert!(
        (damped - bare).abs() < 0.03 * bare.abs(),
        "{damped:.4} rad against {bare:.4}"
    );
    Ok(())
}

#[test]
fn a_flight_taken_up_again_in_mid_swing_goes_on_bit_for_bit() -> Outcome<()> {
    let (mut block, trim) = cruising(ENVELOPE[1], true)?;
    for step in 0..steps(2.5) {
        let controls = ControlInputs {
            yaw: trim.yaw + doublet(f64::from(step) * dt_s()),
            ..trim
        };
        block.step(&KinematicInput { controls })?;
    }
    let kept = block.snapshot();
    let mut fly_on = || -> Outcome<_> {
        for _ in 0..steps(5.0) {
            block.step(&KinematicInput { controls: trim })?;
        }
        let end = block.output();
        block.restore(&kept);
        Ok(end)
    };
    assert_eq!(fly_on()?, fly_on()?);
    Ok(())
}

/// On its wheels the aircraft steers with the pedals alone.
#[test]
fn on_the_ground_the_rudder_is_the_pilots() -> Outcome<()> {
    use jsbsim::{Fdm, LoadOptions};
    let package = builtin_wp3d_package()?;
    let files = package.build_jsbsim_resolver()?;
    let (aircraft_dir, model_name) = package.jsbsim_model()?;
    let mut fdm = Fdm::with_options(LoadOptions::new().with_strict(true))?;
    fdm.set_dt(dt_s());
    fdm.load_model(&files, aircraft_dir, model_name)?;
    fdm.set_property("ic/h-agl-ft", 9.5)?;
    fdm.set_property("ic/u-fps", 30.0)?;
    fdm.run_ic()?;
    fdm.set_property("fcs/yaw-damper-cmd-norm", 1.0)?;
    fdm.set_property("fcs/rudder-cmd-norm", 0.3)?;
    for _ in 0..steps(4.0) {
        fdm.run()?;
    }
    let read = |fdm: &mut Fdm, path: &str| fdm.get_property(path);
    let wheels = read(&mut fdm, "gear/unit[1]/WOW")? + read(&mut fdm, "gear/unit[2]/WOW")?;
    assert!(wheels > 1.5, "both main wheels carry weight");
    let asked = read(&mut fdm, "fcs/yaw-damper-demand")?;
    assert!(asked.abs() > 0.01, "the taxiing turn swings it: {asked}");
    let rudder = read(&mut fdm, "fcs/rudder-pos-rad")?;
    assert!((rudder - 0.3 * 0.4887).abs() < 1e-9, "{rudder}");
    Ok(())
}
