//! Reserved 3D flight-deck and pressurized scientific mission cabin station contract
//! for the Lockheed WP-3D Orion (`vehicles/wp3d/design/cockpit_and_cabin_survey.json`).
//!
//! Locks the 3-crew flight deck (Captain, Co-Pilot, Flight Engineer), panel mounting
//! frames, windshield sill/header anchors, structural bulkheads, cabin floor & four
//! seat track rails, scientific consoles, AVAPS dropsonde launch chutes, and port
//! aft entry door so exterior and interior builders mate cleanly with zero drift.

use crate::drawing::{INCH_M, bl_to_x, fs_to_y, wl_to_z};

// --- Flight deck structural stations (inches) ---

/// Canted forward pressure bulkhead `[top_fs, bottom_fs]` (NASA `548-HDBK-0001` Sec 2.2.9).
pub const FWD_PRESSURE_BULKHEAD_FS_IN: (f32, f32) = (166.0, 180.0);
/// Centre windshield base sill station, inches.
pub const WINDSCREEN_BASE_FS_IN: f32 = 184.0;
/// Centre windshield base sill waterline, inches.
pub const WINDSCREEN_SILL_WL_IN: f32 = 180.6;
/// Windshield upper header waterline, inches.
pub const WINDSCREEN_HEADER_WL_IN: f32 = 192.6;
/// Sill waterline of the side windows, where the lower sidewalls stop, inches.
pub const SIDE_WINDOW_SILL_WL_IN: f32 = 169.0;
/// Rudder pedal pivot station, inches.
pub const RUDDER_PEDAL_FS_IN: f32 = 197.0;
/// Main instrument panel board plane station (`8°` top-aft rake), inches.
pub const MAIN_PANEL_FS_IN: f32 = 206.0;
/// Waterline of the main instrument board's reference centre, inches.
pub const MAIN_PANEL_WL_IN: f32 = 168.0;
/// Dual control column floor attachment station, inches.
pub const CONTROL_COLUMN_FS_IN: f32 = 211.0;
/// Pilot / Co-Pilot seat reference point station, inches.
pub const PILOT_SRP_FS_IN: f32 = 241.0;
/// Pilot / Co-Pilot seat reference point waterline, inches.
pub const PILOT_SRP_WL_IN: f32 = 154.0;
/// Pilot / Co-Pilot lateral buttline (`±24 in`), inches.
pub const PILOT_BL_IN: f32 = 24.0;
/// Pilot / Co-Pilot design eyepoint station and waterline, inches.
///
/// In `ext_09` the captain's eyes back-project to `FS 236.5`, `WL 182.8` at this buttline while
/// leaning toward the camera, so the upright eyepoint is taken an inch higher.
pub const PILOT_EYE_FS_WL_IN: (f32, f32) = (237.0, 184.0);
/// Flight Engineer elevated centre seat eyepoint station and waterline, inches.
pub const FLIGHT_ENGINEER_EYE_FS_WL_IN: (f32, f32) = (252.0, 178.5);
/// Flight-deck floor waterline, inches.
///
/// Inferred: 50 in below the measured eyepoint, a normal seated eye height, which puts the
/// flight deck one step above the cabin floor.
pub const FLIGHT_DECK_FLOOR_WL_IN: f32 = 134.0;
/// Aft flight-deck bulkhead / cabin doorway curtain station, inches.
pub const COCKPIT_AFT_BULKHEAD_FS_IN: f32 = 295.0;
/// Aft cabin pressure bulkhead station (NASA `548-HDBK-0001` Sec 2.2.9), inches.
pub const AFT_PRESSURE_BULKHEAD_FS_IN: f32 = 1117.0;

// --- Pressurized cabin floor & seat track rails (inches) ---

