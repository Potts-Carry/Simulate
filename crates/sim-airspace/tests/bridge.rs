//! Live episode parity including native step changes, reset and fork.
#![cfg(feature = "episode-bridge")]

use sim_airspace::{AirspaceEnv, Cruise, Error, Scenario, Stick, TickSpan};
use sim_core::ControlInputs;
use sim_scenario::{EpisodeConfig, EpisodeEnv};

fn scenario() -> Result<Scenario, Error> {
    let mut spec = Scenario::two_flights()?;
    spec.horizon_s = 2;
    spec.step_ms = 25;
    spec.delivery_delay_ms = 40;
    spec.cruise = Some(Cruise {
        aircraft_id: "cruise".into(),
        start_jitter_m: 18.0,
        controls: vec![
            Stick {
                from_step: 0,
                roll: 0.0,
                pitch: 0.0,
                yaw: 0.0,
                throttle: 0.3,
            },
            Stick {
                from_step: 4,
                roll: 0.25,
                pitch: -0.1,
                yaw: 0.05,
                throttle: 0.4,
            },
        ],
    });
    Ok(spec)
}

#[test]
fn fixed_wing_follows_direct_episode_on_the_same_ticks() -> Result<(), Error> {
    let mut direct = EpisodeEnv::new(EpisodeConfig {
        start_jitter_m: 18.0,
        ..EpisodeConfig::default()
    })?;
    let mut env = AirspaceEnv::new(scenario()?)?;
    env.reset(77)?;
    let initial = direct.reset(77)?;
    assert_eq!(env.episode_truth(), Some(initial));
    assert_eq!(
        env.scenario().period(),
        TickSpan::from_ticks(3 * direct.period().ticks())
    );
    let mut expected = initial;
    for decision in 0..8 {
        for _ in 0..3 {
            let controls = if expected.step < 4 {
                ControlInputs {
                    throttle: 0.3,
                    ..ControlInputs::default()
                }
            } else {
                ControlInputs {
                    roll: 0.25,
                    pitch: -0.1,
                    yaw: 0.05,
                    throttle: 0.4,
                }
            };
            expected = direct.step(controls)?.observation;
        }
        let step = env.step(&[])?;
        assert_eq!(step.at, expected.now);
        assert_eq!(env.episode_truth(), Some(expected));
        let cruise = env.truth().aircraft.last().ok_or(Error::Replay)?;
        assert_eq!(
            cruise.position_ecef_m,
            expected.vehicle.position_ecef.to_array()
        );
        assert_eq!(
            cruise.velocity_ecef_mps,
            expected.vehicle.velocity_ecef.to_array()
        );
        if decision == 1 {
            let report = step.observation.motion.last().ok_or(Error::Replay)?;
            assert_eq!(report.entity_id, "cruise");
            assert!(report.valid);
            assert_eq!(
                report.value.position_ecef_m,
                Some(initial.vehicle.position_ecef.to_array())
            );
        }
        let public = serde_json::to_string(&step.observation)?;
        for hidden in [
            "attitude_xyzw",
            "agl_m",
            "controls",
            "angular_rate",
            "atmosphere",
        ] {
            assert!(!public.contains(hidden));
        }
    }
    let saved = env.snapshot()?;
    let mut child = AirspaceEnv::fork(&saved)?;
    let next = env.step(&[])?;
    assert_eq!(child.step(&[])?, next);
    let same = env.episode_truth();
    assert_eq!(same, child.episode_truth());
    env.restore(&saved)?;
    assert_eq!(env.episode_truth(), Some(expected));
    assert_eq!(env.step(&[])?, next);
    assert_eq!(env.episode_truth(), same);
    let mut log = Vec::new();
    child.export_jsonl(&mut log)?;
    let replay = AirspaceEnv::replay_jsonl(log.as_slice())?;
    assert_eq!(replay.episode_truth(), same);
    assert_eq!(replay.state_digest()?, child.state_digest()?);
    Ok(())
}

#[test]
fn no_background_id_count_or_model_leaks_before_delivery() -> Result<(), Error> {
    let mut spec = scenario()?;
    let mut live = AirspaceEnv::new(spec.clone())?;
    spec.cruise = None;
    let mut scheduled_only = AirspaceEnv::new(spec)?;
    assert_eq!(live.observe(), scheduled_only.observe());
    assert_eq!(live.step(&[])?, scheduled_only.step(&[])?);
    assert_ne!(
        live.step(&[])?.observation,
        scheduled_only.step(&[])?.observation
    );
    Ok(())
}

#[test]
fn rejects_misaligned_decisions_wrong_epoch_and_nonfinite_controls() -> Result<(), Error> {
    let mut spec = scenario()?;
    spec.step_ms = 10;
    assert!(matches!(AirspaceEnv::new(spec), Err(Error::Invalid(_))));
    let mut spec = scenario()?;
    spec.start_utc_unix_s -= 1;
    assert!(matches!(AirspaceEnv::new(spec), Err(Error::Invalid(_))));
    let mut spec = scenario()?;
    let episode = spec.cruise.as_mut().ok_or(Error::Replay)?;
    episode.controls.first_mut().ok_or(Error::Replay)?.pitch = f64::NAN;
    assert!(matches!(AirspaceEnv::new(spec), Err(Error::NonFinite(_))));
    Ok(())
}

#[test]
fn native_termination_stops_the_whole_world_before_the_next_decision() -> Result<(), Error> {
    let mut spec = Scenario::two_flights()?;
    let descent = Stick {
        from_step: 0,
        roll: 0.0,
        pitch: -1.0,
        yaw: 0.0,
        throttle: 1.0,
    };
    spec.cruise = Some(Cruise {
        aircraft_id: "episode".into(),
        start_jitter_m: 0.0,
        controls: vec![
            descent,
            Stick {
                from_step: 530,
                pitch: 0.0,
                ..descent
            },
        ],
    });
    let mut env = AirspaceEnv::new(spec)?;
    let mut direct = EpisodeEnv::new(EpisodeConfig::default())?;
    direct.reset(0)?;
    let mut last = None;
    for n in 0..3600 {
        let step = direct.step(ControlInputs {
            throttle: 1.0,
            pitch: if n < 530 { -1.0 } else { 0.0 },
            ..ControlInputs::default()
        })?;
        if step.terminated {
            last = Some(step.observation);
            break;
        }
    }
    let stop = last.ok_or(Error::Invalid("profile did not reach the ground"))?;
    let step = env.step(&[])?;
    assert_eq!(env.episode_truth(), Some(stop));
    assert_eq!(step.at, stop.now);
    assert_eq!(
        step.reason,
        Some(sim_airspace::StopReason::EpisodeTerminated)
    );
    assert!(step.events.iter().all(|event| event.at <= step.at));
    assert!(matches!(env.step(&[]), Err(Error::Finished)));
    Ok(())
}
