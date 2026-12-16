//! Reserved 3D cockpit station architecture for the Lockheed P-38G-13-LO Lightning.
//!
//! The contract fixes the cockpit's frames, the design eyepoint, the seat reference
//! point, the instrument panel plane the gauges mount on, the gunsight mount, the
//! control column's floor attachment and the side-console envelopes, so interior detail
//! binds to them without altering the exterior airframe.
//!
//! Where each number comes from, in order of authority:
//! - AN 01-75F-2 general arrangement ([`crate::drawing`]): the windscreen base and top
//!   bow, the top hatch's frames, the sill line, the main beam.
//! - T.O. 01-75FG-2 (Lightning I service instructions, 1942), same station datum: the
//!   instrument panel at station 106, the armament compartment's aft bulkhead at
//!   station 95, the gunsight arm 118, and the ring-and-bead sight (ring on the
//!   windscreen frame at station 126, bead at station `97 3/8`, line of sight on
//!   waterline 34.2, three inches to port). Stated for the Lightning I and taken for the
//!   G; the waterline is taken as height above the fuselage reference line.
//! - AN 01-75FF-2 (P-38L-1 erection and maintenance instructions): figure 3's fuselage
//!   frame stations (`... 87 3/4, 95, 105, 115, 126 3/32, 135, 145 9/16, 162 1/4 ...
//!   236`; `126 3/32` is the general arrangement's windscreen top bow and `236` its
//!   gondola tail, so the sheets share a frame), and figure 367's armour arms: seat
//!   bottom 138.0, seat back 147.5, plate behind the seat 156.0.
//! - LeRoy Weber's P-38L-5-LO inboard profile (Superscale, 1958), a redraw read off a
//!   scan to about `2 in`, for the two floor levels.
//! - Derived here: the design eyepoint and the seat reference point (see
//!   [`DESIGN_EYE_FS_IN`]).

use crate::drawing::{
    INCH_M, WINDSCREEN_BASE_FS_IN, WINDSCREEN_TOP_FRAME_FS_IN, frl_to_z, fs_to_y,
};

