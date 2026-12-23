//! The three WP-3D flight-deck crew seats (Captain, Co-Pilot, and elevated
//! sliding Flight Engineer center seat) with sheepskin bottom cushions, curved tan
//! headrests, hinged mahogany armrests, 5-point harnesses, and olive survival pouches,
//! plus the seated Captain [`Wp3dPartRole::PilotFigure`] (hidden from pilot-eye camera,
//! visible through the five windshield panes from exterior views).

use glam::Vec3;

use super::{
    ARMREST_BROWN, BRUSHED_STEEL, COAMING_VINYL, DECK_GREY, HARNESS_SLATE, HEADREST_TAN,
    MACHINED_ALU, NOAA_FLIGHT_SUIT, PILOT_CAP, PILOT_SKIN, POUCH_OLIVE, SHEEPSKIN_CREAM, interior,
};
use crate::cabin_contract::{CrewStationSpec, wp3d_cockpit_contract};
use crate::mesh::{MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed};
use crate::stations::CREW_SEAT_GREY;
use crate::upholstery::{Headrest, pad, tapered_pad};

/// Builds all 3 Hardman crew seats and the Captain [`Wp3dPartRole::PilotFigure`].
pub(super) fn prims() -> Vec<Wp3dMeshPrim> {
    let contract = wp3d_cockpit_contract();
    let mut out = Vec::with_capacity(28);
    for station in &contract.crew_stations {
        out.extend(build_hardman_seat(station, contract.flight_deck_floor_z_m));
    }
    if let Some(captain) = contract.crew_stations.first() {
        out.extend(build_captain_pilot_figure(captain));
    }
    out
}

/// Backrest height of the two pilot seats, metres.
const PILOT_BACK_M: f32 = 0.60;
/// Backrest height of the Flight Engineer's seat, metres. Its headrest tops out near `WL 167`
/// at `FS 262` in both `cockpit_01` and `cockpit_02`, so the pilots' panel shows over it.
const ENGINEER_BACK_M: f32 = 0.33;

/// A seat's reference point with the directions and height of its backrest.
#[derive(Clone, Copy)]
struct SeatFrame {
    srp: Vec3,
    up: Vec3,
    fwd: Vec3,
    height: f32,
}

fn build_hardman_seat(station: &CrewStationSpec, floor_z: f32) -> Vec<Wp3dMeshPrim> {
    let srp = Vec3::from_array(station.seat_reference_point_m);
    let recline = station.seat_back_recline_deg.to_radians();
    let back_up = Vec3::new(0.0, -recline.sin(), recline.cos()).normalize_or(Vec3::Z);
    let back_fwd = Vec3::new(0.0, recline.cos(), recline.sin()).normalize_or(Vec3::Y);
    let is_fe = station.role_name == "FlightEngineer";
    let seat = SeatFrame {
        srp,
        up: back_up,
        fwd: back_fwd,
        height: if is_fe { ENGINEER_BACK_M } else { PILOT_BACK_M },
    };

    let mut frame = MeshBuilder::new();
    let mut fabric = MeshBuilder::new();
    let mut sheepskin = MeshBuilder::new();
    let mut head = MeshBuilder::new();
    let mut armrests = MeshBuilder::new();
    let mut harness = MeshBuilder::new();
    let mut pouch = MeshBuilder::new();
    let mut hardware = MeshBuilder::new();

    build_seat_carriage(&mut frame, &mut hardware, srp, floor_z, is_fe);
    build_seat_cushions(&mut fabric, &mut sheepskin, &mut head, seat);
    build_armrests_and_harness(&mut armrests, &mut harness, &mut pouch, &mut hardware, seat);

    if is_fe {
        // Webbing wrapped round the middle of the engineer's headrest (`cockpit_01`).
        crew_headrest(seat).band(&mut harness, 0.19);
    }

    let tag = station.role_name;
    vec![
        interior(&format!("Seats/{tag}Frame"), DECK_GREY, frame),
        interior(&format!("Seats/{tag}Upholstery"), CREW_SEAT_GREY, fabric),
        interior(&format!("Seats/{tag}Sheepskin"), SHEEPSKIN_CREAM, sheepskin),
        interior(&format!("Seats/{tag}Headrest"), HEADREST_TAN, head),
        interior(&format!("Seats/{tag}Armrests"), ARMREST_BROWN, armrests),
        interior(&format!("Seats/{tag}Harness"), HARNESS_SLATE, harness),
        interior(&format!("Seats/{tag}SurvivalPouch"), POUCH_OLIVE, pouch),
        interior(&format!("Seats/{tag}Hardware"), BRUSHED_STEEL, hardware),
    ]
}

