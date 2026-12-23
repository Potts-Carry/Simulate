//! Engraved Lockheed WP-3D Orion flight-deck placards (`Wp3dPlacard`) rendered into the
//! `sim-maplibre` display atlas (`VMO/MMO`, `T56-A-14` TIT/SHP limits, hurricane turbulence
//! penetration speeds, fire E-handle checklist, emergency ditching exit, crew oxygen,
//! nosewheel steering, flaps, fuel management, and aft bulkhead `FASTEN SEAT BELT` sign).

use glam::{DVec3, Vec3};

use super::controls::checklist_sheet;
use super::panel::{BOARD_FACE_OFFSET_M, panel_frame};
use super::{COAMING_VINYL, GUARD_RED, LAMP_AMBER, Wp3dPlacard};
use crate::cabin_contract::{COCKPIT_AFT_BULKHEAD_FS_IN, MAIN_PANEL_WL_IN};
use crate::drawing::{INCH_M, bl_to_x, station_to_m, wl_to_z};
use crate::mesh::{
    MeshBuilder, Wp3dControlJoint, Wp3dMaterial, Wp3dMeshPrim, Wp3dPartRole, fixed, mat,
};

/// Printed paper clipped to both yokes.
const CHECKLIST_PAPER: Wp3dMaterial = mat([0.60, 0.58, 0.52], 0.0, 0.86);
/// The two sheets by the pilot they face. Both photographed flight decks carry paper there,
/// but no legible one; the wording is representative, not a crew's checklist.
const CHECKLISTS: [(&str, &str); 2] = [
    (
        "CaptainChecklist",
        "BEFORE PENETRATION\n\nCREW BRIEF - COMPLETE\nLOOSE GEAR - STOWED\nHARNESS - LOCKED\n\
         LF RADAR - ON  TILT SET\nENG ANTI-ICE - AS REQD\nCONT IGNITION - ON\n\
         AIRSPEED - 210-220 KIAS\nAUTOPILOT - ATT ONLY\nRADAR ALT - SET\n\
         WIPERS - AS REQD\nCABIN - SECURE",
    ),
    (
        "CoPilotChecklist",
        "MISSION CARD\n\nPATTERN - FIGURE 4\nALTITUDE - 10000 FT\nLEG - 105 NM\n\
         INBOUND - NW TO SE\nTURN - LEFT AT LEG END\nDROPS - END MID RMW EYE\n\
         FIX - CENTER EACH PASS\nALTERNATE - MACDILL\nBINGO FUEL - 14.0",
    ),
];

/// Optional sRGB ink override for high-visibility or illuminated WP-3D placards.
pub(super) const fn stencil_ink_srgb(name: &str) -> Option<[u8; 3]> {
    match name.as_bytes() {
        b"FireEHandleChecklist" | b"EmergencyExitDitching" => Some([252, 232, 92]),
        b"FastenSeatBelt" => Some([28, 16, 10]),
        _ => None,
    }
}

/// Returns all engraved flight-deck placards positioned in aircraft metres.
pub(super) fn all_placards() -> Vec<Wp3dPlacard> {
    let mut out = Vec::with_capacity(12);
    out.extend(panel_and_glareshield_placards());
    out.extend(pedestal_console_and_bulkhead_placards());
    out.extend(
        CHECKLISTS
            .into_iter()
            .enumerate()
            .filter_map(|(crew, (name, text))| {
                let ([centre, right, up], _) = checklist_sheet(crew)?;
                Some(Wp3dPlacard {
                    name,
                    text,
                    centre_m: centre.to_array(),
                    right_m: right.to_array(),
                    up_m: up.to_array(),
                })
            }),
    );
    out
}

/// What the sheet called `name` rides on: the yoke of its pilot, or nothing.
fn joints_of(name: &str) -> Vec<Wp3dControlJoint> {
    let crew = CHECKLISTS.iter().position(|(sheet, _)| *sheet == name);
    crew.and_then(checklist_sheet)
        .map_or_else(Vec::new, |(_, joints)| joints.to_vec())
}

/// Builds a placard lying flush on the 8°-tilted main instrument board at `(bl_in, wl_in)`.
fn on_main_panel(
    name: &'static str,
    text: &'static str,
    bl_in: f32,
    wl_in: f32,
    w_in: f32,
    h_in: f32,
) -> Wp3dPlacard {
    let board = panel_frame();
    let x = bl_to_x(bl_in);
    let z = wl_to_z(wl_in) - wl_to_z(MAIN_PANEL_WL_IN);
    let centre = board
        .transform_point3(DVec3::new(
            f64::from(x),
            f64::from(BOARD_FACE_OFFSET_M - 0.0012),
            f64::from(z),
        ))
        .as_vec3();
    let up = board
        .transform_vector3(DVec3::Z * f64::from(0.5 * h_in * INCH_M))
        .as_vec3();
    Wp3dPlacard {
        name,
        text,
        centre_m: centre.to_array(),
        right_m: [0.5 * w_in * INCH_M, 0.0, 0.0],
        up_m: up.to_array(),
    }
}

