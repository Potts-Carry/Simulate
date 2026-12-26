//! Main instrument panel dial positions, fixed-artwork slot apertures, and board contour
//! for the Lockheed WP-3D Orion (`FS 206`, 8° rake).
//!
//! Places were scaled from the N42RF cockpit photograph `cockpit_01`, taking its 3.6 in engine
//! column pitch from the `3-1/8 in` cases in `cockpit_04`. They are good to about half an inch.

use super::panel_bezels::DialSpec;
use super::panel_displays::ElectronicDisplay;
use crate::cabin_contract::MAIN_PANEL_WL_IN;
use crate::drawing::{INCH_M, bl_to_x, wl_to_z};

/// Buttlines of the four engine instrument columns, engine 1 to engine 4.
pub(super) const ENGINE_COLUMN_BL_IN: [f32; 4] = [-1.8, 1.8, 5.4, 9.0];
/// Standard 3-1/8 in AN instrument case diameter, metres.
const CASE_3125_M: f32 = 3.125 * INCH_M;
/// Standard 2-1/4 in AN instrument case diameter, metres.
const CASE_225_M: f32 = 2.25 * INCH_M;
/// Engine speed and fuel flow case diameter, metres.
const CASE_ENGINE_SMALL_M: f32 = 1.98 * INCH_M;

/// Converts `(BL_in, WL_in)` on the main board into panel-local `[x_m, z_m]`.
pub(super) const fn board_xz(bl_in: f32, wl_in: f32) -> [f32; 2] {
    [bl_to_x(bl_in), wl_to_z(wl_in) - wl_to_z(MAIN_PANEL_WL_IN)]
}

const fn dial(
    slot: &'static str,
    instrument: &'static str,
    [bl_in, wl_in]: [f32; 2],
    case_diameter_m: f32,
    dial_diameter_m: f32,
) -> DialSpec {
    DialSpec {
        slot,
        instrument,
        centre: board_xz(bl_in, wl_in),
        case_diameter_m,
        dial_diameter_m,
    }
}

/// A 3-1/8 in instrument at `[BL, WL]`.
const fn large(slot: &'static str, instrument: &'static str, at: [f32; 2]) -> DialSpec {
    dial(slot, instrument, at, CASE_3125_M, 0.072)
}

/// A 2-1/4 in instrument at `[BL, WL]`.
const fn small(slot: &'static str, instrument: &'static str, at: [f32; 2]) -> DialSpec {
    dial(slot, instrument, at, CASE_225_M, 0.049)
}

/// Every round instrument on the board. The last word of each is the pack instrument it
/// repeats, or `gauge` for one built of the pack's layered plates.
pub(super) fn board_dials() -> Vec<DialSpec> {
    let mut d = Vec::with_capacity(38);
    d.extend(captain_dials());
    d.extend(engine_matrix_dials());
    d.extend(copilot_dials());
    d
}

/// Captain's columns beside the two square displays, cast from `cockpit_01` (N42RF) onto
/// the board.
const fn captain_dials() -> [DialSpec; 7] {
    [
        large("flight_airspeed", "airspeed", [-34.6, 166.8]),
        small("clock", "clock", [-22.8, 173.0]),
        small("captain_angle_of_attack", "gauge", [-19.6, 173.7]),
        small("standby_attitude", "gauge", STANDBY_BL_WL_IN),
        large("flight_vertical_speed", "vertical_speed", CLIMB_BL_WL_IN),
        large("flight_altimeter", "altimeter", [-19.2, 166.95]),
        large("captain_radar_altimeter", "gauge", [-19.2, 163.45]),
    ]
}

/// Co-pilot's columns: `cockpit_01` gives the places, and `cockpit_04` and `cockpit_06`
/// the radar altimeter and altimeter that a checklist or yoke hides there.
const fn copilot_dials() -> [DialSpec; 10] {
    [
        small("flap_position", "gauge", [15.3, 170.75]),
        small("copilot_angle_of_attack", "gauge", [18.7, 170.9]),
        large("copilot_radar_altimeter", "gauge", [15.3, 167.5]),
        large("copilot_airspeed", "airspeed", [18.75, 167.9]),
        large("copilot_altimeter", "altimeter", [18.75, 164.5]),
        small("air_temperature", "gauge", [18.75, 161.6]),
        small("copilot_vertical_speed", "vertical_speed", [20.8, 173.6]),
        small("copilot_clock", "clock", [23.2, 172.95]),
        large("copilot_climb_repeater", "vertical_speed", [33.8, 167.5]),
        small("brake_pressure", "gauge", [11.8, 163.6]),
    ]
}