fn build_seat_carriage(
    frame: &mut MeshBuilder,
    hardware: &mut MeshBuilder,
    srp: Vec3,
    floor_z: f32,
    is_fe: bool,
) {
    let half_w = if is_fe { 0.21_f32 } else { 0.19_f32 };
    let pan_z = srp.z - 0.045;
    // Aluminum floor track rollers and vertical pedestal legs.
    for side in [-1.0_f32, 1.0] {
        let lx = srp.x + side * half_w;
        frame.cuboid(
            Vec3::new(lx - 0.022, srp.y - 0.22, floor_z + 0.008),
            Vec3::new(lx + 0.022, srp.y + 0.22, floor_z + 0.042),
        );
        for dy in [-0.15_f32, 0.15] {
            frame.tube(
                Vec3::new(lx, srp.y + dy, floor_z + 0.035),
                Vec3::new(lx, srp.y + dy * 0.85, pan_z),
                0.016,
                0.016,
                12,
            );
        }
    }
    // Cross-brace & aluminum seat pan tub under cushions.
    frame.cuboid(
        Vec3::new(srp.x - 0.24, srp.y - 0.22, pan_z - 0.030),
        Vec3::new(srp.x + 0.24, srp.y + 0.24, pan_z + 0.018),
    );
    // Seat height & fore/aft track release lever on outboard base.
    hardware.tube(
        Vec3::new(srp.x + 0.23, srp.y + 0.14, pan_z - 0.01),
        Vec3::new(srp.x + 0.28, srp.y + 0.22, pan_z + 0.01),
        0.006,
        0.006,
        8,
    );
    if is_fe {
        // Elevated Flight Engineer swivel pedestal collar above center floor tracks.
        hardware.tube(
            Vec3::new(srp.x, srp.y, floor_z + 0.02),
            Vec3::new(srp.x, srp.y, pan_z - 0.02),
            0.055,
            0.048,
            18,
        );
    }
}

fn build_seat_cushions(
    fabric: &mut MeshBuilder,
    sheepskin: &mut MeshBuilder,
    headrest_mesh: &mut MeshBuilder,
    seat: SeatFrame,
) {
    let SeatFrame {
        srp,
        up: back_up,
        fwd: back_fwd,
        height,
    } = seat;
    // Seat pan and the fleece cover over it, slightly dished toward the thighs.
    pad(
        fabric,
        srp + Vec3::new(0.0, -0.205, -0.022),
        Vec3::new(0.0, 0.47, 0.012),
        Vec3::X * 0.232,
        Vec3::Z * 0.050,
        0,
    );
    pad(
        sheepskin,
        srp + Vec3::new(0.0, -0.170, 0.020),
        Vec3::new(0.0, 0.425, 0.010),
        Vec3::X * 0.218,
        Vec3::Z * 0.034,
        1,
    );
    // Woven grey backrest with three stitched panels and side bolsters.
    let foot = srp + Vec3::new(0.0, -0.19, 0.03);
    tapered_pad(
        fabric,
        [foot, foot + back_up * height],
        [Vec3::X * 0.222, Vec3::X * 0.160],
        back_fwd * 0.056,
        2,
    );
    for side in [-1.0_f32, 1.0] {
        pad(
            fabric,
            foot + Vec3::X * (side * 0.200) + back_up * 0.03 + back_fwd * 0.026,
            back_up * (height - 0.16) + Vec3::X * (side * -0.045),
            Vec3::X * 0.042,
            back_fwd * 0.052,
            0,
        );
    }
    crew_headrest(seat).build(headrest_mesh);
}