fn panel_and_glareshield_placards() -> [Wp3dPlacard; 6] {
    [
        on_main_panel(
            "VmoMmoLimits",
            "OPERATING LIMITS\nVMO 405 KIAS  MMO 0.65\nVA 240 KIAS   VLO 200 KIAS\nVFE MAN 220  T/O 180  LAND 160",
            -25.2,
            161.9,
            5.0,
            1.55,
        ),
        on_main_panel(
            "EngineT56Limits",
            "ALLISON T56-A-14 LIMITS\nMAX T/O 4600 SHP / 1077 C TIT\nMAX CONT 4190 SHP / 1010 C TIT\n100 PCT RPM 13820  PROP 1021 RPM",
            -37.6,
            164.5,
            3.6,
            1.3,
        ),
        on_main_panel(
            "HurricanePenetration",
            "HURRICANE PENETRATION\nTURB SPEED 210-220 KIAS\nAP ALT HOLD OFF - ATT ONLY\nCONT IGNITION - ANTI-ICE REQ",
            -10.3,
            163.4,
            5.6,
            1.7,
        ),
        Wp3dPlacard {
            name: "FireEHandleChecklist",
            text: "ENGINE FIRE E-HANDLES 1-4\n1. PULL HANDLE  2. AGENT SWITCH\n3. VERIFY PROP FEATHERED",
            centre_m: station_to_m(203.95, 0.0, 176.05).to_array(),
            right_m: [2.6 * INCH_M, 0.0, 0.0],
            up_m: [0.0, 0.0, 0.34 * INCH_M],
        },
        on_main_panel(
            "RadioCallSign",
            "NOAA 43   N43RF\nLOCKHEED WP-3D ORION",
            26.6,
            161.9,
            4.6,
            1.15,
        ),
        Wp3dPlacard {
            name: "EmergencyExitDitching",
            text: "EMERGENCY DITCHING HATCH\nPULL HANDLE DOWN AND INWARD\nPUSH HATCH OUTWARD",
            centre_m: station_to_m(260.6, 0.0, 204.4).to_array(),
            right_m: [4.6 * INCH_M, 0.0, 0.0],
            // Looking up from flight deck: +X right, -Y up -> normal (+X x -Y) = -Z down.
            up_m: [0.0, -1.25 * INCH_M, 0.0],
        },
    ]
}

fn pedestal_console_and_bulkhead_placards() -> [Wp3dPlacard; 6] {
    let aft_fs = COCKPIT_AFT_BULKHEAD_FS_IN;
    [
        Wp3dPlacard {
            name: "OxygenWarning",
            text: "CREW OXYGEN SYSTEM\n1800 PSI NORM  USE NO OIL\n100 PCT ABOVE 10000 FT",
            centre_m: station_to_m(238.0, -42.3, 150.6).to_array(),
            // Port wall facing inboard (+X): right = +Y, up = +Z -> (+Y x +Z) = +X.
            right_m: [0.0, 2.8 * INCH_M, 0.0],
            up_m: [0.0, 0.0, 1.0 * INCH_M],
        },
        Wp3dPlacard {
            name: "NosewheelSteering",
            text: "NOSEWHEEL STEERING\nMAX 65 DEG  DISENGAGE ABOVE 40 KT",
            centre_m: station_to_m(221.0, -42.3, 150.6).to_array(),
            right_m: [0.0, 2.8 * INCH_M, 0.0],
            up_m: [0.0, 0.0, 0.85 * INCH_M],
        },
        Wp3dPlacard {
            name: "WingFlapsDetents",
            text: "WING FLAPS\nUP  MAN  T/O  LAND",
            centre_m: station_to_m(223.6, 7.0, 156.05).to_array(),
            // Horizontal pedestal facing up (+Z): right = +X, up = +Y -> (+X x +Y) = +Z.
            right_m: [0.8 * INCH_M, 0.0, 0.0],
            up_m: [0.0, 0.374 * INCH_M, 0.14 * INCH_M],
        },
        Wp3dPlacard {
            name: "FuelControlLegend",
            text: "5-TANK FUEL MANAGEMENT\nTANKS 1-4 WING  TANK 5 CTR\nMAX USABLE 60000 LB",
            centre_m: station_to_m(207.93, 3.2, 162.16).to_array(),
            right_m: [1.5 * INCH_M, 0.0, 0.0],
            up_m: [0.0, 0.25 * INCH_M, 0.1 * INCH_M],
        },
        Wp3dPlacard {
            name: "FastenSeatBelt",
            text: "FASTEN SEAT BELT",
            centre_m: station_to_m(aft_fs - 1.8, 0.0, 201.1).to_array(),
            // Aft bulkhead facing forward (+Y) toward cockpit: right = -X, up = +Z -> (-X x +Z) = +Y.
            right_m: [-6.8 * INCH_M, 0.0, 0.0],
            up_m: [0.0, 0.0, 1.0 * INCH_M],
        },
        Wp3dPlacard {
            name: "SeatTrackLock",
            text: "FLIGHT ENGINEER SEAT\nLOCK TRACK BEFORE PENETRATION",
            centre_m: station_to_m(223.2, 0.0, 141.0).to_array(),
            right_m: [3.8 * INCH_M, 0.0, 0.0],
            up_m: [0.0, 0.0, 0.85 * INCH_M],
        },
    ]
}

fn placard_backing(name: &str) -> Wp3dMaterial {
    match name {
        "FireEHandleChecklist" | "EmergencyExitDitching" => GUARD_RED,
        "FastenSeatBelt" => LAMP_AMBER,
        "CaptainChecklist" | "CoPilotChecklist" => CHECKLIST_PAPER,
        _ => COAMING_VINYL,
    }
}

/// Builds one [`Wp3dPartRole::DisplaySurface`] prim per placard under `/Wp3d/FlightDeck/Placards/`.
pub(super) fn prims() -> Vec<Wp3dMeshPrim> {
    all_placards()
        .into_iter()
        .map(|p| {
            let mut mesh = MeshBuilder::new();
            mesh.label_quad(
                Vec3::from_array(p.centre_m),
                Vec3::from_array(p.right_m),
                Vec3::from_array(p.up_m),
            );
            let mut prim = fixed(
                &format!("/Wp3d/FlightDeck/Placards/{}", p.name),
                Wp3dPartRole::DisplaySurface,
                placard_backing(p.name),
                mesh,
            );
            prim.control_joints = joints_of(p.name);
            prim
        })
        .collect()
}
