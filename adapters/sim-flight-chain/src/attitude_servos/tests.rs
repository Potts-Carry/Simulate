//! The servos on the Cessna 172 in flight. The bounds say that the attitude is flown; they
//! are not the tuning's.

use sim_atmosphere::GeoidStandardAtmosphere;
use sim_avionics_bay::YokeButtons;
use sim_core::ControlInputs;
use sim_geo::{Geodetic, LocalFrame, UtcTime, ecef_to_geodetic};

use super::*;
use crate::{
    C172_PITCH_SERVO_HOLDS, C172_RATE_HZ, C172Setup, SharedAir, VehicleId, c172_board,
    c172_sensor_suite,
};

/// Cycles of the flight controller between two demands.
const CYCLES: u64 = 5;
const STEP_S: f64 = CYCLES as f64 / C172_RATE_HZ as f64;

struct Flown {
    board: C172Board,
    servos: AttitudeServos,
    hands: ControlInputs,
}

impl Flown {
    /// In trimmed flight, the flight controller ready.
    fn new() -> Self {
        let origin = Geodetic::from_degrees(39.1582, -75.5244, 15.0);
        let setup = C172Setup {
            vehicle: VehicleId::new(1),
            origin,
            position: Geodetic {
                height_m: 1_000.0,
                ..origin
            },
            heading_rad: 0.0,
            speed_m_s: 55.0,
            utc: UtcTime::from_unix_seconds(1_783_000_000.0),
            decimal_year: 2026.5,
            seed: 7,
        };
        let suite = c172_sensor_suite(2026.5, 7);
        let board = c172_board(
            &setup,
            &suite,
            SharedAir::new(GeoidStandardAtmosphere::new()),
        )
        .unwrap();
        let hands = board.airframe().trim();
        let mut flown = Self {
            board,
            servos: AttitudeServos::default(),
            hands,
        };
        flown.fly(10.0, &ServoDemand::default());
        assert!(flown.can_engage());
        flown
    }

    /// Whether every servo the aircraft has is ready and none has failed.
    fn can_engage(&self) -> bool {
        let report = self.servos.report(&self.board);
        let fitted = [report.roll, report.pitch, report.trim];
        fitted
            .iter()
            .all(|servo| servo.is_some_and(|servo| servo.ready && !servo.failed))
    }

    fn fly(&mut self, seconds: f64, asked: &ServoDemand) {
        for _ in 0..(seconds / STEP_S).round() as usize {
            self.board.airframe_mut().set_pilot_controls(self.hands);
            self.servos.drive(&mut self.board, asked, STEP_S);
            for _ in 0..CYCLES {
                self.board.step().unwrap();
            }
        }
    }

    /// Bank to the right and pitch, degrees.
    fn bank_pitch(&self) -> [f64; 2] {
        let state = self.board.true_state();
        let frame = LocalFrame::at(&ecef_to_geodetic(state.position_ecef));
        let axis = |body| frame.ecef_to_ned_vector(state.attitude * body);
        let (nose, right, down) = (
            axis(glam::DVec3::X),
            axis(glam::DVec3::Y),
            axis(glam::DVec3::Z),
        );
        [
            right.z.atan2(down.z).to_degrees(),
            (-nose.z).asin().to_degrees(),
        ]
    }

    /// The effort the pitch servo tells.
    fn effort(&self) -> f64 {
        let pitch = self.servos.report(&self.board).pitch;
        pitch.and_then(|servo| servo.effort).unwrap()
    }

    /// What the flight controller asks of the elevator.
    fn elevator(&self) -> f64 {
        servo_controls(self.board.last_command()).pitch
    }

    fn elevator_trim(&self) -> f64 {
        self.board.airframe().fdm().system_controls().trim_norm[1]
    }
}

const fn clutched_in(attitude_deg: f64) -> Option<AxisDemand> {
    Some(AxisDemand {
        attitude_deg,
        share: 1.0,
    })
}

fn both(bank_deg: f64, pitch_deg: f64) -> ServoDemand {
    ServoDemand {
        roll: clutched_in(bank_deg),
        pitch: clutched_in(pitch_deg),
        auto_trim: true,
        ..ServoDemand::default()
    }
}

#[test]
fn the_aircraft_flies_the_attitude_asked_for() {
    let mut flown = Flown::new();
    flown.fly(20.0, &both(15.0, 4.0));
    let [bank, pitch] = flown.bank_pitch();
    assert!((bank - 15.0).abs() < 1.5, "{bank} degrees of bank");
    assert!((pitch - 4.0).abs() < 1.5, "{pitch} degrees nose up");
}

/// The aircraft has no yaw servo: it says so, and one asked for changes nothing.
#[test]
fn a_yaw_damper_asked_of_an_aircraft_without_one_is_left() {
    let flown = |yaw_damper| {
        let mut flown = Flown::new();
        let turn = ServoDemand {
            yaw_damper,
            ..both(15.0, 4.0)
        };
        flown.fly(5.0, &turn);
        let report = flown.servos.report(&flown.board);
        assert_eq!(report.yaw, None);
        assert!(flown.can_engage());
        flown.bank_pitch().map(f64::to_bits)
    };
    assert_eq!(flown(true), flown(false));
}

