//! What the engine of `vehicles/c172s` tells from its start on the runway through the climb
//! to cruise.

use glam::DVec3;
use sim_core::{
    Block, ControlInputs, EngineReadout, EngineStartMode, JSBSIM_DEFAULT_PERIOD, JsbsimFdmBlock,
    JsbsimFdmConfig, KinematicInput, StartConditions,
};
use sim_geo::{Geodetic, LocalFrame, ecef_to_geodetic};
use sim_pack::builtin_c172_package;

const STEPS_PER_SECOND: u32 = 120;
const M_PER_FT: f64 = 0.3048;
const KT_PER_M_S: f64 = 1.943_844;
/// The outside temperature at sea level on the standard day, °F.
const STANDARD_DAY_F: f64 = 59.0;
/// Where the wheels stand on the runway.
const ON_THE_RUNWAY_M: f64 = 1.378;
/// Lycoming's operator's manual (60297-12, section 3): the most a head may reach, and what
/// it recommends to stay below in cruise at high power.
const HEAD_LIMIT_F: f64 = 500.0;
const HEAD_HIGH_POWER_F: f64 = 435.0;
/// Lycoming's rating of the IO-360-L2A is 180 hp at this speed.
const RATED_RPM: f64 = 2_700.0;
/// The mixture lever at best power at 4,000 ft.
const LEANED: f64 = 0.765;

#[cfg(test)]
struct Flown {
    block: JsbsimFdmBlock,
    /// The height at the last step in level flight, and the pitch that has held it.
    height_m: f64,
    pitch_bias: f64,
}

#[cfg(test)]
impl Flown {
    fn new(height_m: f64, speed_m_s: f64, warmer_k: f64) -> Self {
        let package = builtin_c172_package().unwrap();
        let files = package.build_jsbsim_resolver().unwrap();
        let (aircraft_path, model) = package.jsbsim_model().unwrap();
        let config = JsbsimFdmConfig {
            resolver: &files,
            aircraft_path,
            model,
            period: JSBSIM_DEFAULT_PERIOD,
            initial: Geodetic::from_degrees(39.1, -75.6, height_m),
            heading_rad: 1.0,
            speed_m_s,
            alpha_rad: 0.0,
            engine_start: EngineStartMode::Running,
        };
        let day = StartConditions {
            isa_temp_offset_k: Some(warmer_k),
            ..StartConditions::default()
        };
        Self {
            block: JsbsimFdmBlock::new_with_start(&config, &day).unwrap(),
            height_m,
            pitch_bias: 0.0,
        }
    }

    fn engine(&self) -> EngineReadout {
        self.block.articulation().gauges.engines[0]
    }

    fn step(&mut self, controls: ControlInputs) {
        self.block.step(&KinematicInput { controls }).unwrap();
    }

    fn on_the_brakes(&mut self, seconds: u32, throttle: f64) {
        let mut controls = self.block.system_controls();
        controls.wheel_brake_norm = 1.0;
        self.block.set_system_controls(controls);
        for _ in 0..seconds * STEPS_PER_SECOND {
            self.step(ControlInputs {
                throttle,
                ..ControlInputs::default()
            });
        }
    }

    /// Wings level at the pitch `wanted`, radians.
    fn hold(&mut self, wanted: f64, throttle: f64) {
        let state = self.block.output();
        let up = LocalFrame::at(&ecef_to_geodetic(state.position_ecef)).up();
        let bank = (-(state.attitude * DVec3::Y).dot(up)).asin();
        let pitch = state.forward_ecef().dot(up).asin();
        let rate = state.angular_rate_body;
        self.step(ControlInputs {
            roll: -2.0 * bank - 0.5 * rate.x,
            pitch: 2.0 * (wanted - pitch) - 0.5 * rate.y,
            yaw: 0.0,
            throttle,
        });
    }

    fn height_and_speed(&self) -> (f64, f64) {
        let state = self.block.output();
        let height_m = ecef_to_geodetic(state.position_ecef).height_m;
        (height_m, state.velocity_ecef.length() * KT_PER_M_S)
    }

