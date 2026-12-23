//! Main instrument panel dial positions, fixed-artwork slot apertures, and board contour
//! for the Lockheed WP-3D Orion (`FS 206`, 8° rake).
//!
//! Spacing was scaled from the N42RF cockpit photograph `cockpit_01`, taking its 3.6 in engine
//! column pitch from the `3-1/8 in` cases in `cockpit_04`.

use super::panel_bezels::{DIAL_FRACTION, DialSpec};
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
/// Large 4-1/4 in ADI/HSI flight director case diameter, metres.
const CASE_425_M: f32 = 4.25 * INCH_M;

/// Converts `(BL_in, WL_in)` on the main board into panel-local `[x_m, z_m]`.
pub(super) const fn board_xz(bl_in: f32, wl_in: f32) -> [f32; 2] {
    [bl_to_x(bl_in), wl_to_z(wl_in) - wl_to_z(MAIN_PANEL_WL_IN)]
}

const fn live_dial(
    slot: &'static str,
    instrument: &'static str,
    bl_in: f32,
    wl_in: f32,
    case_dia: f32,
    dial_dia: f32,
    orange_bezel: bool,
) -> DialSpec {
    DialSpec {
        slot,
        instrument: Some(instrument),
        centre: board_xz(bl_in, wl_in),
        case_diameter_m: case_dia,
        dial_diameter_m: dial_dia,
        orange_bezel,
        sculpted_angle_rad: 0.0,
    }
}

const fn sculpted_dial(
    slot: &'static str,
    bl_in: f32,
    wl_in: f32,
    case_dia: f32,
    angle_rad: f32,
) -> DialSpec {
    DialSpec {
        slot,
        instrument: None,
        centre: board_xz(bl_in, wl_in),
        case_diameter_m: case_dia,
        dial_diameter_m: case_dia * DIAL_FRACTION,
        orange_bezel: false,
        sculpted_angle_rad: angle_rad,
    }
}

/// All 25 main-panel live Indicate slots + 20 sculpted analog Co-Pilot/Standby/FE dials.
pub(super) fn board_dials() -> Vec<DialSpec> {
    let mut d = Vec::with_capacity(45);
    d.extend(captain_and_fuel_dials());
    d.extend(engine_matrix_dials());
    d.extend(sculpted_dials());
    d
}

fn captain_and_fuel_dials() -> [DialSpec; 9] {
    let f4 = CASE_425_M * DIAL_FRACTION;
    let f3 = CASE_3125_M * DIAL_FRACTION;
    let f2 = CASE_225_M * DIAL_FRACTION;
    [
        live_dial(
            "gyro_horizon",
            "gyro_horizon",
            -25.2,
            170.6,
            CASE_425_M,
            f4,
            false,
        ),
        live_dial(
            "directional_gyro",
            "directional_gyro",
            -25.2,
            165.8,
            CASE_425_M,
            f4,
            false,
        ),
        live_dial(
            "flight_airspeed",
            "airspeed",
            -29.7,
            170.9,
            CASE_3125_M,
            0.072,
            false,
        ),
        live_dial(
            "flight_altimeter",
            "altimeter",
            -20.7,
            170.9,
            CASE_3125_M,
            0.072,
            false,
        ),
        live_dial(
            "turn_and_bank",
            "turn_and_bank",
            -29.7,
            166.9,
            CASE_3125_M,
            f3,
            false,
        ),
        live_dial(
            "flight_vertical_speed",
            "vertical_speed",
            -20.7,
            166.9,
            CASE_3125_M,
            0.072,
            false,
        ),
        live_dial("clock", "clock", -33.2, 171.4, CASE_225_M, f2, false),
        live_dial(
            "fuel_qty_left",
            "fuel_qty_left",
            -14.6,
            163.4,
            CASE_225_M,
            0.049,
            false,
        ),
        live_dial(
            "fuel_qty_right",
            "fuel_qty_right",
            -6.0,
            163.4,
            CASE_225_M,
            0.049,
            false,
        ),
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
        out.push(live_dial(tq_s, tq_i, bl, 171.7, CASE_3125_M, 0.072, false));
        out.push(live_dial(tit_s, tit_i, bl, 168.2, CASE_3125_M, 0.072, true));
        out.push(live_dial(
            rpm_s,
            rpm_i,
            bl,
            165.6,
            CASE_ENGINE_SMALL_M,
            0.044,
            false,
        ));
        out.push(live_dial(
            ff_s,
            ff_i,
            bl,
            163.4,
            CASE_ENGINE_SMALL_M,
            0.044,
            false,
        ));
    }
    out
}

