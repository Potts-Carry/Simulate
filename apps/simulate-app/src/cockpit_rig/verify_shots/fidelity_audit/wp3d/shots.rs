//! Camera shot lists for the WP-3D Orion visual-fidelity audit (model frame: `+X` right,
//! `+Y` forward, `+Z` up, metres; origin at `FS 588.06, BL 0.0, WL 150.0`).

use super::super::{Shot, shot};

/// Neutral clay geometry inspection angles (airborne, gear retracted).
pub(super) const CLAY_AIRBORNE_SHOTS: &[Shot] = &[
    shot("front_port_34", [0.0, -2.2, 0.4], [-21.0, 26.0, 4.5], 40.0),
    shot("rear_stbd_34", [0.0, -3.5, 0.8], [22.0, -27.0, 6.0], 40.0),
    shot(
        "pure_port_profile",
        [0.0, -3.5, 0.8],
        [-44.0, 0.0, 0.6],
        34.0,
    ),
    shot("top_planform", [0.0, -3.2, 0.0], [0.0, 0.0, 46.0], 44.0),
    shot("front_head_on", [0.0, 0.0, 0.6], [0.0, 40.0, 0.4], 38.0),
    shot("ventral_belly", [0.0, -2.5, -0.8], [-6.0, 4.0, -36.0], 48.0),
];

/// Airborne PBR shots repeated across all 3 lighting regimes (`midday_sun`, `golden_hour`,
/// `overcast_shade`) for both classic NOAA liveries (`n43rf` and `n42rf`).
pub(super) const PBR_AIRBORNE_SHOTS: &[Shot] = &[
    shot("front_port_34", [0.0, -2.2, 0.4], [-21.0, 26.0, 4.5], 40.0),
    shot("starboard_34", [0.0, -2.2, 0.4], [21.0, 26.0, 4.5], 40.0),
    shot("rear_34", [0.0, -3.5, 0.8], [-22.0, -27.0, 6.0], 40.0),
    shot("top", [0.0, -3.2, 0.0], [0.0, 0.0, 46.0], 44.0),
];

/// Parked-on-gear PBR shot repeated across all 3 lighting regimes for `n43rf` and `n42rf`.
pub(super) const PBR_PARKED_SHOTS: &[Shot] = &[shot(
    "parked_on_gear",
    [0.0, -1.5, -0.4],
    [-20.0, 23.0, 1.4],
    40.0,
)];

/// Airborne exterior macro close-ups (`n43rf`, `midday_sun`, gear retracted).
pub(super) const MACRO_AIRBORNE_SHOTS: &[Shot] = &[
    shot(
        "nose_radome_gust_probe",
        [0.35, 11.4, 0.15],
        [3.8, 5.4, 0.65],
        38.0,
    ),
    shot(
        "lf_belly_radome",
        [0.0, 4.4, -2.05],
        [-5.6, 4.8, -1.65],
        42.0,
    ),
    shot(
        "tdr_tail_cone_and_fin",
        [0.0, -16.8, 2.8],
        [-10.2, -3.5, 1.4],
        42.0,
    ),
    shot(
        "inboard_nacelle_and_prop",
        [-4.75, 3.0, -0.35],
        [-4.6, 5.8, 1.35],
        42.0,
    ),
    shot(
        "port_wingtip_probe_and_pms",
        [-13.4, 1.0, 0.25],
        [-5.5, 6.2, -0.85],
        40.0,
    ),
    shot(
        "port_aft_markings_and_bubble",
        [-1.73, -5.5, 0.05],
        [-7.0, 0.8, 0.35],
        42.0,
    ),
];

/// Airborne macro close-up of the pod that only `n42rf` carries (`midday_sun`, gear up).
pub(super) const MACRO_N42RF_SHOTS: &[Shot] = &[shot(
    "starboard_sfmr_and_titles",
    [5.0, -0.3, -0.6],
    [7.6, -5.5, -1.8],
    46.0,
)];

/// Parked exterior macro close-ups (`n43rf`, `midday_sun`, gear down & flaps deployed).
pub(super) const MACRO_PARKED_SHOTS: &[Shot] = &[
    shot(
        "main_gear_and_bay",
        [-4.75, -0.45, -1.85],
        [-3.8, 4.4, -0.65],
        44.0,
    ),
    shot(
        "nose_gear_and_bay",
        [0.0, 8.6, -1.85],
        [-3.4, 3.4, -0.55],
        44.0,
    ),
    shot(
        "fowler_flaps_and_aileron",
        [-8.4, -2.5, -0.4],
        [-4.4, -5.8, -1.0],
        44.0,
    ),
];

