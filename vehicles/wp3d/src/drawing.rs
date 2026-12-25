//! Reference dimensions and station conversions for the Lockheed WP-3D Orion
//! (`N43RF` "Miss Piggy" / `N42RF` "Kermit"), sourced from NASA `548-HDBK-0001`
//! (Lockheed Model 185/285 general arrangement, Fig 2-2 & Sec 2.2) and calibrated
//! NOAA WP-3D multi-angle photography.
//!
//! Coordinate frames:
//! - Factory / Lockheed structural: `FS` aft, `BL` right (+ starboard / - port), `WL` up (inches).
//! - OpenUSD / modeling frame: `+X` right (`BL`), `+Y` forward (`-FS`), `+Z` up (`WL`), metres.
//!   Origin at `(FS 588.06 [0.25 MAC], BL 0.0, WL 150.0 [fuselage barrel centerline])`.
//! - `syspack.json` / FRD body: `+X` forward, `+Y` right, `+Z` down, metres.

use glam::Vec3;

/// Digitised general arrangement and station tables (`vehicles/wp3d/design/`).
pub const GENERAL_ARRANGEMENT_JSON: &str = include_str!("../design/wp3d_general_arrangement.json");
/// Flight deck and scientific mission cabin station survey JSON.
pub const COCKPIT_CABIN_SURVEY_JSON: &str = include_str!("../design/cockpit_and_cabin_survey.json");
/// Specialized WP-3D meteorological equipment and classic NOAA livery spec JSON.
pub const EQUIPMENT_LIVERY_JSON: &str =
    include_str!("../design/wp3d_equipment_and_livery_spec.json");

/// Metres per inch.
pub const INCH_M: f32 = 0.0254;
/// Longitudinal datum origin (`0.25` wing MAC, NASA `548-HDBK-0001` Sec 2.2.2), inches.
pub const DATUM_FS_IN: f32 = 588.06;
/// Vertical datum origin (fuselage constant-barrel cylinder centreline, Fig 4-2), inches.
pub const DATUM_WL_IN: f32 = 150.0;

// --- Overall envelope callouts (inches) ---

/// Wingtip-to-wingtip span (`99 ft 8 in`, Fig 2-2), inches.
pub const SPAN_TIP_TO_TIP_IN: f32 = 1196.0;
/// Aerodynamic wing span (`99 ft 0 in`, Sec 2.2.2), inches.
pub const SPAN_AERO_IN: f32 = 1188.0;
/// Fuselage nose radome apex station (Sec 2.2.9), inches.
pub const NOSE_APEX_FS_IN: f32 = 105.0;
/// WP-3D Tail Doppler Radar (TDR) cone tip station, inches: both beam-on photographs
/// (`ext_14` port, `ext_01` starboard) resolve it within `FS 1441..1443`.
pub const WP3D_TDR_TIP_FS_IN: f32 = 1441.0;
/// WP-3D overall length from nose radome apex to TDR cone tip (`111 ft 4 in`), inches.
pub const WP3D_HULL_LENGTH_IN: f32 = WP3D_TDR_TIP_FS_IN - NOSE_APEX_FS_IN;
/// Overall length from the nose gust probe tip to the TDR cone tip (`118 ft 11 in`), inches.
///
/// NOAA quotes `116 ft 10 in`, which is the P-3C length over its MAD boom (NASA Fig 2-2);
/// the WP-3D has no boom, so the photogrammetric extremes are used instead.
pub const OVERALL_LENGTH_WITH_PROBE_IN: f32 = WP3D_TDR_TIP_FS_IN - 14.0;
/// Fuselage constant-barrel outer radius (`R68.00`, 11 ft 4 in max dia, Fig 4-2), inches.
pub const FUSELAGE_OUTER_RADIUS_IN: f32 = 68.0;
/// Fuselage constant-barrel inner cabin lining radius (`R65.00`, Fig 4-2), inches.
pub const FUSELAGE_INNER_RADIUS_IN: f32 = 65.0;
/// Static height to vertical fin cap (`33 ft 8.5 in`, Fig 2-2), inches.
pub const FIN_CAP_STATIC_HEIGHT_IN: f32 = 404.5;
/// Static height to fin-top UHF antenna stub (`34 ft 3 in`, Fig 2-2), inches.
pub const FIN_UHF_STATIC_HEIGHT_IN: f32 = 411.0;