/// Forward cockpit boundary in T.O. 01-75FG-2.
pub const FORWARD_BULKHEAD_FS_IN: f32 = 95.0;
/// Estimated hanger axis. The heel pins and the long edges in the
/// two wing negatives place this below and just aft of the board.
/// The aft bulkhead of the nose bay is a separate datum.
pub const RUDDER_PEDAL_FS_IN: f32 = 107.0;
/// Instrument panel board: station 106 (T.O. 01-75FG-2 section 11), an inch aft of
/// the station 105 frame of AN 01-75FF-2 figure 3.
pub const INSTRUMENT_PANEL_FS_IN: f32 = 106.0;
/// Estimated foot of the starboard column. The seams between its upright
/// and canvas collar in Z-4972 set the line to the floor. Its buttock
/// and the top of the arm also constrain one another in Z-4986.
pub const CONTROL_COLUMN_FS_IN: f32 = 120.25;
/// Centre of the wheel boss in the photographed wing-view pose. The
/// forward and aft travel stops cannot be read from the station drawing.
pub const CONTROL_WHEEL_HUB_FS_IN: f32 = 121.46;
/// Height of the wheel boss above the model origin in the wing views, m.
pub const CONTROL_WHEEL_HUB_Z_M: f32 = 0.4156;
/// Lateral displacement from the three-spoke intersection.
const CONTROL_WHEEL_HUB_X_M: f32 = -0.0070;
/// Estimated buttock of the column, inches to starboard.
pub const CONTROL_COLUMN_BL_IN: f32 = 10.25;
/// Armour plate behind and above the seat, just ahead of the main beam (AN 01-75FF-2
/// figure 367, arm 156.0; the general arrangement draws the hatch's aft frame at
/// `FS 154.3`).
pub const SEAT_ARMOUR_FS_IN: f32 = 156.0;
/// Main beam: the `35 %` chord line (AN 01-75F-2 plan view).
pub const MAIN_BEAM_FS_IN: f32 = 160.0;
/// Floor above the fuselage reference line: ahead of the nose-wheel well and over the
/// retracted nose wheel (secondary readings).
pub const FLOOR_ABOVE_FRL_IN: (f32, f32) = (-9.0, -6.0);
/// Stations between which the floor steps up over the retracted nose wheel.
pub const FLOOR_STEP_FS_IN: (f32, f32) = (128.0, 134.0);
/// Seat back recline from vertical (secondary reading of the seat detail), degrees.
pub const SEAT_BACK_RECLINE_DEG: f32 = 15.0;
/// Design eyepoint station: the head `3 in` ahead of a `3 in` headrest pad on the armour
/// plate, the eye `7 in` ahead of the back of the head. The top hatch's middle is
/// `FS 140.2`; the manuals' pilot arm is 138 and seat-back armour arm 147.5.
pub const DESIGN_EYE_FS_IN: f32 = SEAT_ARMOUR_FS_IN - 13.0;
/// Design eyepoint above the fuselage reference line: the canopy's inner top (`40.9 in`)
/// less `4.4 in` from eye to crown, `0.5 in` of helmet and `2 in` of clearance. The
/// auxiliary sight's line on waterline 34.2 is the same height within `0.2 in`.
pub const DESIGN_EYE_ABOVE_FRL_IN: f32 = 34.0;
/// Seat reference point (seat back meets seat pan) relative to the eyepoint, `(aft,
/// up)`: a `31.5 in` sitting eye height on the reclined back plus a `3 in` seat-pack
/// parachute puts it `33.4 in` below the eye, and the eye sits `7 in` ahead of the back
/// line, which leaves the point `0.5 in` aft of the eye.
pub const SEAT_REFERENCE_FROM_EYE_IN: (f32, f32) = (0.5, -33.4);
/// Estimated board crown at station 106. The three image planes,
/// fastener spacing on 43-2285, and clearance below the quarter posts
/// constrain this height. The last decimal is for registration.
pub const PANEL_TOP_ABOVE_FRL_IN: f32 = 26.8;
/// Gunsight behind the windscreen: station (T.O. 01-75FG-2 arm 118) and height above
/// the fuselage reference line (read off the Weber drawing's sight).
pub const GUNSIGHT_IN: (f32, f32) = (118.0, 29.0);
/// Auxiliary ring-and-bead sight (T.O. 01-75FG-2 section 11): the bead's station ahead
/// of the windscreen, the ring's on the windscreen frame, the sight line's waterline and
/// its offset to port, inches.
pub const BEAD_SIGHT_FS_IN: f32 = 97.375;
/// Station of the auxiliary sight's ring.
pub const RING_SIGHT_FS_IN: f32 = 126.0;
/// Waterline of the auxiliary sight's line, taken as height above the reference line.
pub const AUX_SIGHT_LINE_ABOVE_FRL_IN: f32 = 34.2;
/// The auxiliary sight line's offset to port of the ship centreline.
pub const AUX_SIGHT_PORT_IN: f32 = 3.0;

/// 3D rectangular mounting frame for an instrument panel or sub-stage attachment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelMountFrame {
    /// Target OpenUSD prim path in the vehicle stage.
    pub prim_path: &'static str,
    /// Center position `(x_right, y_fwd, z_up)` in aircraft metres.
    pub center_m: [f32; 3],
    /// Panel width along aircraft `X` in metres.
    pub width_m: f32,
    /// Panel height along tilted `Z` in metres.
    pub height_m: f32,
    /// Rake from vertical, positive for the upper edge forward, degrees.
    pub tilt_deg: f32,
}

/// Fuselage station (`FS`) frame reservation inside the central gondola.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StationBulkheadSpec {
    /// Lockheed fuselage station designation (e.g. `"FS 106"`).
    pub station_name: &'static str,
    /// Station number in inches aft of the nose datum (`FS 0`).
    pub station_in: f32,
    /// Longitudinal coordinate `y` in aircraft metres (`+Y` forward).
    pub y_m: f32,
    /// What stands at this station.
    pub description: &'static str,
}

