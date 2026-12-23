//! The servos on the Cessna 172 in flight. The bounds say that the attitude is flown; they
//! are not the tuning's.

use sim_atmosphere::GeoidStandardAtmosphere;
use sim_avionics_bay::YokeButtons;
use sim_core::ControlInputs;
use sim_geo::{Geodetic, LocalFrame, UtcTime, ecef_to_geodetic};

use super::*;
use crate::{C172_RATE_HZ, C172Setup, SharedAir, VehicleId, c172_board, c172_sensor_suite};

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
        assert!(flown.servos.report(&flown.board).ready);
        flown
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
        yoke: YokeButtons::default(),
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
        (held, flown.servos.report(&flown.board).pitch_effort)
    };
    let (untrimmed, _) = slowed_down(false);
    assert!(untrimmed > TRIM_FROM, "{untrimmed} of the servo's limit");
    let (trimmed, reported) = slowed_down(true);
    assert!(trimmed.abs() < 0.5 * untrimmed, "{trimmed} is still held");
    assert!(reported.abs() < TRIM_FROM, "{reported} is reported");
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