// --- Wing & empennage callouts (inches / degrees) ---

/// Wing root chord at aircraft centreline (`18.92 ft`, Sec 2.2.2), inches.
pub const WING_ROOT_CHORD_IN: f32 = 227.04;
/// Theoretical wingtip chord at `BL 594` (`7.58 ft`, Sec 2.2.2), inches.
pub const WING_TIP_CHORD_IN: f32 = 90.96;
/// Wing Mean Aerodynamic Chord (`14.06 ft`, Sec 2.2.2), inches.
pub const WING_MAC_IN: f32 = 168.72;
/// Wing `0.15` chord unswept line = forward main structural ring (Sec 2.2.2 & 2.2.9), inches.
pub const WING_FWD_SPAR_FS_IN: f32 = 571.2;
/// Aft main wing ring / rear spar station (Sec 2.2.9), inches.
pub const WING_AFT_SPAR_FS_IN: f32 = 695.1;
/// Wing dihedral break station (`0°` inboard, `+5.0°` outboard, Sec 2.2.2), inches.
pub const WING_DIHEDRAL_BREAK_BL_IN: f32 = 65.0;
/// Wing outer panel dihedral along `0.25` chord (Sec 2.2.2), degrees.
pub const WING_OUTER_DIHEDRAL_DEG: f32 = 5.0;
/// Wing root incidence (Sec 2.2.2), degrees.
pub const WING_ROOT_INCIDENCE_DEG: f32 = 3.0;
/// Wing tip incidence (Sec 2.2.2, `-2.5°` geometric twist), degrees.
pub const WING_TIP_INCIDENCE_DEG: f32 = 0.5;
/// Wing reference plane waterline at aircraft centreline (Sec 2.2.2), inches.
pub const WING_REF_WL_CL_IN: f32 = 85.5;
/// Wing `0.25` chord waterline at centreline (anchored to MAC LE `WL 118.97`), inches.
pub const WING_25C_WL_CL_IN: f32 = 101.0;
/// Fowler flap inboard leading-edge station (Sec 2.2.4), inches.
pub const FLAP_INBOARD_BL_IN: f32 = 41.2;
/// Aileron inboard hinge-line station / flap outboard boundary (Sec 2.2.3), inches.
pub const AILERON_INBOARD_BL_IN: f32 = 383.0;

/// Horizontal tail tip-to-tip span (`42 ft 10 in`, Fig 2-2), inches.
pub const HTAIL_SPAN_IN: f32 = 514.0;
/// Horizontal tail root chord (`11.46 ft`, Sec 2.2.5), inches.
pub const HTAIL_ROOT_CHORD_IN: f32 = 137.52;
/// Horizontal tail theoretical tip chord (`3.73 ft`, Sec 2.2.5), inches.
pub const HTAIL_TIP_CHORD_IN: f32 = 44.76;
/// Horizontal tail `0.70` chord unswept line = elevator hinge station (Sec 2.2.6), inches.
pub const ELEVATOR_HINGE_FS_IN: f32 = 1230.0;
/// Horizontal tail dihedral along `0.70` chord (Sec 2.2.5), degrees.
pub const HTAIL_DIHEDRAL_DEG: f32 = 8.5;
/// Horizontal tail root waterline at centreline, inches.
pub const HTAIL_ROOT_WL_IN: f32 = 186.0;
/// Elevator inboard station (Sec 2.2.6), inches.
pub const ELEVATOR_INBOARD_BL_IN: f32 = 32.0;

/// Vertical tail root waterline and rudder lower end (Sec 2.2.7 & 2.2.8), inches.
pub const VTAIL_ROOT_WL_IN: f32 = 207.0;
/// Vertical tail theoretical tip waterline (Sec 2.2.7), inches.
pub const VTAIL_TIP_THEO_WL_IN: f32 = 409.0;
/// Vertical tail rounded cap apex waterline, inches: the published `33 ft 8.5 in` static height
/// above the ground line, which lies at `WL 18` under the fin.
pub const VTAIL_CAP_WL_IN: f32 = 422.5;
/// Vertical tail root chord at `WL 207` (`16.08 ft`, Sec 2.2.7), inches.
pub const VTAIL_ROOT_CHORD_IN: f32 = 192.96;
/// Vertical tail theoretical tip chord at `WL 409` (`4.77 ft`, Sec 2.2.7), inches.
pub const VTAIL_TIP_CHORD_IN: f32 = 57.24;
/// Vertical tail `0.67` chord unswept line station (Sec 2.2.7), inches.
pub const VTAIL_67C_FS_IN: f32 = 1219.4;
/// Rudder hinge line station (Sec 2.2.8), inches.
pub const RUDDER_HINGE_FS_IN: f32 = 1216.3;