fn engine_matrix_dials() -> Vec<DialSpec> {
    let tq = [
        ("engine_torque_0", "torque_0"),
        ("engine_torque_1", "torque_1"),
        ("engine_torque_2", "torque_2"),
        ("engine_torque_3", "torque_3"),
    ];
    let tit = [
        ("engine_tit_0", "tit_0"),
        ("engine_tit_1", "tit_1"),
        ("engine_tit_2", "tit_2"),
        ("engine_tit_3", "tit_3"),
    ];
    let rpm = [
        ("engine_rpm_0", "rpm_0"),
        ("engine_rpm_1", "rpm_1"),
        ("engine_rpm_2", "rpm_2"),
        ("engine_rpm_3", "rpm_3"),
    ];
    let ff = [
        ("engine_ff_0", "fuel_flow_0"),
        ("engine_ff_1", "fuel_flow_1"),
        ("engine_ff_2", "fuel_flow_2"),
        ("engine_ff_3", "fuel_flow_3"),
    ];
    let mut out = Vec::with_capacity(16);
    for idx in 0..4 {
        let (Some(&bl), Some(&(tq_s, tq_i)), Some(&(tit_s, tit_i))) =
            (ENGINE_COLUMN_BL_IN.get(idx), tq.get(idx), tit.get(idx))
        else {
            continue;
        };
        let (Some(&(rpm_s, rpm_i)), Some(&(ff_s, ff_i))) = (rpm.get(idx), ff.get(idx)) else {
            continue;
        };
        out.push(large(tq_s, tq_i, [bl, TORQUE_WL_IN]));
        out.push(large(tit_s, tit_i, [bl, 168.2]));
        out.push(dial(rpm_s, rpm_i, [bl, 165.6], CASE_ENGINE_SMALL_M, 0.044));
        out.push(dial(ff_s, ff_i, [bl, 163.4], CASE_ENGINE_SMALL_M, 0.044));
    }
    out
}

/// Waterline of the horsepower gauges.
pub(super) const TORQUE_WL_IN: f32 = 171.7;
/// Middle of the boxed standby horizon `[BL, WL]`, inches.
pub(super) const STANDBY_BL_WL_IN: [f32; 2] = [-14.05, 173.4];
/// Middle of the captain's climb indicator in its square case `[BL, WL]`, inches.
pub(super) const CLIMB_BL_WL_IN: [f32; 2] = [-19.25, 170.4];

/// The two live fuel gauges stand on the pedestal's fuel panel, second and fourth of its row of
/// five. There each gauge reads one tank; here the two repeat the pack's port and starboard sums.
pub(super) const fn fuel_dials() -> [(DialSpec, [f32; 2]); 2] {
    const fn gauge(slot: &'static str) -> DialSpec {
        DialSpec {
            slot,
            instrument: slot,
            centre: [0.0, 0.0],
            case_diameter_m: CASE_ENGINE_SMALL_M,
            dial_diameter_m: 0.044,
        }
    }
    [
        (gauge("fuel_qty_left"), [0.8, 0.6]),
        (gauge("fuel_qty_right"), [5.6, 0.6]),
    ]
}

/// Both pilots' compass and attitude displays, left to right. The attitude pictures sit
/// deeper: their horizons turn behind the board and the display beside them.
pub(super) const fn electronic_displays() -> [ElectronicDisplay; 4] {
    const PORT_WL_IN: f32 = 168.35;
    const STARBOARD_WL_IN: f32 = 168.85;
    [
        ElectronicDisplay {
            path: "/Wp3d/FlightDeck/InstrumentPanel/directional_gyro/directional_gyro",
            centre: board_xz(-29.85, PORT_WL_IN),
            depth_m: 0.0050,
        },
        ElectronicDisplay {
            path: "/Wp3d/FlightDeck/InstrumentPanel/gyro_horizon/gyro_horizon",
            centre: board_xz(-24.15, PORT_WL_IN),
            depth_m: 0.0085,
        },
        ElectronicDisplay {
            path: "/Wp3d/FlightDeck/InstrumentPanel/copilot_situation/display",
            centre: board_xz(23.3, STARBOARD_WL_IN),
            depth_m: 0.0050,
        },
        ElectronicDisplay {
            path: "/Wp3d/FlightDeck/InstrumentPanel/copilot_attitude/display",
            centre: board_xz(28.9, STARBOARD_WL_IN),
            depth_m: 0.0085,
        },
    ]
}

/// Rectangular cutouts for flat faces `(slot_path, centre_xz, half_wh)`.
pub(super) fn fixed_display_slots() -> [(&'static str, [f32; 2], [f32; 2]); 2] {
    [
        (
            "/Wp3d/FlightDeck/InstrumentPanel/master_caution_annunciator/empty",
            board_xz(12.1, 169.8),
            [0.88 * INCH_M, 3.55 * INCH_M],
        ),
        (
            "/Wp3d/FlightDeck/InstrumentPanel/gear_position/gauge",
            board_xz(17.3, 173.9),
            [1.85 * INCH_M, 0.95 * INCH_M],
        ),
    ]
}

/// Outer CW contour of the WP-3D main instrument board in panel-local `(x, z)` metres. Its upper
/// corners are cut back, which leaves a dark recess under the glareshield (`cockpit_01`).
pub(super) fn board_contour() -> Vec<[f32; 2]> {
    [
        (-40.0_f32, 168.0_f32),
        (-36.2, 170.2),
        (-32.6, 171.3),
        (-26.6, 172.7),
        (-23.4, 175.0),
        (-21.5, 175.6),
        (21.5, 175.6),
        (23.4, 175.4),
        (27.1, 172.8),
        (32.6, 171.8),
        (36.2, 170.2),
        (40.0, 168.0),
        (40.0, 159.6),
        (17.0, 159.6),
        (16.4, 161.6),
        (-16.4, 161.6),
        (-17.0, 159.6),
        (-40.0, 159.6),
    ]
    .map(|(bl, wl)| board_xz(bl, wl))
    .to_vec()
}