/// Without power the aeroplane slows down, and the nose gets heavy.
#[test]
fn the_trim_motor_takes_the_load_off_the_pitch_servo() {
    let slowed_down = |auto_trim| {
        let mut flown = Flown::new();
        flown.hands.throttle = 0.0;
        let glide = ServoDemand {
            auto_trim,
            ..both(0.0, 0.0)
        };
        flown.fly(60.0, &glide);
        let held = servo_controls(flown.board.last_command()).pitch;
        let pitch = flown.servos.report(&flown.board).pitch;
        (held, pitch.and_then(|servo| servo.effort).unwrap())
    };
    let (untrimmed, _) = slowed_down(false);
    let load = untrimmed / C172_PITCH_SERVO_HOLDS;
    assert!(load > TRIM_FROM, "{load} of the servo's limit");
    let (trimmed, reported) = slowed_down(true);
    assert!(trimmed.abs() < 0.5 * untrimmed, "{trimmed} is still held");
    assert!(reported.abs() < TRIM_FROM, "{reported} is reported");
}

/// Avionics whose trim has failed, or that stand on the ground, ask for no automatic trim. The
/// crew is told to trim by hand by what the servo holds.
#[test]
fn the_pitch_servo_tells_its_effort_while_nobody_trims() {
    let mut flown = Flown::new();
    flown.fly(10.0, &both(0.0, 0.0));
    let (light, in_trim) = (flown.effort(), flown.elevator_trim());
    assert!(light.abs() < TRIM_FROM, "{light} in trim");

    flown.hands.throttle = 0.0;
    let untrimmed = ServoDemand {
        auto_trim: false,
        ..both(0.0, 0.0)
    };
    flown.fly(60.0, &untrimmed);
    let (told, held) = (flown.effort(), flown.elevator());
    assert!(told > TRIM_FROM, "{told} is told");
    let borne = told * C172_PITCH_SERVO_HOLDS;
    assert!((borne - held).abs() < 0.02, "{borne} is told of {held}");
    let moved = flown.elevator_trim() - in_trim;
    assert!(moved.abs() < 1e-12, "the motor ran by {moved}");

    flown.fly(30.0, &both(0.0, 0.0));
    let left = flown.effort();
    assert!(left.abs() < TRIM_FROM, "{left} once the motor may run");
}

/// A push against the hand is less than a servo that is clutched in holds, and one that has
/// let go holds nothing.
#[test]
fn the_effort_told_is_the_servos_own_share() {
    let mut flown = Flown::new();
    flown.hands.throttle = 0.0;
    let push = ServoDemand {
        pitch: Some(AxisDemand {
            attitude_deg: 2.0,
            share: 0.4,
        }),
        ..ServoDemand::default()
    };
    // Long enough to load the servo, and short of its limit.
    flown.fly(15.0, &push);
    let (borne, asked) = (flown.effort() * C172_PITCH_SERVO_HOLDS, flown.elevator());
    let load = asked / C172_PITCH_SERVO_HOLDS;
    assert!(load > TRIM_FROM, "{load} is asked of the elevator");
    assert!((borne - 0.4 * asked).abs() < 0.02, "{borne} of {asked}");

    let roll_alone = ServoDemand {
        pitch: None,
        ..both(0.0, 0.0)
    };
    flown.fly(15.0, &roll_alone);
    let left = flown.effort();
    assert!(left.abs() < 0.001, "{left} is told by a released servo");
}

#[test]
fn a_released_servo_leaves_the_pilot_the_controls() {
    let mut flown = Flown::new();
    flown.hands.roll = 0.2;
    flown.fly(3.0, &ServoDemand::default());
    let [bank, _] = flown.bank_pitch();
    assert!(bank > 5.0, "{bank} degrees by hand");
    let shares = flown.board.airframe().servos();
    assert_eq!(shares, ServoShares::RELEASED);
}

/// The servo of the other axis stays with the pilot, and a hand on the yoke overcomes a
/// share.
#[test]
fn a_share_of_one_axis_pushes_against_the_hand() {
    let mut pushed = Flown::new();
    let mut free = Flown::new();
    let push = ServoDemand {
        roll: Some(AxisDemand {
            attitude_deg: 0.0,
            share: 0.4,
        }),
        ..ServoDemand::default()
    };
    for flown in [&mut pushed, &mut free] {
        flown.hands.roll = 0.2;
    }
    pushed.fly(3.0, &push);
    free.fly(3.0, &ServoDemand::default());
    let shares = pushed.board.airframe().servos();
    assert_eq!((shares.aileron, shares.elevator), (0.4, 0.0));
    let ([held, _], [let_go, _]) = (pushed.bank_pitch(), free.bank_pitch());
    assert!(held < 0.8 * let_go, "{held} against {let_go} degrees");
    assert!(held > 1.0, "the pilot still banks it: {held} degrees");
}