// --- Propulsion & landing gear callouts (inches / degrees) ---

/// Hamilton Standard `54H60-77` 4-blade propeller diameter (`13 ft 6 in`, Sec 2.2.11), inches.
pub const PROP_DIAMETER_IN: f32 = 162.0;
/// Inboard engine (#2 / #3) and main-gear centreline buttline (`31 ft 2 in / 2`), inches.
pub const INBOARD_NACELLE_BL_IN: f32 = 187.0;
/// Outboard engine (#1 / #4) centreline buttline (closed from `8.81 in` prop gap & `5°` dihedral), inches.
pub const OUTBOARD_NACELLE_BL_IN: f32 = 357.2;
/// Inboard propeller disc station, inches.
pub const INBOARD_PROP_FS_IN: f32 = 427.0;
/// Outboard propeller disc station, inches.
pub const OUTBOARD_PROP_FS_IN: f32 = 433.0;
/// Inboard thrust line waterline, inches: derived from the `1 ft 9.86 in` propeller clearance over
/// the three-point static ground line (Fig 2-2), which lies at `WL 29.05` under the disc.
pub const INBOARD_THRUST_WL_IN: f32 = 131.9;
/// Outboard thrust line waterline, inches: derived from the `3 ft 0.5 in` propeller clearance over
/// the static ground line (Fig 2-2), which lies at `WL 28.97` under the disc.
pub const OUTBOARD_THRUST_WL_IN: f32 = 146.5;

/// Main landing gear tread (`31 ft 2 in`, Fig 2-2), inches.
pub const MAIN_TREAD_IN: f32 = 374.0;
/// Landing gear wheelbase (`29.67 ft`, Sec 2.2.10), inches.
pub const WHEELBASE_IN: f32 = 356.0;
/// Nose gear static axle station (Sec 2.2.10), inches.
pub const NOSE_AXLE_FS_IN: f32 = 265.0;
/// Nose gear static axle waterline (Sec 2.2.10), inches.
pub const NOSE_AXLE_WL_IN: f32 = 43.2;
/// Nose tyre (`28 x 7.7`) static rolling radius, inches.
pub const NOSE_ROLLING_RADIUS_IN: f32 = 11.85;
/// Main gear static axle station (Sec 2.2.10), inches.
pub const MAIN_AXLE_FS_IN: f32 = 621.0;
/// Main gear static axle waterline (Sec 2.2.10), inches.
pub const MAIN_AXLE_WL_IN: f32 = 42.1;
/// Main tyre (`40 x 14`) static rolling radius, inches.
pub const MAIN_ROLLING_RADIUS_IN: f32 = 15.8;
/// Static ground-line pitch angle (`0° 48' 49.2"`, Fig 2-2), degrees.
pub const STATIC_GROUND_ANGLE_DEG: f32 = 0.0 + 48.0 / 60.0 + 49.2 / 3600.0;

// --- WP-3D specialized mission hardware callouts (inches) ---

