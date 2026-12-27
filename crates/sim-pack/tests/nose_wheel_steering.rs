//! The pedal that is pressed is the side to which the aircraft turns on the ground.
use sim_core::{
    Block, ControlInputs, EngineStartMode, JSBSIM_DEFAULT_PERIOD, JsbsimFdmBlock, JsbsimFdmConfig,
    KinematicInput,
};
use sim_geo::Geodetic;
use sim_pack::{
    LoadedSyspack, builtin_c172p_package, builtin_c172s_package, builtin_longitude_package,
    builtin_wp3d_package,
};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

/// The yaw rate after two seconds of `pedal` in a roll at taxi speed, right positive, and the
/// angle of the nose wheel.
fn taxi(package: &LoadedSyspack, height_m: f64, pedal: f64) -> Result<(f64, f64)> {
    let files = package.build_jsbsim_resolver()?;
    let (aircraft_path, model) = package.jsbsim_model()?;
    let mut block = JsbsimFdmBlock::new(&JsbsimFdmConfig {
        resolver: &files,
        aircraft_path,
        model,
        period: JSBSIM_DEFAULT_PERIOD,
        initial: Geodetic::from_degrees(39.1, -75.6, height_m),
        heading_rad: 1.,
        speed_m_s: 6.,
        alpha_rad: 0.,
        engine_start: EngineStartMode::Running,
    })?;
    let mut roll = |yaw: f64| -> Result {
        for _ in 0..240 {
            block.step(&KinematicInput {
                controls: ControlInputs {
                    yaw,
                    ..Default::default()
                },
            })?;
        }
        Ok(())
    };
    roll(0.)?;
    roll(pedal)?;
    Ok((
        block.output().angular_rate_body.z,
        block.articulation().nosewheel_steer_rad,
    ))
}

#[test]
fn the_nose_goes_to_the_side_of_the_pedal() -> Result {
    for (name, package, height_m) in [
        ("c172s", builtin_c172s_package()?, 1.4),
        ("c172p", builtin_c172p_package()?, 1.4),
        ("longitude", builtin_longitude_package()?, 2.3),
        ("wp3d", builtin_wp3d_package()?, 2.9),
    ] {
        for pedal in [-0.3, 0.3] {
            let (yaw_rate, wheel) = taxi(&package, height_m, pedal)?;
            assert!(
                yaw_rate * pedal > 0.003 && wheel * pedal > 0.,
                "{name}: pedal {pedal}, yaw rate {yaw_rate:.4} rad/s, nose wheel {wheel:.3} rad"
            );
        }
    }
    Ok(())
}
