//! Where the cabin's racks, lockers, and seats stand.
//!
//! Stations and buttock lines are read off NOAA's own floor plan of N42RF for SENEX 2013
//! (`layout_senex_2013_n42rf`; the N43RF plans of 2010 and 2015 use the same base drawing). The
//! drawing was scaled on five known stations with an RMS error of 2 in; the port entry door,
//! held back from the fit, came out within 3 in. Heights are not in a plan: they come from the
//! photographs named beside each builder, or are estimates.

use super::seats::SeatPlace;

/// Aft faces of the flight director's rack (port) and the navigator's (starboard).
pub(super) const FORWARD_FACE_FS: f32 = 332.0;
/// Port electronics lockers `[fore, aft]`.
pub(super) const ELECTRONICS_FS: [f32; 2] = [381.0, 431.0];
/// Starboard electrical load centre `[fore, aft]`.
pub(super) const LOAD_CENTRE_FS: [f32; 2] = [376.5, 438.5];
/// Aft face of the starboard rack behind the load centre (station C3X).
pub(super) const C3X_FACE_FS: f32 = 469.0;
/// Aft face of port station 2.
pub(super) const STATION_2_FACE_FS: f32 = 488.0;
/// Port station 3: forward face of its tower and aft face of its consoles. The plan makes it
/// 30 in deep; it stops short here to clear the window at `FS 559.5`.
pub(super) const STATION_3_FS: [f32; 2] = [530.5, 551.5];
/// Aft face of port station 4.
pub(super) const STATION_4_FACE_FS: f32 = 635.5;
/// Long starboard unit over the wing box `[fore, aft]`.
pub(super) const OVERWING_FS: [f32; 2] = [521.0, 613.0];
/// Forward face of the starboard rack aft of the launch chutes. The plan puts it at `FS 849`;
/// it is drawn 3 in forward of that, so that its aft end clears the bubble window.
pub(super) const AFT_RACK_FACE_FS: f32 = 846.0;
/// Starboard locker, table, and seat aft of the bubble window `[fore, aft]`.
pub(super) const STARBOARD_REST_FS: [[f32; 2]; 3] =
    [[917.0, 951.0], [953.0, 965.0], [967.0, 994.0]];
/// Port dinette seat, table, galley, and end lockers `[fore, aft]`.
pub(super) const DINETTE_SEAT_FS: [f32; 2] = [981.0, 1009.0];
/// Dinette table under the porthole at `FS 1018`.
pub(super) const DINETTE_TABLE_FS: [f32; 2] = [1009.5, 1029.5];
/// Galley cabinet aft of the table.
pub(super) const GALLEY_FS: [f32; 2] = [1030.0, 1057.0];
/// Lavatory compartment.
pub(super) const LAVATORY_FS: [f32; 2] = [1008.0, 1115.0];

const fn seat(fs: f32, bl: f32, yaw_deg: f32, vest: bool, arms_up: bool) -> SeatPlace {
    SeatPlace {
        at: [fs, bl],
        yaw_deg,
        vest,
        arms_up,
    }
}

/// Crew seats of the plan; all of them swivel. The dropsonde operator's place is measured in
/// `cabin_03`. The port seat across from it faces forward as in `cabin_07` and `cabin_08`; in
/// `ext_13` it is turned aft.
pub(super) const SEATS: [SeatPlace; 9] = [
    seat(353.0, -39.0, -8.0, true, false),
    seat(352.0, 42.0, 10.0, true, true),
    seat(509.0, -38.0, 14.0, false, false),
    seat(578.0, -24.6, 5.0, true, true),
    seat(579.0, -48.6, -3.0, false, true),
    seat(658.0, -38.0, -10.0, false, false),
    seat(762.0, -40.0, 9.0, true, true),
    seat(765.0, 40.0, -110.0, true, true),
    seat(894.0, -37.0, -58.0, false, true),
];