#[test]
fn the_trim_switch_works_without_the_autopilot() {
    let mut flown = Flown::new();
    let before = flown.elevator_trim();
    let held = ServoDemand {
        yoke: YokeButtons {
            trim: TrimSwitch::NoseUp,
            ..YokeButtons::default()
        },
        ..ServoDemand::default()
    };
    flown.fly(2.0, &held);
    let moved = before - flown.elevator_trim();
    assert!((moved - 2.0 * SWITCH_PER_S).abs() < 1e-9, "{moved}");
}

#[test]
fn a_pilot_can_overpower_a_servo_that_is_clutched_in() {
    let mut flown = Flown::new();
    let level = both(0.0, 2.0);
    flown.fly(20.0, &level);
    let ([_, before], in_trim, hands) = (flown.bank_pitch(), flown.elevator_trim(), flown.hands);
    flown.hands.pitch = 0.75;
    flown.fly(3.0, &level);
    let [_, pulled] = flown.bank_pitch();
    assert!(pulled > before + 3.0, "{before} to {pulled} degrees");
    let shares = flown.board.airframe().servos();
    assert!((LEAST_GRIP..0.6).contains(&shares.elevator));
    assert!((shares.aileron - 1.0).abs() < 1e-9, "nobody holds it");
    // The motor works against the pull.
    assert!(flown.elevator_trim() > in_trim, "it trims nose down");

    flown.hands = hands;
    flown.fly(60.0, &level);
    let [_, after] = flown.bank_pitch();
    assert!((after - before).abs() < 1.5, "{before} to {after} degrees");
}

#[test]
fn the_held_disconnect_button_takes_the_power_from_the_servos_and_the_trim() {
    let mut flown = Flown::new();
    flown.fly(5.0, &both(10.0, 2.0));
    let before = flown.elevator_trim();
    let mut asked = both(10.0, 8.0);
    asked.yoke = YokeButtons {
        disconnect: true,
        trim: TrimSwitch::NoseUp,
    };
    flown.fly(STEP_S, &asked);
    let shares = flown.board.airframe().servos();
    assert_eq!(shares, ServoShares::RELEASED, "at once");
    flown.fly(2.0, &asked);
    let held = flown.elevator_trim();
    assert!((held - before).abs() < 1e-12, "neither moves the trim");

    asked.yoke.disconnect = false;
    flown.fly(1.0, &asked);
    assert!(flown.board.airframe().servos().connected());
    assert!(flown.elevator_trim() < before, "the switch works again");
}

/// An autopilot that holds an aircraft out of trim tells a load that grows until the servo
/// holds all it can, which is one, so that avionics can call for trim by hand on the way.
#[test]
fn the_load_told_out_of_trim_grows_to_one_at_the_servos_limit() {
    let every_second = |flown: &mut Flown, seconds: usize, asked: &ServoDemand| -> Vec<f64> {
        let told = |_| {
            flown.fly(1.0, asked);
            flown.effort()
        };
        (0..seconds).map(told).collect()
    };
    let grows_to_one = |told: &[f64], side: f64| {
        let grows = |pair: &[f64]| side * (pair[1] - pair[0]) > -0.01;
        assert!(told.windows(2).all(grows), "{told:?} does not grow");
        assert!(side * told[0] < 0.5, "{told:?} starts with a load");
        let last = side * told[told.len() - 1];
        assert!((0.99..=1.0).contains(&last), "{told:?} does not end at one");
    };
    let untrimmed = ServoDemand {
        auto_trim: false,
        ..both(0.0, 4.0)
    };

    // It slows down without power, and the servo holds the nose up.
    let mut slowing = Flown::new();
    slowing.hands.throttle = 0.0;
    grows_to_one(&every_second(&mut slowing, 60, &untrimmed), 1.0);

    // Somebody runs the trim nose up, and the servo holds against it.
    let mut mistrimmed = Flown::new();
    let running = ServoDemand {
        yoke: YokeButtons {
            trim: TrimSwitch::NoseUp,
            ..YokeButtons::default()
        },
        ..untrimmed
    };
    let mut told = every_second(&mut mistrimmed, 5, &running);
    told.extend(every_second(&mut mistrimmed, 10, &untrimmed));
    grows_to_one(&told, -1.0);

    for mut flown in [slowing, mistrimmed] {
        flown.fly(30.0, &both(0.0, 0.0));
        let left = flown.effort();
        assert!(left.abs() < TRIM_FROM, "{left} once the motor may run");
    }
}

/// While the trim motor may run, no change of attitude or power loads the servo near its
/// limit for longer than the motor needs: nobody is called to trim by hand.
#[test]
fn the_trim_motor_keeps_the_load_far_from_the_servos_limit() {
    let mut flown = Flown::new();
    let level = flown.hands.throttle;
    for (throttle, bank, pitch) in [
        (1.0, 0.0, 8.0),
        (level, 25.0, 2.0),
        (0.3, -25.0, -4.0),
        (0.0, 0.0, 0.0),
        (1.0, 0.0, -6.0),
    ] {
        flown.hands.throttle = throttle;
        for _ in 0..30 {
            flown.fly(1.0, &both(bank, pitch));
            let told = flown.effort();
            assert!(told.abs() < 0.7, "{told} at {pitch} degrees");
        }
    }
}
