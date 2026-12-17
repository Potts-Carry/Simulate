//! Instrument cases the P-38G-13 board holds whose instruments the pack cannot
//! describe with an analog needle. These use a punched disc mask or
//! static markings behind the cover glass.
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
    // Twin-engine outline visible in both Z-4986 and the port view.
    case("dual_indicator_right", [0.2554, -0.0342], 0.07938),
    // Small centre-zero instrument below the altimeter.
    case("dual_indicator_lower", [-0.0418, -0.0891], 0.056),
    // Same scale as the lower dial. The slot name follows the donor panel.
    case("ammeter", [0.2558, -0.1069], 0.05715),
];

/// A warning lamp: a red jewel in a bezel, lit by a sensing switch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WarningLamp {
    /// Name of the lamp.
    pub(crate) name: &'static str,
    /// Centre `[right, up]` about the board's centre, m.
    pub(crate) centre: [f32; 2],
    /// Centre of the glass forward of the seat toward the pilot, m.
    pub(crate) stand_off: f32,
    /// Bezel diameter, m.
    pub(crate) diameter_m: f32,
}

/// Centres of the mounting ferrules, not the raised glass. The latter
/// projects left of each socket in the oblique photograph of 43-2285.
pub(crate) const WARNING_LAMPS: [WarningLamp; 3] = [
    WarningLamp {
        name: "CoolantWarningLeft",
        centre: [-0.339, -0.0819],
        stand_off: 0.0229,
        diameter_m: 0.015,
    },
    WarningLamp {
        name: "CoolantWarningRight",
        centre: [-0.3386, -0.1187],
        stand_off: 0.0229,
        diameter_m: 0.015,
    },
    WarningLamp {
        name: "LandingGearWarning",
        centre: [-0.22195, 0.08635],
        stand_off: 0.0183,
        diameter_m: 0.015,
    },
];