fn sculpted_dials() -> [DialSpec; 20] {
    [
        sculpted_dial("pilot_rmi", -29.7, 162.9, CASE_3125_M, 0.45),
        sculpted_dial("pilot_radalt", -20.7, 162.9, CASE_3125_M, -1.10),
        sculpted_dial("pilot_aoa", -33.2, 168.6, CASE_225_M, 0.85),
        sculpted_dial("standby_adi", -17.8, 172.3, CASE_225_M, 0.0),
        sculpted_dial("standby_asi", -17.8, 169.6, CASE_225_M, 1.45),
        sculpted_dial("standby_alt", -17.8, 166.9, CASE_225_M, 0.65),
        sculpted_dial("hyd_brake_press", 11.8, 163.6, CASE_225_M, 1.85),
        sculpted_dial("flap_position", 15.8, 169.4, CASE_225_M, -0.75),
        sculpted_dial("cabin_alt_diff", 18.7, 168.4, CASE_3125_M, 0.95),
        sculpted_dial("copilot_adi", 26.6, 170.6, CASE_425_M, 0.0),
        sculpted_dial("copilot_hsi", 26.6, 165.8, CASE_425_M, 0.35),
        sculpted_dial("copilot_asi", 22.1, 170.9, CASE_3125_M, 1.55),
        sculpted_dial("copilot_altimeter", 31.1, 170.9, CASE_3125_M, 0.60),
        sculpted_dial("copilot_rmi", 22.1, 166.9, CASE_3125_M, -0.40),
        sculpted_dial("copilot_vsi", 31.1, 166.9, CASE_3125_M, -1.57),
        sculpted_dial("copilot_turn_slip", 31.1, 162.9, CASE_3125_M, 0.0),
        sculpted_dial("copilot_radalt", 22.1, 162.9, CASE_3125_M, -1.05),
        sculpted_dial("copilot_clock", 34.6, 171.4, CASE_225_M, 0.52),
        sculpted_dial("fe_oil_monitor", 34.6, 168.6, CASE_225_M, 1.25),
        sculpted_dial("fe_elec_monitor", 34.6, 165.8, CASE_225_M, 0.90),
    ]
}

/// Weather radar indicator centre `[BL, WL]` and half-size, inches.
pub(super) const RADAR_BL_WL_IN: [f32; 2] = [-10.3, 170.1];
/// Half-width of the square weather radar screen, inches.
pub(super) const RADAR_HALF_IN: f32 = 4.05;
/// Landing gear position indicator centre `[BL, WL]`, inches.
pub(super) const GEAR_INDICATOR_BL_WL_IN: [f32; 2] = [17.2, 172.7];

/// Rectangular fixed-artwork cutouts `(slot_path, centre_xz, half_wh)`.
pub(super) fn fixed_display_slots() -> [(&'static str, [f32; 2], [f32; 2]); 3] {
    let [radar_bl, radar_wl] = RADAR_BL_WL_IN;
    let [gear_bl, gear_wl] = GEAR_INDICATOR_BL_WL_IN;
    [
        (
            "/Wp3d/FlightDeck/InstrumentPanel/weather_radar_ppi/empty",
            board_xz(radar_bl, radar_wl),
            [RADAR_HALF_IN * INCH_M; 2],
        ),
        (
            "/Wp3d/FlightDeck/InstrumentPanel/master_caution_annunciator/empty",
            board_xz(12.1, 169.8),
            [0.88 * INCH_M, 3.55 * INCH_M],
        ),
        (
            "/Wp3d/FlightDeck/InstrumentPanel/gear_and_flap_indicator/empty",
            board_xz(gear_bl, gear_wl),
            [1.62 * INCH_M; 2],
        ),
    ]
}

/// Outer CW contour of the WP-3D main instrument board in panel-local `(x, z)` metres.
pub(super) fn board_contour() -> Vec<[f32; 2]> {
    [
        (-40.0_f32, 168.0_f32),
        (-36.0, 172.6),
        (-30.0, 174.4),
        (-20.0, 175.6),
        (20.0, 175.6),
        (30.0, 174.4),
        (36.0, 172.6),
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
