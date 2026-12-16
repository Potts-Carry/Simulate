//! Hand angles for the test-only photographic exposures. The two wing
//! views and Z-4986 have the same near-vertical manifold hands and parked
//! tachometers. The smaller arcs are estimates from Z-4986 alone.

use crate::error::AppSimError;
use sim_core::AirframeArticulation;

// Degrees clockwise from up in the face plane. Use one mechanically
// consistent altimeter reading for the observed hundreds hand. The fuel
// hands hang below E with no power. Only one rear tip is visible.
const OBSERVED: &[(&str, &[f64])] = &[
    ("engine_mp_left", &[-2.5]),
    ("engine_mp_right", &[-3.5]),
    ("engine_rpm_left", &[-135.]),
    ("engine_rpm_right", &[-135.]),
    ("engine_gage_left", &[-68.8, 180., 180.]),
    ("engine_gage_right", &[-68.8, 180., 180.]),
    ("engine_coolant_left", &[-11.]),
    ("engine_coolant_right", &[-1.]),
    ("flight_rate_of_climb", &[-89.]),
    ("aux_suction", &[-79.]),
    ("aux_hydraulic_pressure", &[-84.5]),
    ("aux_hydraulic_system_pressure", &[-60.2]),
    ("fuel_front", &[-171., 171.]),
    ("fuel_rear", &[-179., 179.]),
];

// Projections into the 2068 × 1394 view of 43-2285. The crossed
// temperature scales on the replacements cannot be transferred to the
// original engine units. Park those hands at the ends of their scales.
// The two clock hands imply about 3:52. Its sweep is indistinct.
const DETACHED: &[(&str, &[f64])] = &[
    ("engine_mp_left", &[-80.]),
    ("engine_mp_right", &[1.]),
    ("engine_rpm_left", &[-138.5]),
    ("engine_rpm_right", &[-137.]),
    ("engine_gage_left", &[-90., 180., 180.]),
    ("engine_gage_right", &[-90., 180., 180.]),
    ("engine_coolant_left", &[-56.]),
    ("engine_coolant_right", &[-42.]),
    ("flight_rate_of_climb", &[-92.]),
    ("flight_airspeed", &[4.6]),
    ("aux_suction", &[-150.]),
    ("aux_hydraulic_pressure", &[-82.]),
    ("aux_hydraulic_system_pressure", &[-87.]),
    ("fuel_front", &[-177., 177.]),
    ("fuel_rear", &[-179., 179.]),
    ("clock", &[116., -48., 0.]),
    ("synchroscope", &[100.]),
    ("directional_gyro", &[199.]),
    ("turn_and_bank", &[199., 0.]),
];

/// The hundred-foot hand in the right wing view lies at a steeper angle
/// than in Z-4986. Its tip is hidden by the wheel. Estimate both angles
/// from the visible shafts and gear the shorter hands to the long one.
#[derive(Clone, Copy)]
pub(super) enum Plate {
    Wing,
    Front,
    Detached,
}

/// Pose only a copy of the display state. Preserve the other mechanisms,
/// including their failure flags and the live pressure scale.
pub(super) fn exposure(
    mut state: AirframeArticulation,
    plate: Plate,
) -> Result<AirframeArticulation, AppSimError> {
    let failure = |detail| AppSimError::Screenshot { detail };
    let package = sim_pack::builtin_p38g_package().map_err(|e| failure(e.to_string()))?;
    let layout = &package
        .instrument_pack()
        .ok_or_else(|| failure("missing P-38G instrument pack".into()))?
        .layout;
    let needles = &mut state.instrument_needles;
    let (observed, hundreds, horizon) = match plate {
        Plate::Wing => (OBSERVED, 234., Some((29.37_f64, 0.00864))),
        Plate::Front => (OBSERVED, 252., None),
        Plate::Detached => (DETACHED, 44., Some((-6.27, 0.01445))),
    };
    let altimeter = [
        hundreds * 0.01,
        hundreds * 0.1,
        if hundreds > 180. {
            hundreds - 360.
        } else {
            hundreds
        },
    ];
    for (name, hands) in observed
        .iter()
        .copied()
        .chain([("flight_altimeter", altimeter.as_slice())])
    {
        let slot = layout
            .iter()
            .position(|entry| entry.slot == name)
            .ok_or_else(|| failure(format!("unknown P-38G dial {name}")))?;
        for (hand, degrees) in hands.iter().enumerate() {
            needles.set(slot, hand, degrees.to_radians());
        }
        if name == "directional_gyro" {
            needles.set_wheel(slot, 0, 0.);
        }
        needles.set_slot_state(slot, needles.drum_live(slot), false);
    }
    // The wing and detached views show tilted bars. Rotation and slide are
    // measured in the dial plane, before the oblique camera projection.
    if let Some((roll, drop_m)) = horizon {
        let slot = layout
            .iter()
            .position(|entry| entry.slot == "gyro_horizon")
            .ok_or_else(|| failure("missing flight indicator".into()))?;
        let turn = roll.to_radians();
        needles.set_card(slot, 0, turn, drop_m, true);
        needles.set(slot, 0, turn);
        needles.set_slot_state(slot, false, false);
    }
    Ok(state)
}