/// Pressurized cabin & flight-deck floor top waterline (NASA Fig 4-2), inches.
pub const CABIN_FLOOR_WL_IN: f32 = 126.0;
/// Cabin ceiling lining crown waterline (`WL 126 + 83 in` headroom), inches.
pub const CABIN_CEILING_WL_IN: f32 = 209.0;
/// Four longitudinal cabin floor seat track buttlines (NASA Fig 4-2), inches.
pub const FLOOR_SEAT_TRACK_BL_IN: [f32; 4] = [-45.6, -14.1, 14.1, 45.6];
/// Upper & lower cabin sidewall seat track waterlines (NASA Fig 4-2), inches.
pub const SIDEWALL_TRACK_WL_IN: [f32; 2] = [126.0, 174.0];

// --- Port entry door & AVAPS dropsonde chutes (inches) ---

/// Port main cabin entry plug door `[fore_fs, aft_fs]` (`28 in W x 72 in H`), inches.
///
/// Interpolated between the badge and the aft bubble window in the open-door hangar view
/// `ext_12`; expect an error of up to 5 in.
pub const PORT_ENTRY_DOOR_FS_IN: (f32, f32) = (829.0, 857.0);
/// Deck openings of the free-fall chute and sonde launcher `[fore_fs, aft_fs, bl]`, inches.
///
/// Read off `cabin_03` after solving its camera against the starboard window at FS 753 and the
/// AVAPS rack; expect an error of up to 6 in. The tubes slope aft to the belly fairings.
pub const AVAPS_LAUNCH_CHUTE_FS_BL_IN: [f32; 3] = [785.0, 803.0, 32.0];

/// 3D rectangular mounting frame for an instrument panel, console, or overhead bank.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelMountFrame {
    /// Target OpenUSD prim path in the vehicle stage.
    pub prim_path: &'static str,
    /// Center position `(x_right, y_fwd, z_up)` in aircraft metres.
    pub center_m: [f32; 3],
    /// Width along local lateral axis, metres.
    pub width_m: f32,
    /// Height along local vertical/sloped axis, metres.
    pub height_m: f32,
    /// Rake from vertical (positive tilts upper edge aft toward crew), degrees.
    pub tilt_deg: f32,
}

/// Structural bulkhead station reservation along the pressurized fuselage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StationBulkheadSpec {
    /// Lockheed fuselage station label (e.g. `"FS 295"`).
    pub station_name: &'static str,
    /// Station number in inches aft of datum.
    pub station_in: f32,
    /// Longitudinal model coordinate `y` (`+Y` forward), metres.
    pub y_m: f32,
    /// Architectural role at this station.
    pub description: &'static str,
}

/// Seated flight-deck crew station (eyepoint, SRP, and lateral offset).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrewStationSpec {
    /// Station name (`"Captain"`, `"CoPilot"`, `"FlightEngineer"`).
    pub role_name: &'static str,
    /// Design eyepoint `(x_right, y_fwd, z_up)`, metres.
    pub design_eyepoint_m: [f32; 3],
    /// Seat reference point `(x_right, y_fwd, z_up)`, metres.
    pub seat_reference_point_m: [f32; 3],
    /// Seat back recline from vertical, degrees.
    pub seat_back_recline_deg: f32,
}

/// Mission-cabin scientific workstation or equipment bay envelope.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CabinWorkstationSpec {
    /// Workstation identifier.
    pub id: &'static str,
    /// Fore/aft fuselage station span `[fore_fs_in, aft_fs_in]`, inches.
    pub fs_range_in: [f32; 2],
    /// Lateral buttline span `[min_bl_in, max_bl_in]`, inches.
    pub bl_range_in: [f32; 2],
    /// Centre point in aircraft metres.
    pub center_m: [f32; 3],
    /// Description of mission equipment at this zone.
    pub description: &'static str,
}