/// Complete cockpit interior architectural contract for `P-38G-13-LO`.
#[derive(Clone, Debug, PartialEq)]
pub struct CockpitInteriorContract {
    /// Design pilot eye reference point `(x, y, z)` in aircraft metres.
    pub design_eyepoint_m: [f32; 3],
    /// Seat reference point, where the seat back meets the seat pan, in aircraft metres.
    pub seat_reference_point_m: [f32; 3],
    /// Seat back recline from vertical, degrees.
    pub seat_back_recline_deg: f32,
    /// Main flight and engine instrument panel board.
    pub main_instrument_panel: PanelMountFrame,
    /// The board's outline `[right, up]` about the panel frame's centre, m,
    /// clockwise as the pilot sees it from the lower left: an arched crown
    /// and a cut-out at the bottom for the control column.
    pub main_instrument_panel_outline_m: &'static [[f32; 2]],
    /// Optical reflector gunsight mount behind the windscreen.
    pub reflector_gunsight_mount: PanelMountFrame,
    /// Left side-console shelf (throttles, propeller and mixture levers).
    pub left_throttle_quadrant: PanelMountFrame,
    /// Right side-console shelf (flap lever and cooling controls).
    pub right_flap_cooling_console: PanelMountFrame,
    /// Floor attachment `(x, y, z)` of the control column, which stands on the starboard
    /// side and carries the wheel inboard on an arm.
    pub control_column_base_m: [f32; 3],
    /// Wheel centre in the authored wing-view pose, in aircraft metres.
    pub control_wheel_hub_m: [f32; 3],
    /// Model `y` of the rudder pedal pivots.
    pub rudder_pedal_pivot_y_m: f32,
    /// Model `z` of the floor ahead of the nose-wheel well and over it.
    pub floor_z_m: [f32; 2],
    /// Model `y` between which the floor steps from the first level to the second.
    pub floor_step_y_m: [f32; 2],
    /// Model `y` of the forward face of the seat-back armour plate.
    pub seat_armour_y_m: f32,
    /// Frames bounding the cockpit, nose to tail.
    pub bulkheads: &'static [StationBulkheadSpec],
}

const fn frame(
    station_name: &'static str,
    station_in: f32,
    description: &'static str,
) -> StationBulkheadSpec {
    StationBulkheadSpec {
        station_name,
        station_in,
        y_m: fs_to_y(station_in),
        description,
    }
}

