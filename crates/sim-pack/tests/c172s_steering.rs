//! Wheel-angle authority for the optional 172S nosewheel linkage.
use sim_core::{
    Block, ControlInputs, EngineStartMode, JSBSIM_DEFAULT_PERIOD, JsbsimFdmBlock, JsbsimFdmConfig,
    KinematicInput,
};
use sim_geo::Geodetic;
use sim_pack::builtin_c172s_package;

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
const ANGLE: &str = "fcs/steer-pos-deg";
fn ground() -> Result<JsbsimFdmBlock> {
    let package = builtin_c172s_package()?;
    let files = package.build_jsbsim_resolver()?;
    let (aircraft_path, model) = package.jsbsim_model()?;
    let mut block = JsbsimFdmBlock::new(&JsbsimFdmConfig {
        resolver: &files,
        aircraft_path,
        model,
        period: JSBSIM_DEFAULT_PERIOD,
        // Same ground fixture as the 172S engine card.
        initial: Geodetic::from_degrees(39.1, -75.6, 1.378),
        heading_rad: 1.,
        speed_m_s: 0.,
        alpha_rad: 0.,
        engine_start: EngineStartMode::Running,
    })?;
    for _ in 0..360 {
        block.step(&input(0.))?;
    }
    Ok(block)
}

fn input(yaw: f64) -> KinematicInput {
    KinematicInput {
        controls: ControlInputs {
            yaw,
            throttle: 0.35,
            ..Default::default()
        },
    }
}

#[test]
fn nosewheel_authority_returns_to_pedals() -> Result {
    let mut block = ground()?;
    let read = [ANGLE.to_owned()];
    let set = ["systems/nosewheel-linked", "systems/nosewheel-deg"].map(String::from);
    block.wire(&read, &set)?;
    // 172S POH, section 7, PDF 174. The linkage reports actual degrees,
    // including the effect of differential braking.
    for (pedal, linked, angle, expected) in [
        (1., 0., -30., 10.),
        (-1., 0., 30., -10.),
        (-1., 1., 10., 10.),
        (1., 1., -30., -30.),
        (1., 1., 0., 0.),
        (-1., 1., 45., 30.),
        (-1., 1., -45., -30.),
        (0.5, 0., 30., 5.),
    ] {
        block.hold_wired(&[Some(linked), Some(angle)])?;
        block.step(&input(pedal))?;
        let wheel = *block.wired().first().ok_or("missing nosewheel")?;
        assert!(
            (wheel - expected).abs() < 1e-10,
            "pedal {pedal}, linked {linked}, angle {angle}, wheel {wheel}"
        );
    }
    Ok(())
}

#[test]
fn linked_wheel_changes_the_ground_track() -> Result {
    let mut block = ground()?;
    block.wire(
        &[],
        &["systems/nosewheel-linked", "systems/nosewheel-deg"].map(String::from),
    )?;
    let start = block.snapshot();
    let mut track = |angle: f64| -> Result<_> {
        block.try_restore(&start)?;
        block.hold_wired(&[Some(1.), Some(angle)])?;
        for _ in 0..600 {
            block.step(&input(0.))?;
        }
        Ok(block.output().position_ecef)
    };
    let left = track(-30.)?;
    let right = track(30.)?;
    assert!(left.distance(right) > 0.1);
    Ok(())
}