    /// Climbs at full throttle and about 75 kt until `height_m`. Tells the hottest head on
    /// the way, once the block's untrimmed start in the air has worn off.
    fn climb_to(&mut self, height_m: f64) -> f64 {
        let mut hottest = 0.0_f64;
        for step in 0..1_200 * STEPS_PER_SECOND {
            let (height, speed_kt) = self.height_and_speed();
            if height >= height_m {
                return hottest;
            }
            self.hold(0.12 + 0.01 * (speed_kt - 76.0), 1.0);
            if step >= 120 * STEPS_PER_SECOND {
                hottest = hottest.max(self.engine().cht_deg_f);
            }
        }
        panic!("still under {height_m} m after 20 minutes");
    }

    /// One step towards level flight at `height_m`.
    fn level(&mut self, height_m: f64, throttle: f64) {
        let (height, _) = self.height_and_speed();
        let climb = (height - self.height_m) * f64::from(STEPS_PER_SECOND);
        self.height_m = height;
        let off = height_m - height;
        self.pitch_bias += (off * 2e-6 - climb * 2e-5).clamp(-1e-4, 1e-4);
        let wanted = (off * 0.002 - climb * 0.01).clamp(-0.15, 0.15) + self.pitch_bias;
        self.hold(wanted, throttle);
    }

    /// Level flight at `height_m` with the engine held at `rpm`; the throttle that holds it.
    fn cruise(&mut self, height_m: f64, rpm: f64, seconds: u32) -> f64 {
        let mut throttle = 0.8;
        self.height_m = self.height_and_speed().0;
        for _ in 0..seconds * STEPS_PER_SECOND {
            throttle = (throttle + (rpm - self.engine().rpm) * 2e-6).clamp(0.0, 1.0);
            self.level(height_m, throttle);
        }
        throttle
    }
}

/// An aircraft placed on the runway with its engine running has only just been started.
#[test]
fn an_engine_just_started_is_as_warm_as_the_air() {
    let mut started = Flown::new(ON_THE_RUNWAY_M, 0.0, 0.0);
    let at_once = started.engine();
    started.on_the_brakes(1, 0.0);
    for engine in [at_once, started.engine()] {
        assert!(engine.running);
        for told in [engine.cht_deg_f, engine.oil_temp_deg_f] {
            assert!((told - STANDARD_DAY_F).abs() < 10.0, "{told} °F");
        }
    }

    started.on_the_brakes(600, 0.2);
    let idling = started.engine();
    let (head, oil) = (idling.cht_deg_f, idling.oil_temp_deg_f);
    assert!((150.0..HEAD_HIGH_POWER_F).contains(&head), "{head} °F");
    assert!((90.0..200.0).contains(&oil), "{oil} °F after ten minutes");
}

/// From the runway to 4,000 ft at the best rate, and there at 75 % of the engine's power.
#[test]
fn the_heads_are_warm_in_the_climb_and_cooler_in_cruise() {
    let level_m = 4_000.0 * M_PER_FT;
    let mut flown = Flown::new(100.0, 39.0, 0.0);
    let hottest = flown.climb_to(level_m);
    assert!(
        (330.0..HEAD_HIGH_POWER_F).contains(&hottest),
        "{hottest} °F"
    );
    let climbing = flown.engine().oil_temp_deg_f;
    assert!((165.0..245.0).contains(&climbing), "{climbing} °F of oil");

    let mut controls = flown.block.system_controls();
    controls.mixture_norm = LEANED;
    flown.block.set_system_controls(controls);
    flown.cruise(level_m, 2_600.0, 900);
    let engine = flown.engine();
    let share = engine.power_hp / 180.0;
    assert!((0.70..0.80).contains(&share), "{share} of the power");
    let (head, oil) = (engine.cht_deg_f, engine.oil_temp_deg_f);
    assert!((300.0..400.0).contains(&head), "{head} °F in cruise");
    assert!(head < hottest, "{head} °F after {hottest} °F");
    assert!((165.0..=220.0).contains(&oil), "{oil} °F of oil");
}

