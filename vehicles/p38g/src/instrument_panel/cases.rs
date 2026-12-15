//! Instrument cases the P-38G-13 board holds whose instruments the pack cannot
//! describe yet, or whose identity is unresolved. Each is an empty case: a
//! hole, a bezel, a face with static markings and cover glass.
//!
//! Positions and sizes are measured on the surviving board of 43-2285
//! (<https://aeroantique.com/products/p-38g-13-lo-lightening-instrument-panel-43-2285>),
//! `[right, up]` from the board's bounding-box centre, with the same rectification as the board.

/// One empty case.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EmptyCase {
    /// Layout slot name, like a pack's.
    pub(crate) slot: &'static str,
    /// Centre `[right, up]` about the board's centre, m.
    pub(crate) centre: [f32; 2],
    /// Case diameter, m.
    pub(crate) diameter_m: f32,
}

const fn case(slot: &'static str, centre: [f32; 2], diameter_m: f32) -> EmptyCase {
    EmptyCase {
        slot,
        centre,
        diameter_m,
    }
}

/// The empty cases, by what each holds on the real board.
pub(crate) const EMPTY_CASES: [EmptyCase; 5] = [
    // Flap and landing-gear position indicator.
    case("flap_and_gear_position", [0.1334, -0.1703], 0.07938),
    // Carburetor air temperature, refitted on the surviving board.
    case("carburetor_air_temperature", [0.0864, 0.1555], 0.056),
    // Crossed scales in the right group. The refitted face reads CYLINDER TEMP.
    case("dual_indicator_right", [0.2554, -0.0342], 0.07938),
    // Small dual L/R dial below the altimeter; legend unreadable.
    case("dual_indicator_lower", [-0.0418, -0.0891], 0.056),
    // Ammeter.
    case("ammeter", [0.2558, -0.1069], 0.05715),
];

/// A warning lamp: a red jewel in a bezel, lit by a sensing switch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WarningLamp {
    /// Name of the lamp.
    pub(crate) name: &'static str,
    /// Centre `[right, up]` about the board's centre, m.
    pub(crate) centre: [f32; 2],
    /// Bezel diameter, m.
    pub(crate) diameter_m: f32,
}

/// The left and right coolant-temperature warning lamps, press to test,
/// beside the coolant gauges. The flight model has no coolant temperature,
/// so nothing lights them.
pub(crate) const WARNING_LAMPS: [WarningLamp; 2] = [
    WarningLamp {
        name: "CoolantWarningLeft",
        centre: [-0.34698, -0.08192],
        diameter_m: 0.022,
    },
    WarningLamp {
        name: "CoolantWarningRight",
        centre: [-0.34646, -0.11912],
        diameter_m: 0.022,
    },
];