/// Interior audit shots (`SlotCameraRole::CockpitInterior`), engines running so the dials and
/// screens are live.
///
/// Each shot uses `(target, eye_offset)` in model metres: `camera_pos = target + eye_offset`.
pub(super) const INTERIOR_SHOTS: &[Shot] = &[
    // 1. Captain eyepoint (`FS 237, BL -24, WL 184`) looking forward across flight instruments & windscreen.
    shot(
        "cockpit_captain_eye",
        [-0.406, 9.704, 0.533],
        [-0.203, -0.787, 0.330],
        64.0,
    ),
    // 2. Wide 3-crew flight deck from over the FE shoulder looking across all 3 seats, panel & overhead.
    shot(
        "cockpit_wide_3crew",
        [0.000, 9.704, 0.508],
        [0.102, -1.981, 0.470],
        64.0,
    ),
    // 3. Center 4x4 Allison T56-A-14 engine matrix & glareshield Fire E-handles close-up.
    shot(
        "cockpit_engine_stack_closeup",
        [0.051, 9.704, 0.495],
        [-0.051, -0.660, 0.165],
        46.0,
    ),
    // 3b. Each pilot's instruments, square on.
    shot(
        "cockpit_captain_panel",
        [-0.620, 9.704, 0.495],
        [0.0, -0.560, 0.150],
        44.0,
    ),
    shot(
        "cockpit_copilot_panel",
        [0.600, 9.704, 0.495],
        [0.0, -0.560, 0.150],
        44.0,
    ),
    // 3c. Overhead oil gauges, looked up at from between the seats.
    shot(
        "cockpit_overhead_gauges",
        [0.800, 9.417, 1.123],
        [-0.300, -0.330, -0.450],
        46.0,
    ),
    // 4. Dual 4+4 ganged power levers and AFCS pedestal.
    shot(
        "cockpit_pedestal_and_overhead",
        [0.000, 9.450, 0.203],
        [0.000, -0.686, 0.813],
        84.0,
    ),
    // 5. Mission cabin aisle looking aft from the flight-deck doorway.
    shot(
        "cabin_walkthrough_fwd_to_aft",
        [0.0, -4.367, 0.203],
        [0.0, 11.557, 0.457],
        62.0,
    ),
    // 6. The same aisle looking forward from the dropsonde station (`cabin_07`, `cabin_08`).
    shot(
        "cabin_aisle_looking_forward",
        [0.30, -2.40, 0.33],
        [-0.42, -4.35, 0.40],
        66.0,
    ),
    // 7. Flight director's console beside the port forward bubble.
    shot(
        "cabin_flight_director_console",
        [-0.88, 5.90, 0.14],
        [0.92, -0.35, 0.32],
        64.0,
    ),
    // 8. Radar operator's rack at eye height behind the seat.
    shot(
        "cabin_doppler_radar_console",
        [-0.90, 2.545, 0.33],
        [0.62, -0.85, 0.40],
        70.0,
    ),
    // 9. Dropsonde station from the solved camera of `cabin_03`.
    shot(
        "cabin_dropsonde_station",
        [0.628, -4.684, 0.150],
        [-1.395, -1.200, 0.785],
        40.5,
    ),
    // 10. Port forward bubble looking out over the wing and engines.
    shot(
        "cabin_observer_bubble_view",
        [-5.2, 4.2, -0.3],
        [4.35, 2.05, 0.68],
        64.0,
    ),
    // 11. Port entry door, observer seat, and aft cabin.
    shot(
        "cabin_aft_door_and_galley",
        [-0.35, -8.85, 0.10],
        [0.50, 4.20, 0.42],
        66.0,
    ),
    // 12. Electrical load centre along the aisle (`csl_2004_at_work_looking_forward`).
    shot(
        "cabin_load_centre",
        [0.457, 4.777, 0.559],
        [-0.813, -1.778, 0.254],
        60.0,
    ),
    // 13. Forward-facing tower of science station 3 (`csl_2008_pushing_buttons`).
    shot(
        "cabin_science_station_3",
        [-0.864, 1.094, 0.356],
        [1.168, 1.651, 0.508],
        60.0,
    ),
    // 14. Galley and table under the port porthole (`csl_2010_coffee_break`).
    shot(
        "cabin_galley",
        [-0.914, -11.606, 0.457],
        [0.965, 1.524, 0.508],
        62.0,
    ),
];