/// Complete flight-deck and pressurized mission-cabin architectural contract for `WP-3D`.
#[derive(Clone, Debug, PartialEq)]
pub struct Wp3dInteriorContract {
    /// Captain (left seat) eyepoint `(x, y, z)` in aircraft metres — default pilot camera origin.
    pub design_eyepoint_m: [f32; 3],
    /// All three flight-deck crew stations (Captain, Co-Pilot, Flight Engineer).
    pub crew_stations: [CrewStationSpec; 3],
    /// Full main flight & engine instrument panel board frame.
    pub main_instrument_panel: PanelMountFrame,
    /// Center 4-column × 4-row Allison `T56-A-14` engine gauge sub-frame.
    pub center_engine_stack: PanelMountFrame,
    /// Center-left weather radar & tactical display sub-frame.
    pub weather_radar_panel: PanelMountFrame,
    /// Center dual-quadrant power-lever pedestal & fuel/AFCS deck.
    pub center_pedestal: PanelMountFrame,
    /// Overhead electrical, start, anti-ice, and oil-gauge switch panel.
    pub overhead_panel: PanelMountFrame,
    /// Left and right control column floor bases `[port, starboard]`, metres.
    pub control_column_bases_m: [[f32; 3]; 2],
    /// Left and right Lockheed W-yoke hub centres `[port, starboard]`, metres.
    pub control_wheel_hubs_m: [[f32; 3]; 2],
    /// Model `y` of the dual rudder pedal pivots, metres.
    pub rudder_pedal_pivot_y_m: f32,
    /// Pressurized cabin floor height `z`, metres.
    pub floor_z_m: f32,
    /// Flight-deck floor height `z`, one step above the cabin floor, metres.
    pub flight_deck_floor_z_m: f32,
    /// Pressurized cabin ceiling crown height `z`, metres.
    pub ceiling_z_m: f32,
    /// Lateral `x` positions of the four cabin floor seat tracks, metres.
    pub floor_seat_tracks_x_m: [f32; 4],
    /// AVAPS GPS dropsonde & AXBT floor launch chute centre `(x, y, z)`, metres.
    pub dropsonde_launcher_m: [f32; 3],
    /// Port main entry plug door centre `(x, y, z)`, metres.
    pub port_entry_door_m: [f32; 3],
    /// Major structural bulkheads nose-to-tail.
    pub bulkheads: &'static [StationBulkheadSpec],
    /// Mission-cabin scientific workstation zones nose-to-tail.
    pub mission_workstations: &'static [CabinWorkstationSpec],
}

