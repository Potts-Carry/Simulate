//! Extra role-mapped controls added to the test aircraft for keyboard, button, and axis tests.

use sim_aircraft_systems::{
    Cockpit, Control, ControlKind, Guard, GuardKind, Keeps, Mark, Positions, Role, Travel,
};
use sim_core::ControlWork;

use super::{control, detents};

/// Retractable landing gear handle behind a pull guard: `up`, `down`.
pub(crate) const GEAR: &str = "gear";
/// Left engine thrust lever behind a cutoff lift latch: `0..=60 deg`.
pub(crate) const THROTTLE_L: &str = "throttle_l";
/// Right engine thrust lever behind a cutoff lift latch: `0..=60 deg`.
pub(crate) const THROTTLE_R: &str = "throttle_r";
/// Left engine starter pushbutton: `released`, `pressed` (springs back).
pub(crate) const STARTER_L: &str = "starter_l";
/// Wheel brake pedal range: `0..=1`.
pub(crate) const WHEEL_BRAKE: &str = "wheel_brake";
/// Three-position landing light switch resting at `off`: `on`, `off`, `taxi`.
pub(crate) const LANDING_LIGHT: &str = "landing_light";

/// Value of the `IDLE` mark on both thrust levers, degrees.
pub(crate) const IDLE_DEG: f64 = 5.0;
/// Value of the `TO` mark on both thrust levers, degrees.
pub(crate) const TO_DEG: f64 = 60.0;

fn thrust_travel() -> Travel {
    Travel::Range {
        least: 0.0,
        most: TO_DEG,
        unit: "deg".to_owned(),
        marks: vec![
            Mark {
                name: "CUT OFF".to_owned(),
                at: 0.0,
                catch: 0.5,
            },
            Mark {
                name: "IDLE".to_owned(),
                at: IDLE_DEG,
                catch: 0.5,
            },
            Mark {
                name: "TO".to_owned(),
                at: TO_DEG,
                catch: 0.5,
            },
        ],
    }
}

fn thrust_lever(id: &str, engine: u8) -> Control {
    let lift = Guard {
        kind: GuardKind::Lift,
        keeps: Keeps::Crossing(2.5),
        shuts_to_rest: false,
    };
    Control {
        guard: Some(lift),
        role: Some(Role::ThrustLever(engine)),
        ..control(id, ControlKind::Lever, thrust_travel())
    }
}

pub(super) fn extra_controls() -> Vec<Control> {
    let pull = Guard {
        kind: GuardKind::Pull,
        keeps: Keeps::Every,
        shuts_to_rest: false,
    };
    let gear = Control {
        guard: Some(pull),
        role: Some(Role::GearLever),
        ..control(
            GEAR,
            ControlKind::Handle,
            detents(&[("up", false), ("down", false)], 0),
        )
    };
    let starter = Control {
        role: Some(Role::Starter(0)),
        ..control(
            STARTER_L,
            ControlKind::Button,
            detents(&[("released", false), ("pressed", true)], 0),
        )
    };
    let brake = Control {
        role: Some(Role::WheelBrake),
        ..control(
            WHEEL_BRAKE,
            ControlKind::Handle,
            Travel::Range {
                least: 0.0,
                most: 1.0,
                unit: String::new(),
                marks: vec![
                    Mark {
                        name: "OFF".to_owned(),
                        at: 0.0,
                        catch: 0.05,
                    },
                    Mark {
                        name: "MAX".to_owned(),
                        at: 1.0,
                        catch: 0.05,
                    },
                ],
            },
        )
    };
    let landing_light = Control {
        role: Some(Role::LandingLight),
        ..control(
            LANDING_LIGHT,
            ControlKind::Toggle,
            detents(&[("on", false), ("off", false), ("taxi", false)], 1),
        )
    };
    vec![
        gear,
        thrust_lever(THROTTLE_L, 0),
        thrust_lever(THROTTLE_R, 1),
        starter,
        brake,
        landing_light,
    ]
}

/// Positions both thrust levers at `IDLE` with their lift latches shut when starting running.
pub(super) fn start_running(cockpit: &Cockpit, positions: &mut Positions) -> Result<(), String> {
    for name in [THROTTLE_L, THROTTLE_R] {
        let id = cockpit
            .find(name)
            .ok_or_else(|| format!("missing {name}"))?;
        cockpit
            .work(positions, id, ControlWork::Guard { open: true })
            .map_err(|e| e.to_string())?;
        cockpit
            .work(positions, id, ControlWork::To(IDLE_DEG))
            .map_err(|e| e.to_string())?;
        cockpit
            .work(positions, id, ControlWork::Release)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