/// G-13 panel, 43-2285. The outline and cases share a single metric
/// rectification of the recovered board. The scale assumes 2.475 in
/// between screw rows on the large four-hole mounts. The scan and
/// partial holes leave millimetre-scale uncertainties.
/// <https://aeroantique.com/products/p-38g-13-lo-lightening-instrument-panel-43-2285>
const P38G_PANEL_OUTLINE_M: &[[f32; 2]] = &[
    [-0.373161, -0.197300],
    [-0.374750, -0.090367],
    [-0.373386, -0.060648],
    [-0.369950, -0.048761],
    [-0.365563, -0.040279],
    [-0.357200, -0.026298],
    [-0.345677, -0.013629],
    [-0.330564, -0.002286],
    [-0.312764, 0.006033],
    [-0.299952, 0.016925],
    [-0.289871, 0.030798],
    [-0.277689, 0.054378],
    [-0.266864, 0.079235],
    [-0.257713, 0.094346],
    [-0.246790, 0.108561],
    [-0.234976, 0.120616],
    [-0.214844, 0.136276],
    [-0.188630, 0.151314],
    [-0.160793, 0.167510],
    [-0.146111, 0.184000],
    [-0.131428, 0.196239],
    [-0.116744, 0.202970],
    [-0.091759, 0.210627],
    [-0.066449, 0.216136],
    [-0.031460, 0.220465],
    [-0.009816, 0.222689],
    [0.012584, 0.222376],
    [0.030263, 0.220967],
    [0.050807, 0.218224],
    [0.077921, 0.211969],
    [0.099909, 0.207144],
    [0.116020, 0.202521],
    [0.128778, 0.195960],
    [0.140254, 0.184942],
    [0.151693, 0.173139],
    [0.165140, 0.162953],
    [0.186253, 0.151380],
    [0.207274, 0.143116],
    [0.223725, 0.127301],
    [0.240106, 0.112365],
    [0.255585, 0.092676],
    [0.271702, 0.061021],
    [0.287369, 0.033944],
    [0.298720, 0.019816],
    [0.307717, 0.011337],
    [0.325332, 0.003187],
    [0.337805, -0.003293],
    [0.350560, -0.016882],
    [0.359398, -0.028815],
    [0.366238, -0.043861],
    [0.371124, -0.058861],
    [0.373295, -0.073430],
    [0.373931, -0.086404],
    [0.373179, -0.193674],
    [0.372342, -0.199922],
    [0.370381, -0.203063],
    [0.367287, -0.203879],
    [0.358408, -0.203591],
    [0.354915, -0.204803],
    [0.353332, -0.208336],
    [0.352496, -0.214593],
    [0.350921, -0.217345],
    [0.348204, -0.218161],
    [0.245626, -0.221081],
    [0.131490, -0.221794],
    [0.117690, -0.221976],
    [0.110369, -0.221271],
    [0.102223, -0.219375],
    [0.096104, -0.217048],
    [0.089979, -0.213112],
    [0.085073, -0.208353],
    [0.077704, -0.197179],
    [0.064561, -0.170705],
    [0.055492, -0.154204],
    [0.048465, -0.141696],
    [0.043083, -0.135641],
    [0.037695, -0.132823],
    [0.031887, -0.131628],
    [0.024410, -0.131249],
    [-0.025728, -0.131435],
    [-0.032451, -0.131869],
    [-0.039179, -0.133530],
    [-0.045063, -0.137644],
    [-0.050104, -0.142986],
    [-0.055134, -0.152014],
    [-0.063510, -0.169659],
    [-0.074817, -0.195108],
    [-0.081113, -0.207029],
    [-0.087441, -0.213234],
    [-0.092936, -0.217389],
    [-0.102262, -0.221597],
    [-0.116306, -0.223417],
    [-0.134260, -0.222418],
    [-0.141556, -0.220458],
    [-0.147589, -0.216834],
    [-0.156673, -0.208712],
    [-0.165799, -0.198096],
    [-0.171434, -0.194852],
    [-0.176630, -0.193252],
    [-0.186583, -0.192937],
    [-0.217424, -0.193241],
    [-0.223944, -0.195380],
    [-0.231300, -0.202097],
    [-0.239933, -0.212988],
    [-0.248631, -0.218491],
    [-0.255184, -0.220650],
    [-0.267907, -0.222058],
    [-0.335654, -0.222078],
    [-0.342362, -0.220905],
    [-0.346868, -0.218025],
    [-0.349185, -0.212177],
    [-0.351928, -0.208009],
    [-0.355974, -0.206794],
    [-0.366731, -0.206913],
    [-0.370335, -0.206111],
    [-0.372169, -0.203606],
];

const P38G_BULKHEADS: &[StationBulkheadSpec] = &[
    frame("FS 95", FORWARD_BULKHEAD_FS_IN, "Cockpit forward bulkhead"),
    frame(
        "FS 100",
        WINDSCREEN_BASE_FS_IN,
        "Windscreen base on the sill line",
    ),
    frame(
        "FS 106",
        INSTRUMENT_PANEL_FS_IN,
        "Instrument panel board under the glare shield",
    ),
    frame(
        "FS 126",
        WINDSCREEN_TOP_FRAME_FS_IN,
        "Windscreen top bow and forward frame of the top hatch",
    ),
    frame(
        "FS 156",
        SEAT_ARMOUR_FS_IN,
        "Armour plate behind the seat, under the hatch's aft frame",
    ),
    frame(
        "FS 160",
        MAIN_BEAM_FS_IN,
        "Main beam carry-through behind the seat",
    ),
];

