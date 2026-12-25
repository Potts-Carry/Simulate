//! The panel with everything on it.

use sim_aircraft_systems::{
    Control, ControlKind, GuardKind, Indicator, IndicatorKind, Keeps, LampColour, Travel,
};

use super::{control, detents, guarded, indicator, lit, range};

/// A control of every kind, and among them every kind of guard.
pub(super) fn controls() -> Vec<Control> {
    let mut controls = turned_and_pushed();
    controls.extend(slid_and_kept());
    controls
}

fn turned_and_pushed() -> Vec<Control> {
    use ControlKind::{Button, Knob, Rotary, Toggle};
    let on_off = || detents(&["OFF", "ON"], 0);
    let pushed = || detents(&["RELEASED", "*PRESSED"], 0);
    vec![
        control("battery", "Battery", Toggle, on_off()),
        control(
            "start.left",
            "Start left",
            Toggle,
            detents(&["OFF", "RUN", "*START"], 0),
        ),
        guarded(
            control("dump", "Cabin dump", Toggle, on_off()),
            GuardKind::Cover,
            Keeps::Every,
        ),
        control(
            "source",
            "Air source",
            Rotary,
            detents(&["OFF", "LEFT", "BOTH", "RIGHT", "EMERGENCY"], 0),
        ),
        lit(
            control("caution", "Master caution", Button, pushed()),
            &[("MASTER CAUTION", LampColour::Amber, "caution", "on")],
        ),
        lit(
            guarded(
                control(
                    "fire.left",
                    "Left engine fire",
                    Button,
                    detents(&["ARMED", "PUSHED"], 0),
                ),
                GuardKind::Cover,
                Keeps::Every,
            ),
            &[
                ("ENG FIRE", LampColour::Red, "fire.left", "burning"),
                ("BOTTLE ARMED", LampColour::Green, "bottle", "armed"),
            ],
        ),
        control("test", "Lamp test", Button, pushed()),
        control(
            "flood",
            "Flood light",
            Knob,
            range(0.0, 1.0, "", &[("OFF", 0.0, 0.02), ("BRIGHT", 1.0, 0.02)]),
        ),
        control("tuning", "Radio tuning", Knob, Travel::Endless),
    ]
}

fn slid_and_kept() -> Vec<Control> {
    use ControlKind::{Handle, Lever, Opening, Rotary, Toggle, Wheel};
    vec![
        guarded(
            control(
                "thrust.left",
                "Left thrust",
                Lever,
                range(
                    -10.0,
                    50.0,
                    "deg",
                    &[
                        ("CUT OFF", -10.0, 1.0),
                        ("IDLE", 0.0, 1.0),
                        ("CLIMB", 40.0, 1.0),
                    ],
                ),
            ),
            GuardKind::Lift,
            Keeps::Crossing(-0.5),
        ),
        control("flaps", "Flaps", Lever, detents(&["UP", "15", "35"], 0)),
        control(
            "trim",
            "Pitch trim",
            Wheel,
            range(-5.0, 5.0, "deg", &[("TAKEOFF", 1.0, 0.5)]),
        ),
        guarded(
            control(
                "blowdown",
                "Gear blowdown",
                Handle,
                detents(&["IN", "PULLED"], 0),
            ),
            GuardKind::Wire,
            Keeps::Every,
        ),
        guarded(
            control(
                "standby",
                "Standby power",
                Toggle,
                detents(&["OFF", "ARM"], 0),
            ),
            GuardKind::Pull,
            Keeps::Every,
        ),
        guarded(
            control(
                "beacon",
                "Beacon light selector",
                Rotary,
                detents(&["OFF", "AUTO", "ON"], 0),
            ),
            GuardKind::Gate,
            Keeps::Crossing(1.5),
        ),
        control("clock", "Clock (fitted by others)", Opening, Travel::Fixed),
    ]
}

/// An indicator of every kind, with a value and without.
pub(super) fn gauges() -> Vec<Indicator> {
    let lamp = |colour, state: &str| IndicatorKind::Lamp {
        colour,
        lit_in: vec![state.to_owned()],
    };
    let volts = IndicatorKind::Gauge {
        least: 0.0,
        most: 32.0,
    };
    let flag = IndicatorKind::Flag {
        shown_in: vec!["shut".to_owned()],
    };
    vec![
        indicator("voltmeter", "DC volts", volts.clone(), "bus.volts"),
        indicator("ammeter", "DC amps", volts, "bus.amps"),
        indicator(
            "temperature",
            "Cabin temperature",
            IndicatorKind::Digits,
            "cabin.temperature",
        ),
        indicator("quantity", "Oxygen", IndicatorKind::Digits, "oxygen"),
        indicator(
            "pump",
            "Fuel pump on",
            lamp(LampColour::White, "running"),
            "pump",
        ),
        indicator(
            "low",
            "Oil pressure low",
            lamp(LampColour::Red, "low"),
            "oil",
        ),
        indicator("valve", "Fuel valve", flag.clone(), "valve"),
        indicator("door", "Door valve", flag, "door"),
    ]
}