/// Contoured tan headrest whose wings wrap forward (`cockpit_01`, `cockpit_03`).
fn crew_headrest(seat: SeatFrame) -> Headrest {
    let foot = seat.srp + Vec3::new(0.0, -0.19, 0.03);
    Headrest {
        centre: foot + seat.up * (seat.height + 0.085) + seat.fwd * 0.012,
        across: Vec3::X * 0.205,
        up: seat.up * 0.080,
        forward: seat.fwd * 0.050,
        curl: [0.55, 1.1],
    }
}

fn build_armrests_and_harness(
    armrests: &mut MeshBuilder,
    harness: &mut MeshBuilder,
    pouch: &mut MeshBuilder,
    hardware: &mut MeshBuilder,
    seat: SeatFrame,
) {
    let SeatFrame {
        srp,
        up: back_up,
        fwd: back_fwd,
        height,
    } = seat;
    // Hinged mahogany-brown padded armrests (`cockpit_01`).
    for side in [-1.0_f32, 1.0] {
        let pivot = srp + Vec3::new(side * 0.262, -0.14, 0.21);
        hardware.tube(pivot - Vec3::X * side * 0.03, pivot, 0.012, 0.012, 10);
        pad(
            armrests,
            pivot + Vec3::new(0.0, -0.03, 0.015),
            Vec3::Y * 0.34,
            Vec3::X * 0.036,
            Vec3::Z * 0.030,
            0,
        );
        // Shoulder harness straps draping down backrest over sheepskin cushion.
        let strap_top = srp
            + Vec3::new(side * 0.105, -0.16, 0.02)
            + back_up * (height - 0.04)
            + back_fwd * 0.056;
        let strap_bot = srp + Vec3::new(side * 0.105, -0.10, 0.08) + back_fwd * 0.045;
        let strap_mid = (strap_top + strap_bot) * 0.5;
        let along = (strap_top - strap_bot).normalize_or(back_up);
        harness.slab(
            strap_mid,
            Vec3::X * 0.024,
            along * (strap_top.distance(strap_bot) * 0.5),
            back_fwd * 0.004,
        );
        // The same webbing runs back over the seat top and down behind (`cockpit_01`).
        let shoulder = srp + Vec3::new(side * 0.075, -0.19, 0.03) + back_up * (height + 0.02);
        let behind = srp + Vec3::new(side * 0.095, -0.19, 0.03) + back_up * (height / 3.0)
            - back_fwd * 0.060;
        let over = shoulder - back_fwd * 0.058;
        harness.slab(
            (over + behind) * 0.5,
            Vec3::X * 0.022,
            (over - behind) * 0.5,
            back_fwd * 0.002,
        );
        // Lap belt straps.
        harness.slab(
            srp + Vec3::new(side * 0.11, 0.04, 0.055),
            Vec3::X * 0.095,
            Vec3::Y * 0.024,
            Vec3::Z * 0.004,
        );
    }
    // Central brushed-steel 5-point quick-release buckle.
    hardware.tube(
        srp + Vec3::new(0.0, 0.04, 0.056),
        srp + Vec3::new(0.0, 0.04, 0.072),
        0.028,
        0.026,
        18,
    );
    // Olive-drab survival gear pouch strapped to aft side of backrest (`cockpit_01`).
    let pouch_c = srp + Vec3::new(0.0, -0.19, 0.02) + back_up * 0.14 - back_fwd * 0.078;
    pouch.casting(
        pouch_c,
        Vec3::X * 0.155,
        back_up * 0.095,
        back_fwd * 0.034,
        0.014,
    );
}

