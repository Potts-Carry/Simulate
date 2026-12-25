//! Hand-flown aircraft with the flight controller in the loop.
use super::*;

fn trace(flight: &mut Flight) -> Vec<u64> {
    let mut bits = Vec::new();
    for _ in 0..250 {
        fly(flight, 0.004, 0.004);
        let state = flight.vehicle_state();
        bits.extend(state.position_ecef.to_array().map(f64::to_bits));
        bits.extend(state.velocity_ecef.to_array().map(f64::to_bits));
        bits.extend(state.attitude.to_array().map(f64::to_bits));
        bits.extend(state.angular_rate_body.to_array().map(f64::to_bits));
    }
    bits
}

#[test]
fn an_observer_leaves_the_unfitted_chain_unchanged() {
    let mut flight = Flight::new().unwrap();
    let values = trace(&mut flight);
    let mut observed = Flight::new().unwrap();
    observed.equip_systems(vec![Rc::new(Fixture)]).unwrap();
    assert_eq!(trace(&mut observed), values);
    assert_eq!(held(&observed), vec![None; 6]);
}

use sim_aircraft_systems::{Effects, Installation, InstalledSystems, SystemsInput, SystemsMaker};
use sim_core::Block;

const INPUTS: [&str; 6] = [
    "fcs/throttle-cmd-norm",
    "fcs/mixture-cmd-norm",
    "fcs/left-brake-cmd-norm",
    "fcs/right-brake-cmd-norm",
    "propulsion/starter_cmd",
    "propulsion/magneto_cmd",
];
const COMMAND: [f64; 6] = [0.17, 0.0, 0.83, 0.71, 1.0, 3.0];

struct Fixture;
#[derive(Clone)]
struct Starter {
    time: u64,
    outputs: Vec<Option<f64>>,
}
impl SystemsMaker for Fixture {
    fn builds(&self, id: &str) -> bool {
        id == "c172s"
    }
    fn install(&self, id: &str, start: &FlightStart) -> Result<Installation, InstallationError> {
        let mut installation = OneBusMaker::of(id).install(id, start)?;
        installation.wiring.set = INPUTS.map(String::from).to_vec();
        installation.wiring.read = installation.wiring.set.iter().take(4).cloned().collect();
        installation
            .wiring
            .read
            .push("propulsion/engine[0]/propeller-rpm".into());
        installation.systems = Box::new(Starter {
            // A running start observes only. A cold start holds for 1.5 seconds.
            time: if matches!(start.engines, EngineStartMode::Running) {
                375
            } else {
                0
            },
            outputs: vec![None; installation.signals.len()],
        });
        Ok(installation)
    }
}
impl InstalledSystems for Starter {
    fn period(&self) -> TickSpan {
        TickSpan::from_ticks(TICKS_PER_SECOND / 250)
    }
    fn begin(&mut self, _: &SystemsInput<'_>, _: &mut Effects) {}
    fn step(&mut self, _: &SystemsInput<'_>, effects: &mut Effects) {
        self.time = self.time.wrapping_add(1);
        if self.time <= 375 {
            for (slot, command) in effects.model.iter_mut().zip(COMMAND) {
                *slot = Some(command)
            }
        }
    }
    fn copy(&self) -> Box<dyn InstalledSystems> {
        Box::new(self.clone())
    }
    fn signals(&self) -> &[Option<f64>] {
        &self.outputs
    }
}

fn read(flight: &Flight) -> Vec<u64> {
    block(flight)
        .plant()
        .open_fdm()
        .unwrap()
        .wired()
        .iter()
        .map(|value| value.to_bits())
        .collect()
}

#[test]
fn installed_chain_replays_from_crank_through_release() {
    let mut flight = Flight::new().unwrap();
    flight.equip_systems(vec![Rc::new(Fixture)]).unwrap();
    let (_, field) = sim_scenery::builtin_airport_database()
        .by_code("KDOV")
        .unwrap();
    flight
        .spawn_at_airport_record(field, 0, SpawnMode::Ramp)
        .unwrap();
    fly(&mut flight, 1., 0.25);
    let model = block(&flight).plant().open_fdm().unwrap();
    assert_eq!(model.period(), TickSpan::from_ticks(TICKS_PER_SECOND / 250));
    assert_eq!(model.held_wired(), COMMAND.map(Some));
    assert_eq!(model.wired()[..4], COMMAND[..4]);
    assert!(model.wired()[4] > 0.);
    let mid = read(&flight);
    let live = trace(&mut flight);
    let end = read(&flight);
    assert_eq!(held(&flight), vec![None; 6]);
    assert_ne!(&end[..4], &mid[..4]);
    assert_eq!(flight.rewind_by_seconds(1.).unwrap(), 1.);
    assert_eq!(read(&flight), mid);
    assert_eq!(held(&flight), COMMAND.map(Some));
    assert_eq!(trace(&mut flight), live);
    assert_eq!(read(&flight), end);
    assert_eq!(held(&flight), vec![None; 6]);
}