// Keep the survey origin fixed relative to the crown. The sheet is
// asymmetric about that origin, including the two lower cutaways.
const PANEL_CROWN_OFFSET_M: f32 = 0.22225;
const PANEL_HEIGHT_M: f32 = 0.44611;
const PANEL_WIDTH_M: f32 = 0.74868;
// Positive rake carries the upper row forward under the windscreen.
// The fit to the three plates does not support a tighter tolerance than 2 degrees.
const BOARD_RAKE_DEG: f32 = 5.75;
/// Side consoles: centre off the centreline, shelf height, and stations spanned.
const CONSOLE_X_M: f32 = 0.36;
const CONSOLE_Z_M: f32 = 0.16;
const CONSOLE_FS_IN: (f32, f32) = (112.0, 140.0);

/// Returns the reserved cockpit interior station contract for `P-38G-13-LO`.
#[must_use]
pub fn p38g_cockpit_contract() -> CockpitInteriorContract {
    let console_y = fs_to_y(0.5 * (CONSOLE_FS_IN.0 + CONSOLE_FS_IN.1));
    let console_len = fs_to_y(CONSOLE_FS_IN.0) - fs_to_y(CONSOLE_FS_IN.1);
    let console = |prim_path, side: f32| PanelMountFrame {
        prim_path,
        center_m: [side * CONSOLE_X_M, console_y, CONSOLE_Z_M],
        width_m: 0.14,
        height_m: console_len,
        tilt_deg: 0.0,
    };
    let floor = [
        frl_to_z(FLOOR_ABOVE_FRL_IN.0),
        frl_to_z(FLOOR_ABOVE_FRL_IN.1),
    ];
    let (seat_aft, seat_up) = SEAT_REFERENCE_FROM_EYE_IN;
    CockpitInteriorContract {
        design_eyepoint_m: [
            0.0,
            fs_to_y(DESIGN_EYE_FS_IN),
            frl_to_z(DESIGN_EYE_ABOVE_FRL_IN),
        ],
        seat_reference_point_m: [
            0.0,
            fs_to_y(DESIGN_EYE_FS_IN + seat_aft),
            frl_to_z(DESIGN_EYE_ABOVE_FRL_IN + seat_up),
        ],
        seat_back_recline_deg: SEAT_BACK_RECLINE_DEG,
        main_instrument_panel: PanelMountFrame {
            prim_path: "/P38g/CockpitInterior/InstrumentPanel/Board",
            center_m: [
                0.0,
                fs_to_y(INSTRUMENT_PANEL_FS_IN),
                frl_to_z(PANEL_TOP_ABOVE_FRL_IN) - PANEL_CROWN_OFFSET_M,
            ],
            width_m: PANEL_WIDTH_M,
            height_m: PANEL_HEIGHT_M,
            tilt_deg: BOARD_RAKE_DEG,
        },
        main_instrument_panel_outline_m: P38G_PANEL_OUTLINE_M,
        reflector_gunsight_mount: PanelMountFrame {
            prim_path: "/P38g/CockpitInterior/GunsightReflector",
            center_m: [0.0, fs_to_y(GUNSIGHT_IN.0), frl_to_z(GUNSIGHT_IN.1)],
            width_m: 0.12,
            height_m: 0.14,
            tilt_deg: 45.0,
        },
        left_throttle_quadrant: console("/P38g/CockpitInterior/LeftThrottleConsole", -1.0),
        right_flap_cooling_console: console("/P38g/CockpitInterior/RightFlapConsole", 1.0),
        control_column_base_m: [
            CONTROL_COLUMN_BL_IN * INCH_M,
            fs_to_y(CONTROL_COLUMN_FS_IN),
            floor[0],
        ],
        control_wheel_hub_m: [
            CONTROL_WHEEL_HUB_X_M,
            fs_to_y(CONTROL_WHEEL_HUB_FS_IN),
            CONTROL_WHEEL_HUB_Z_M,
        ],
        rudder_pedal_pivot_y_m: fs_to_y(RUDDER_PEDAL_FS_IN),
        floor_z_m: floor,
        floor_step_y_m: [fs_to_y(FLOOR_STEP_FS_IN.0), fs_to_y(FLOOR_STEP_FS_IN.1)],
        seat_armour_y_m: fs_to_y(SEAT_ARMOUR_FS_IN),
        bulkheads: P38G_BULKHEADS,
    }
}