/// Seated Captain pilot figure tagged [`Wp3dPartRole::PilotFigure`] (hidden from pilot eyepoint,
/// visible through the windscreens from exterior cameras).
fn build_captain_pilot_figure(captain: &CrewStationSpec) -> Vec<Wp3dMeshPrim> {
    let eye = Vec3::from_array(captain.design_eyepoint_m);
    let mut suit = MeshBuilder::new();
    let mut skin = MeshBuilder::new();
    let mut cap = MeshBuilder::new();
    let mut headset = MeshBuilder::new();
    let mut metal = MeshBuilder::new();

    let chest = eye + Vec3::new(0.0, -0.06, -0.42);
    suit.ellipsoid(chest, Vec3::new(0.20, 0.135, 0.25), 18, 10);
    for side in [-1.0_f32, 1.0] {
        let shoulder = eye + Vec3::new(side * 0.17, -0.05, -0.25);
        suit.ellipsoid(shoulder, Vec3::new(0.075, 0.090, 0.080), 14, 8);
        let elbow = eye + Vec3::new(side * 0.21, 0.12, -0.44);
        let wrist = if side < 0.0 {
            eye + Vec3::new(-0.18, 0.34, -0.46)
        } else {
            eye + Vec3::new(0.26, 0.33, -0.48)
        };
        suit.tube(shoulder, elbow, 0.056, 0.048, 12);
        suit.tube(elbow, wrist, 0.046, 0.036, 12);
        skin.ellipsoid(
            wrist + Vec3::Y * 0.035,
            Vec3::new(0.036, 0.045, 0.028),
            10,
            8,
        );
        suit.tube(
            eye + Vec3::new(side * 0.10, -0.02, -0.64),
            eye + Vec3::new(side * 0.12, 0.34, -0.66),
            0.082,
            0.066,
            12,
        );
    }
    add_pilot_head_and_headset(eye, &mut skin, &mut cap, &mut headset, &mut metal);

    let make = |name: &str, mat, mesh| {
        fixed(
            &format!("/Wp3d/FlightDeck/PilotFigure/{name}"),
            Wp3dPartRole::PilotFigure,
            mat,
            mesh,
        )
    };
    vec![
        make("FlightSuit", NOAA_FLIGHT_SUIT, suit),
        make("HeadAndHands", PILOT_SKIN, skin),
        make("FlightCap", PILOT_CAP, cap),
        make("HeadsetCups", COAMING_VINYL, headset),
        make("HeadsetBandAndBoom", MACHINED_ALU, metal),
    ]
}

fn add_pilot_head_and_headset(
    eye: Vec3,
    skin: &mut MeshBuilder,
    cap: &mut MeshBuilder,
    headset: &mut MeshBuilder,
    metal: &mut MeshBuilder,
) {
    skin.tube(
        eye + Vec3::new(0.0, -0.065, -0.20),
        eye + Vec3::new(0.0, -0.055, -0.09),
        0.052,
        0.048,
        14,
    );
    let head = eye + Vec3::new(0.0, -0.055, -0.015);
    skin.ellipsoid(head, Vec3::new(0.088, 0.102, 0.112), 20, 12);
    cap.ellipsoid(
        head + Vec3::new(0.0, -0.010, 0.032),
        Vec3::new(0.092, 0.106, 0.086),
        18,
        10,
    );
    cap.slab(
        head + Vec3::new(0.0, 0.105, 0.042),
        Vec3::X * 0.072,
        Vec3::Y * 0.048,
        Vec3::Z * 0.005,
    );
    for side in [-1.0_f32, 1.0] {
        headset.ellipsoid(
            head + Vec3::new(side * 0.095, -0.012, -0.012),
            Vec3::new(0.024, 0.042, 0.050),
            14,
            8,
        );
    }
    let band: Vec<Vec3> = (0..=12)
        .map(|i| {
            let a = std::f32::consts::PI * (i as f32 / 12.0 - 0.5);
            head + Vec3::new(0.102 * a.sin(), -0.012, 0.128 * a.cos() - 0.008)
        })
        .collect();
    metal.conduit(&band, 0.005, 8);
    metal.tube(
        head + Vec3::new(-0.095, 0.0, -0.032),
        head + Vec3::new(-0.025, 0.112, -0.068),
        0.003,
        0.003,
        8,
    );
    headset.ellipsoid(
        head + Vec3::new(-0.020, 0.116, -0.070),
        Vec3::splat(0.011),
        8,
        6,
    );
}