const fn bulkhead(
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

const fn workstation(
    id: &'static str,
    fs_range_in: [f32; 2],
    bl_range_in: [f32; 2],
    wl_center_in: f32,
    description: &'static str,
) -> CabinWorkstationSpec {
    let [fs0, fs1] = fs_range_in;
    let [bl0, bl1] = bl_range_in;
    CabinWorkstationSpec {
        id,
        fs_range_in,
        bl_range_in,
        center_m: [
            bl_to_x(0.5 * (bl0 + bl1)),
            fs_to_y(0.5 * (fs0 + fs1)),
            wl_to_z(wl_center_in),
        ],
        description,
    }
}

const WP3D_BULKHEADS: &[StationBulkheadSpec] = &[
    bulkhead("FS 166", 166.0, "Canted forward pressure bulkhead (top)"),
    bulkhead(
        "FS 206",
        MAIN_PANEL_FS_IN,
        "Main flight and engine instrument panel",
    ),
    bulkhead(
        "FS 295",
        COCKPIT_AFT_BULKHEAD_FS_IN,
        "Flight-deck aft bulkhead and doorway curtain",
    ),
    bulkhead("FS 571.2", 571.2, "Forward main wing structural ring"),
    bulkhead("FS 695.1", 695.1, "Aft main wing structural ring"),
    bulkhead(
        "FS 829",
        PORT_ENTRY_DOOR_FS_IN.0,
        "Port main cabin entry plug door forward jamb",
    ),
    bulkhead(
        "FS 1117",
        AFT_PRESSURE_BULKHEAD_FS_IN,
        "Aft cabin pressure bulkhead",
    ),
];

const WP3D_WORKSTATIONS: &[CabinWorkstationSpec] = &[
    workstation(
        "flight_director_port",
        [310.0, 395.0],
        [-56.0, -14.0],
        152.0,
        "Flight Director / Navigator dual-monitor console at forward port bubble window",
    ),
    workstation(
        "avionics_cloud_physics_stbd",
        [300.0, 395.0],
        [14.0, 56.0],
        152.0,
        "Forward avionics and WCM-2000 cloud microphysics rack at forward starboard bubble window",
    ),
    workstation(
        "electrical_load_center_stbd",
        [405.0, 610.0],
        [16.0, 56.0],
        154.0,
        "115V 60Hz/400Hz & 28VDC Electrical Load Center and LF/TDR radar processing racks",
    ),
    workstation(
        "radar_scientist_port",
        [445.0, 695.0],
        [-56.0, -14.0],
        154.0,
        "Radar Scientist & Atmospheric Chemistry 19-in double-bay racks and orange swivel seats",
    ),
    workstation(
        "avaps_dropsonde_stbd_aft",
        [705.0, 845.0],
        [12.0, 56.0],
        148.0,
        "AVAPS GPS dropsonde telemetry rack, operator seat, and twin 45-deg floor launch chutes",
    ),
    workstation(
        "aft_galley_lavatory",
        [985.0, 1117.0],
        [-52.0, 52.0],
        156.0,
        "Aft galley cabinet, lavatory enclosure, and rest lockers ahead of FS 1117 bulkhead",
    ),
];

const fn crew_stations() -> [CrewStationSpec; 3] {
    [
        CrewStationSpec {
            role_name: "Captain",
            design_eyepoint_m: [
                bl_to_x(-PILOT_BL_IN),
                fs_to_y(PILOT_EYE_FS_WL_IN.0),
                wl_to_z(PILOT_EYE_FS_WL_IN.1),
            ],
            seat_reference_point_m: [
                bl_to_x(-PILOT_BL_IN),
                fs_to_y(PILOT_SRP_FS_IN),
                wl_to_z(PILOT_SRP_WL_IN),
            ],
            seat_back_recline_deg: 13.0,
        },
        CrewStationSpec {
            role_name: "CoPilot",
            design_eyepoint_m: [
                bl_to_x(PILOT_BL_IN),
                fs_to_y(PILOT_EYE_FS_WL_IN.0),
                wl_to_z(PILOT_EYE_FS_WL_IN.1),
            ],
            seat_reference_point_m: [
                bl_to_x(PILOT_BL_IN),
                fs_to_y(PILOT_SRP_FS_IN),
                wl_to_z(PILOT_SRP_WL_IN),
            ],
            seat_back_recline_deg: 13.0,
        },
        CrewStationSpec {
            role_name: "FlightEngineer",
            design_eyepoint_m: [
                0.0,
                fs_to_y(FLIGHT_ENGINEER_EYE_FS_WL_IN.0),
                wl_to_z(FLIGHT_ENGINEER_EYE_FS_WL_IN.1),
            ],
            seat_reference_point_m: [0.0, fs_to_y(254.0), wl_to_z(147.0)],
            seat_back_recline_deg: 10.0,
        },
    ]
}

const fn panel_frames() -> [PanelMountFrame; 5] {
    [
        PanelMountFrame {
            prim_path: "/Wp3d/FlightDeck/InstrumentPanel/Board",
            center_m: [0.0, fs_to_y(MAIN_PANEL_FS_IN), wl_to_z(MAIN_PANEL_WL_IN)],
            width_m: 80.0 * INCH_M,
            height_m: 16.0 * INCH_M,
            tilt_deg: 8.0,
        },
        PanelMountFrame {
            prim_path: "/Wp3d/FlightDeck/InstrumentPanel/EngineStack",
            center_m: [bl_to_x(5.2), fs_to_y(MAIN_PANEL_FS_IN), wl_to_z(168.75)],
            width_m: 18.1 * INCH_M,
            height_m: 13.5 * INCH_M,
            tilt_deg: 8.0,
        },
        PanelMountFrame {
            prim_path: "/Wp3d/FlightDeck/InstrumentPanel/WeatherRadar",
            center_m: [bl_to_x(-10.3), fs_to_y(MAIN_PANEL_FS_IN), wl_to_z(168.75)],
            width_m: 12.6 * INCH_M,
            height_m: 13.5 * INCH_M,
            tilt_deg: 8.0,
        },
        PanelMountFrame {
            prim_path: "/Wp3d/FlightDeck/CenterPedestal",
            center_m: [0.0, fs_to_y(219.0), wl_to_z(148.0)],
            width_m: 33.4 * INCH_M,
            height_m: 28.0 * INCH_M,
            tilt_deg: 0.0,
        },
        PanelMountFrame {
            prim_path: "/Wp3d/FlightDeck/OverheadPanel",
            center_m: [0.0, fs_to_y(217.3), wl_to_z(196.85)],
            width_m: 77.5 * INCH_M,
            height_m: 23.6 * INCH_M,
            tilt_deg: -74.0,
        },
    ]
}

/// Returns the locked 3-crew flight-deck and mission-cabin interior contract for `WP-3D`.
#[must_use]
pub fn wp3d_cockpit_contract() -> Wp3dInteriorContract {
    let floor_z = wl_to_z(CABIN_FLOOR_WL_IN);
    let deck_z = wl_to_z(FLIGHT_DECK_FLOOR_WL_IN);
    let crew = crew_stations();
    let [captain, ..] = crew;
    let [main_panel, engine_stack, radar_panel, pedestal, overhead] = panel_frames();
    let [chute_fore, chute_aft, chute_bl] = AVAPS_LAUNCH_CHUTE_FS_BL_IN;
    Wp3dInteriorContract {
        design_eyepoint_m: captain.design_eyepoint_m,
        crew_stations: crew,
        main_instrument_panel: main_panel,
        center_engine_stack: engine_stack,
        weather_radar_panel: radar_panel,
        center_pedestal: pedestal,
        overhead_panel: overhead,
        control_column_bases_m: [
            [bl_to_x(-PILOT_BL_IN), fs_to_y(CONTROL_COLUMN_FS_IN), deck_z],
            [bl_to_x(PILOT_BL_IN), fs_to_y(CONTROL_COLUMN_FS_IN), deck_z],
        ],
        control_wheel_hubs_m: [
            [bl_to_x(-PILOT_BL_IN), fs_to_y(219.0), wl_to_z(166.5)],
            [bl_to_x(PILOT_BL_IN), fs_to_y(219.0), wl_to_z(166.5)],
        ],
        rudder_pedal_pivot_y_m: fs_to_y(RUDDER_PEDAL_FS_IN),
        floor_z_m: floor_z,
        flight_deck_floor_z_m: deck_z,
        ceiling_z_m: wl_to_z(CABIN_CEILING_WL_IN),
        floor_seat_tracks_x_m: FLOOR_SEAT_TRACK_BL_IN.map(bl_to_x),
        dropsonde_launcher_m: [
            bl_to_x(chute_bl),
            fs_to_y(0.5 * (chute_fore + chute_aft)),
            wl_to_z(138.0),
        ],
        port_entry_door_m: [
            bl_to_x(-65.0),
            fs_to_y(0.5 * (PORT_ENTRY_DOOR_FS_IN.0 + PORT_ENTRY_DOOR_FS_IN.1)),
            wl_to_z(162.0),
        ],
        bulkheads: WP3D_BULKHEADS,
        mission_workstations: WP3D_WORKSTATIONS,
    }
}
