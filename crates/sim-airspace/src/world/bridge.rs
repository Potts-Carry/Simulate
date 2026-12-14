//! Optional background traffic. Only the motion reporter can publish position
//! and velocity. EpisodeObservation itself stays on the evaluator side.

use std::sync::Mutex;

use sim_core::ControlInputs;
use sim_scenario::{
    EpisodeConfig, EpisodeEnv, EpisodeObservation, EpisodeSnapshot, ScenarioProfile,
};

use crate::{AircraftTruth, Cruise, EpisodeTruth, Error, Phase, Scenario, SimInstant};

pub(super) struct Bridge {
    // EpisodeEnv can move between threads but cannot be borrowed concurrently.
    // Only snapshot() needs shared access. Stepping owns the world exclusively.
    live: Mutex<EpisodeEnv>,
    config: Cruise,
    current: EpisodeObservation,
}

impl Bridge {
    pub(super) fn new(spec: &Scenario, seed: u64) -> Result<Option<Self>, Error> {
        let Some(config) = &spec.cruise else {
            return Ok(None);
        };
        let profile = ScenarioProfile::CorridorNominalCruise;
        if spec.start_utc_unix_s as f64 != profile.start_utc_unix_s() {
            return Err(Error::Invalid(
                "cruise requires its scenario profile's UTC anchor",
            ));
        }
        let mut live = EpisodeEnv::new(EpisodeConfig {
            profile,
            start_jitter_m: config.start_jitter_m,
            max_steps: u64::MAX,
            ..EpisodeConfig::default()
        })?;
        if !spec
            .period()
            .ticks_u128()
            .is_multiple_of(live.period().ticks_u128())
        {
            return Err(Error::Invalid(
                "decision period must contain whole native episode steps",
            ));
        }
        let current = live.reset(seed)?;
        Ok(Some(Self {
            live: Mutex::new(live),
            current,
            config: config.clone(),
        }))
    }

    pub(super) fn snapshot(&self) -> Result<EpisodeSnapshot, Error> {
        self.live
            .lock()
            .map_err(|_| Error::Invalid("episode unavailable"))?
            .snapshot()
            .ok_or(Error::IncompatibleSnapshot)
    }

    pub(super) fn resume(
        spec: &Scenario,
        seed: u64,
        snapshot: Option<&EpisodeSnapshot>,
    ) -> Result<Option<Self>, Error> {
        match (Self::new(spec, seed)?, snapshot) {
            (None, None) => Ok(None),
            (Some(mut bridge), Some(saved)) => {
                let live = bridge
                    .live
                    .get_mut()
                    .map_err(|_| Error::Invalid("episode unavailable"))?;
                live.restore(saved)?;
                bridge.current = live.observation()?;
                Ok(Some(bridge))
            }
            _ => Err(Error::IncompatibleSnapshot),
        }
    }

    // A terminal native step can shorten the final decision interval. Do
    // not integrate past it or publish pad operations at a later instant.
    pub(super) fn advance(&mut self, end: SimInstant) -> Result<Option<SimInstant>, Error> {
        let live = self
            .live
            .get_mut()
            .map_err(|_| Error::Invalid("episode unavailable"))?;
        while self.current.now < end {
            let count = self
                .config
                .controls
                .partition_point(|c| c.from_step <= self.current.step);
            let controls = count
                .checked_sub(1)
                .and_then(|i| self.config.controls.get(i))
                .map(|c| ControlInputs {
                    roll: c.roll,
                    pitch: c.pitch,
                    yaw: c.yaw,
                    throttle: c.throttle,
                })
                .unwrap_or_default();
            let step = live.step(controls)?;
            self.current = step.observation;
            if step.terminated {
                return Ok(Some(self.current.now));
            }
        }
        Ok(None)
    }

    pub(super) fn truth(&self) -> AircraftTruth {
        let state = self.current.vehicle;
        let stick = self.current.controls;
        AircraftTruth {
            aircraft_id: self.config.aircraft_id.clone(),
            phase: if self.current.agl_m.is_some_and(|agl| agl <= 0.0) {
                Phase::Arrived
            } else {
                Phase::Airborne
            },
            position_ecef_m: state.position_ecef.to_array(),
            velocity_ecef_mps: state.velocity_ecef.to_array(),
            episode: Some(EpisodeTruth {
                step: self.current.step,
                attitude_xyzw: state.attitude.to_array(),
                angular_rate_body_rad_s: state.angular_rate_body.to_array(),
                controls: [stick.roll, stick.pitch, stick.yaw, stick.throttle],
            }),
        }
    }
}

impl super::AirspaceEnv {
    /// Native evaluator view for parity checks. Never supplied to a dispatch policy.
    #[must_use]
    pub fn episode_truth(&self) -> Option<EpisodeObservation> {
        self.bridge.as_ref().map(|bridge| bridge.current)
    }
}