/// Lower Fuselage (LF) C-band radar radome longitudinal extent `[fore, aft]`, inches.
///
/// Ellipsoid fitted to the dome outline in three airborne photographs from both sides
/// (`user_01`, `ext_01`, `ext_08`) with a 2 px median residual.
pub const LF_RADOME_FS_IN: (f32, f32) = (327.5, 472.7);
/// Lower Fuselage (LF) C-band radome lateral half-width (`155 in` full width), inches.
pub const LF_RADOME_HALF_WIDTH_IN: f32 = 77.7;
/// Lower Fuselage (LF) C-band radome half-height, inches.
pub const LF_RADOME_HALF_HEIGHT_IN: f32 = 26.4;
/// Lower Fuselage (LF) C-band radome bottom waterline with the gear down, inches.
pub const LF_RADOME_BOTTOM_WL_IN: f32 = 44.0;
/// Distance the LF radome hangs lower in flight than on the ground, inches.
///
/// Inferred from photographs only: `ext_14` (on its wheels) resolves the dome bottom at
/// `WL 44`, the three airborne photographs at `WL 28`. No published source was found.
pub const LF_RADOME_TRAVEL_IN: f32 = 16.0;
/// Tail Doppler Radar (TDR) X-band cylindrical root collar station, inches.
pub const TDR_ROOT_FS_IN: f32 = 1240.0;
/// Tail Doppler Radar (TDR) cylinder waterline centre, inches.
pub const TDR_CENTER_WL_IN: f32 = 177.0;
/// Starboard-offset nose gust probe ("barber pole") of `N43RF` `[root_fs, tip_fs, bl, wl]`, inches.
/// `N42RF` has the same boom with its tip at [`NOSE_GUST_PROBE_N42RF_TIP_FS_IN`].
pub const NOSE_GUST_PROBE_IN: [f32; 4] = [160.0, 14.0, 50.0, 150.0];
/// Fuselage station of the nose gust probe tip of `N42RF`, inches: triangulated from `ext_02`
/// and `ext_03`, `+-7 in` because `ext_01` puts it near `FS 22`.
pub const NOSE_GUST_PROBE_N42RF_TIP_FS_IN: f32 = 29.5;
/// Box pod under the port wing root of `N43RF` `[fwd_fs, aft_fs, bl, half_width, bottom_wl]`,
/// inches: fitted to its outline in `ext_05`, `7943727` and the NOAA hangar and take-off
/// photographs (`+-5 in` along `FS`, `+-2 in` in `BL`, `+-4 in` in `WL`). Purpose unknown.
pub const PORT_ROOT_POD_IN: [f32; 5] = [568.5, 613.5, -82.0, 5.5, 67.0];
/// Port wingtip gust probe `[root_fs, tip_fs, bl, wl]`, inches (`+-6 in` along `FS`, `+-3 in` in
/// `WL`): measured in `ext_03` and against the wing leading edge in photograph `7943727` of `N43RF`.
pub const PORT_WINGTIP_PROBE_IN: [f32; 4] = [564.0, 448.0, -596.0, 138.5];

// --- Exact factory <-> OpenUSD <-> FRD conversions ---

/// Converts factory butt line (`BL`, inches, `+` starboard) to model `X` (metres).
#[must_use]
pub const fn bl_to_x(bl_in: f32) -> f32 {
    bl_in * INCH_M
}

/// Converts factory fuselage station (`FS`, inches aft) to model `Y` (`+Y` forward, metres).
#[must_use]
pub const fn fs_to_y(fs_in: f32) -> f32 {
    (DATUM_FS_IN - fs_in) * INCH_M
}

/// Converts factory water line (`WL`, inches up) to model `Z` (`+Z` up, metres).
#[must_use]
pub const fn wl_to_z(wl_in: f32) -> f32 {
    (wl_in - DATUM_WL_IN) * INCH_M
}

/// Converts `(FS, BL, WL)` inches to OpenUSD model `(x_right, y_fwd, z_up)` metres.
#[must_use]
pub const fn station_to_m(fs_in: f32, bl_in: f32, wl_in: f32) -> Vec3 {
    Vec3::new(bl_to_x(bl_in), fs_to_y(fs_in), wl_to_z(wl_in))
}

/// Converts model `X` (metres) back to factory butt line `BL` (inches).
#[must_use]
pub const fn x_to_bl(x_m: f32) -> f32 {
    x_m / INCH_M
}

/// Converts model `Y` (metres) back to factory fuselage station `FS` (inches).
#[must_use]
pub const fn y_to_fs(y_m: f32) -> f32 {
    DATUM_FS_IN - y_m / INCH_M
}

/// Converts model `Z` (metres) back to factory water line `WL` (inches).
#[must_use]
pub const fn z_to_wl(z_m: f32) -> f32 {
    DATUM_WL_IN + z_m / INCH_M
}

/// Converts an OpenUSD modeling point `(x_right, y_fwd, z_up)` to FRD body `(x_fwd, y_right, z_down)`.
#[must_use]
pub const fn model_to_frd(model_m: [f32; 3]) -> [f32; 3] {
    let [x, y, z] = model_m;
    [y, x, -z]
}