/// The propeller's pitch is fixed. It keeps the engine well under its rated speed on the
/// brakes and in the climb. Full throttle passes the rating in level flight, once the
/// aircraft is faster than the handbook's cruise at 77 % of the power (Figure 5-8: 118 KTAS
/// at 2,000 ft), and there the throttle holds it, as a pilot must.
#[test]
fn full_throttle_passes_the_rated_speed_only_in_fast_level_flight() {
    let mut parked = Flown::new(ON_THE_RUNWAY_M, 0.0, 0.0);
    parked.on_the_brakes(20, 1.0);
    let on_the_brakes = parked.engine().rpm;
    assert!(
        (2_300.0..=2_400.0).contains(&on_the_brakes),
        "{on_the_brakes} rpm"
    );

    let level_m = 2_000.0 * M_PER_FT;
    let mut flown = Flown::new(100.0, 39.0, 0.0);
    flown.climb_to(level_m);
    let climbing = flown.engine().rpm;
    assert!(climbing < RATED_RPM - 200.0, "{climbing} rpm");

    let passes = (0..300 * STEPS_PER_SECOND).find_map(|_| {
        flown.level(level_m, 1.0);
        (flown.engine().rpm > RATED_RPM).then(|| flown.height_and_speed().1)
    });
    let speed_kt = passes.expect("full throttle passes the rating");
    assert!(speed_kt > 118.0, "it is passed at {speed_kt} KTAS");

    let throttle = flown.cruise(level_m, RATED_RPM, 300);
    let held = flown.engine().rpm;
    assert!((held - RATED_RPM).abs() < 10.0, "{held} rpm");
    assert!(throttle < 0.99, "{throttle} of the throttle");
}

/// 100 °F at sea level, the day the certification rules ask an engine's cooling for.
#[test]
fn the_climb_on_a_hot_day_stays_under_the_limit() {
    let mut flown = Flown::new(100.0, 40.0, 22.8);
    let hottest = flown.climb_to(6_000.0 * M_PER_FT);
    assert!(
        (HEAD_HIGH_POWER_F - 30.0..HEAD_LIMIT_F).contains(&hottest),
        "{hottest} °F"
    );
    let oil = flown.engine().oil_temp_deg_f;
    assert!(oil < 245.0, "{oil} °F of oil");
}

/// An aircraft that starts in trimmed flight has been flying: its engine is as warm as the
/// flight has made it, and stays so.
#[test]
fn an_engine_trimmed_in_flight_is_as_warm_as_the_flight_makes_it() {
    let mut flown = Flown::new(1_000.0, 55.0, 0.0);
    let hands = flown.block.trim_level_flight().unwrap();
    let trimmed = flown.engine();
    for _ in 0..60 * STEPS_PER_SECOND {
        flown.step(hands);
    }
    let later = flown.engine();
    let (head, oil) = (trimmed.cht_deg_f, trimmed.oil_temp_deg_f);
    assert!((250.0..HEAD_HIGH_POWER_F).contains(&head), "{head} °F");
    assert!((130.0..=220.0).contains(&oil), "{oil} °F of oil");
    for (then, now) in [(head, later.cht_deg_f), (oil, later.oil_temp_deg_f)] {
        assert!((then - now).abs() < 15.0, "{then} °F, then {now} °F");
    }
}

/// Without fuel the engine cools down, slowly while the aircraft stands.
#[test]
fn a_stopped_engine_cools_down() {
    let mut flown = Flown::new(ON_THE_RUNWAY_M, 0.0, 0.0);
    flown.on_the_brakes(300, 0.3);
    let warm = flown.engine();
    let mut controls = flown.block.system_controls();
    controls.mixture_norm = 0.0;
    flown.block.set_system_controls(controls);
    flown.on_the_brakes(60, 0.0);
    let stopped = flown.engine();
    flown.on_the_brakes(600, 0.0);
    let cold = flown.engine();
    assert!(warm.running && !stopped.running);
    let heads = [warm, stopped, cold].map(|engine| engine.cht_deg_f);
    let [first, second, third] = heads;
    assert!(first > second && second > third, "{heads:?} °F");
    assert!(
        second > 0.7 * first,
        "{heads:?} °F: a minute cools it little"
    );
    assert!(third > STANDARD_DAY_F, "{heads:?} °F");
}
