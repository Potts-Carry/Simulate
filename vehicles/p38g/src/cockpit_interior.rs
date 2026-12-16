//! Cockpit interior geometry bound to the station contract in
//! [`crate::cockpit_reservation`]: the tub (floor and side walls inside the skin), the
//! glare shield, gunsight and radio boxes, the seat-back armour, the seat and the pilot
//! figure.

mod demister;
mod hood;
mod seat;
pub(crate) mod sidewalls;

use glam::Vec3;

use crate::canopy_frames::canopy_frame_prims;
use crate::cockpit_controls::cockpit_control_prims;
use crate::cockpit_reservation::{
    CockpitInteriorContract, FORWARD_BULKHEAD_FS_IN, MAIN_BEAM_FS_IN, SEAT_ARMOUR_FS_IN,
    p38g_cockpit_contract,
};
use crate::drawing::{CANOPY_SILL_ABOVE_FRL_IN, WINDSCREEN_BASE_FS_IN, frl_to_z, fs_to_y};
use crate::gondola::{gondola_half_width_at, gondola_section};
use crate::instrument_panel::instrument_panel_prims;
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed};
use crate::stations::{COCKPIT_GREEN, GUNMETAL, LIFE_VEST, PANEL_BLACK, PILOT_HELMET, PILOT_SUIT};

/// Board outline points at least this far above the board's centre carry the glare
/// shield: the arched crown, not the board's shoulders or sides.
const GLARE_SHIELD_FROM_UP_M: f32 = 0.02;
/// How much narrower the glare shield is at the windscreen base than at the board,
/// where the deck closes in under the windscreen.
const GLARE_SHIELD_TAPER: f32 = 0.6;
/// Clearance between interior parts and the mould line: skin and frame depth.
const SKIN_GAP_M: f32 = 0.025;

pub(crate) fn cockpit_interior_prims() -> Vec<P38MeshPrim> {
    let contract = p38g_cockpit_contract();
    let mut prims = Vec::new();
    build_cockpit_tub(&mut prims, &contract);
    build_glare_shield_gunsight_and_radios(&mut prims, &contract);
    build_armour(&mut prims, &contract);
    build_seat_and_pilot_bust(&mut prims, &contract);
    prims.extend(hood::prims());
    prims.extend(demister::prims());
    prims.extend(canopy_frame_prims());
    prims.extend(instrument_panel_prims());
    prims.extend(cockpit_control_prims());
    prims.extend(crate::cockpit_fittings::fitting_prims());
    prims.extend(crate::cockpit_placards::prims());
    prims
}

/// Half-width available inside the skin at station `y` and height `z`.
fn inner_half_width(y: f32, z: f32) -> f32 {
    // The sheet lining is recessed into the cockpit beneath the aft
    // half of each guide. The edge of the pane passes inboard of the
    // maximum beam as the glass rolls into the pocket.
    let taper = ((0.102 - y) / 0.224).clamp(0., 1.) * ((y + 0.395) / 0.113).clamp(0., 1.);
    let depth = ((0.317 - z) / 0.043).clamp(0., 1.) * ((z + 0.14) / 0.1).clamp(0., 1.);
    (gondola_half_width_at(y, z) - SKIN_GAP_M - 0.014 * taper * depth).max(0.02)
}

/// Floor height at station `y`: two levels joined by a ramp over the nose-wheel well.
fn floor_z_at(contract: &CockpitInteriorContract, y: f32) -> f32 {
    let [y0, y1] = contract.floor_step_y_m;
    let [z0, z1] = contract.floor_z_m;
    z0 + (z1 - z0) * ((y0 - y) / (y0 - y1)).clamp(0.0, 1.0)
}

/// Top of the floor panel over the curved wheel well.
fn floor_skin(c: &CockpitInteriorContract, x: f32, y: f32) -> f32 {
    floor_z_at(c, y).max(crate::bays::nose_well_roof(x, y) + 0.012)
}

/// A flat plate across the cabin at station `y` from `z_lo` to `z_hi`, following the
/// inside of the skin.
fn section_plate(mesh: &mut MeshBuilder, y: f32, z_lo: f32, z_hi: f32, facing: Vec3) {
    const STEPS: usize = 8;
    let z_at = |i: usize| z_lo + (z_hi - z_lo) * i as f32 / STEPS as f32;
    let port = (0..=STEPS).map(|i| Vec3::new(-inner_half_width(y, z_at(i)), y, z_at(i)));
    let starboard = (0..=STEPS)
        .rev()
        .map(|i| Vec3::new(inner_half_width(y, z_at(i)), y, z_at(i)));
    let outline: Vec<Vec3> = port.chain(starboard).collect();
    mesh.polygon(&outline, facing);
}

fn tub_stations(contract: &CockpitInteriorContract) -> Vec<f32> {
    const LENGTH_STEPS: usize = 12;
    let mut ys: Vec<f32> = (0..=LENGTH_STEPS)
        .map(|i| {
            let t = i as f32 / LENGTH_STEPS as f32;
            fs_to_y(FORWARD_BULKHEAD_FS_IN + (SEAT_ARMOUR_FS_IN - FORWARD_BULKHEAD_FS_IN) * t)
        })
        .chain(
            crate::gondola::GONDOLA_SECTIONS
                .iter()
                .filter(|s| (FORWARD_BULKHEAD_FS_IN..=SEAT_ARMOUR_FS_IN).contains(&s.fs_in))
                .map(crate::gondola::section_y),
        )
        .chain(contract.floor_step_y_m)
        .chain((0..=12).map(|i| 0.244 + i as f32 * 0.020))
        .collect();
    ys.sort_by(|a, b| b.total_cmp(a));
    ys.dedup_by(|a, b| (*a - *b).abs() < 0.0001);
    ys
}

fn build_cockpit_tub(prims: &mut Vec<P38MeshPrim>, contract: &CockpitInteriorContract) {
    const WALL_STEPS: usize = 16;
    let sill = frl_to_z(CANOPY_SILL_ABOVE_FRL_IN);
    let [eye_x, eye_y, _] = contract.design_eyepoint_m;
    let ys = tub_stations(contract);
    let mut tub = MeshBuilder::new();
    // Floor and side walls up to the sill, inside the skin.
    let floor: Vec<Vec<Vec3>> = ys
        .iter()
        .map(|&y| {
            let z = floor_z_at(contract, y);
            let half = inner_half_width(y, z);
            (0..=20)
                .map(|i| {
                    let x = half * (i as f32 * 0.1 - 1.0);
                    Vec3::new(x, y, floor_skin(contract, x, y))
                })
                .collect()
        })
        .collect();
    tub.loft_open(&floor, Inside::Point(Vec3::new(eye_x, eye_y, -2.0)));
    for side in [-1.0_f32, 1.0] {
        let wall: Vec<Vec<Vec3>> = ys
            .iter()
            .map(|&y| {
                let z0 = floor_z_at(contract, y);
                // Under the closed deck ahead of the windscreen the wall stops short of it.
                let cut = gondola_section(y);
                let clearance = if cut.canopy_half_in < 11. {
                    0.064
                } else {
                    0.008
                };
                let top = sill.min(frl_to_z(cut.deck_h_in)) - clearance;
                (0..=WALL_STEPS)
                    .map(|i| {
                        let z = z0 + (top - z0) * i as f32 / WALL_STEPS as f32;
                        Vec3::new(side * inner_half_width(y, z), y, z)
                    })
                    .collect()
            })
            .collect();
        tub.loft_open(&wall, Inside::Point(Vec3::new(side * 2.0, eye_y, 0.0)));
    }
    // Pedal-bay frame ahead of the panel and the frame behind the seat armour.
    let [floor_fwd, floor_aft] = contract.floor_z_m;
    let deck = frl_to_z(CANOPY_SILL_ABOVE_FRL_IN - 2.0);
    section_plate(
        &mut tub,
        fs_to_y(FORWARD_BULKHEAD_FS_IN),
        floor_fwd,
        deck,
        Vec3::NEG_Y,
    );
    section_plate(
        &mut tub,
        contract.seat_armour_y_m - 0.03,
        floor_aft,
        sill,
        Vec3::Y,
    );
    let mut tub = fixed(
        "/P38g/CockpitInterior/TubAndBulkheads",
        P38PartRole::CabinInterior,
        COCKPIT_GREEN,
        tub,
    );
    tub.double_sided = true;
    prims.push(tub);
}

fn build_glare_shield_gunsight_and_radios(
    prims: &mut Vec<P38MeshPrim>,
    contract: &CockpitInteriorContract,
) {
    let panel_y = contract.main_instrument_panel.center_m[1];
    let mut panel = MeshBuilder::new();
    // Glare shield: from the board's arched crown forward and down to the windscreen
    // base, so it follows the board's measured outline instead of a flat lid.
    let [_, _, board_z] = contract.main_instrument_panel.center_m;
    let crown: Vec<[f32; 2]> = contract
        .main_instrument_panel_outline_m
        .iter()
        .copied()
        .filter(|[_, up]| *up >= GLARE_SHIELD_FROM_UP_M)
        .collect();
    let fwd_y = fs_to_y(WINDSCREEN_BASE_FS_IN + 1.0);
    let fwd_z = frl_to_z(CANOPY_SILL_ABOVE_FRL_IN - 1.5);
    let board_frame = crate::instrument_panel::panel_frame().as_mat4();
    let aft: Vec<Vec3> = crown
        .iter()
        .map(|&[right, up]| {
            board_frame.transform_point3(Vec3::new(
                right,
                crate::instrument_panel::FRONT_Y_M,
                up + 0.003,
            ))
        })
        .collect();
    let fwd: Vec<Vec3> = crown
        .iter()
        .map(|&[right, _]| Vec3::new(GLARE_SHIELD_TAPER * right, fwd_y, fwd_z))
        .collect();
    panel.loft_open(
        &[aft, fwd],
        Inside::Point(Vec3::new(0.0, panel_y, board_z - 1.0)),
    );
    // SCR-274-N command set boxes behind the main beam, under the rear glazing
    let (radio_fwd, radio_aft) = (
        fs_to_y(MAIN_BEAM_FS_IN + 2.0),
        fs_to_y(MAIN_BEAM_FS_IN + 15.0),
    );
    for rx in [-0.16_f32, 0.0, 0.16] {
        panel.cuboid(
            Vec3::new(rx - 0.07, radio_aft, frl_to_z(15.0)),
            Vec3::new(rx + 0.07, radio_fwd, frl_to_z(22.0)),
        );
    }
    let mut shield = fixed(
        "/P38g/CockpitInterior/CoamingGunsightAndRadios",
        P38PartRole::CabinInterior,
        PANEL_BLACK,
        panel,
    );
    shield.double_sided = true;
    prims.push(shield);
}

fn build_armour(prims: &mut Vec<P38MeshPrim>, contract: &CockpitInteriorContract) {
    // Seat-back armour plate with its narrower head plate, directly behind the pilot
    let y = contract.seat_armour_y_m;
    let mut armour = MeshBuilder::new();
    armour.cuboid(
        Vec3::new(-0.20, y - 0.012, frl_to_z(13.0)),
        Vec3::new(0.20, y, frl_to_z(28.0)),
    );
    armour.cuboid(
        Vec3::new(-0.11, y - 0.012, frl_to_z(28.0)),
        Vec3::new(0.11, y, frl_to_z(37.0)),
    );
    prims.push(fixed(
        "/P38g/CockpitInterior/SeatArmor",
        P38PartRole::CabinInterior,
        GUNMETAL,
        armour,
    ));
}

/// Metal bucket seat on the seat reference point, and the pilot figure with the eyes on
/// the design eyepoint.
fn build_seat_and_pilot_bust(prims: &mut Vec<P38MeshPrim>, contract: &CockpitInteriorContract) {
    prims.extend(seat::bucket(contract));
    prims.extend(sidewalls::prims());
    let eye = Vec3::from_array(contract.design_eyepoint_m);
    let mut pilot = MeshBuilder::new();
    pilot.ellipsoid(
        eye + Vec3::new(0.0, -0.06, -0.46),
        Vec3::new(0.21, 0.15, 0.28),
        14,
        8,
    );
    prims.push(fixed(
        "/P38g/CockpitInterior/PilotTorso",
        P38PartRole::PilotFigure,
        PILOT_SUIT,
        pilot,
    ));

    add_flying_kit(prims, eye);
    let mut head = MeshBuilder::new();
    head.ellipsoid(
        eye + Vec3::new(0.0, -0.085, -0.032),
        Vec3::new(0.098, 0.109, 0.115),
        28,
        16,
    );
    prims.push(fixed(
        "/P38g/CockpitInterior/PilotHelmet",
        P38PartRole::PilotFigure,
        PILOT_HELMET,
        head,
    ));

    let mut vest = MeshBuilder::new();
    vest.ellipsoid(
        eye + Vec3::new(0.0, -0.02, -0.40),
        Vec3::new(0.17, 0.13, 0.18),
        12,
        6,
    );
    prims.push(fixed(
        "/P38g/CockpitInterior/MaeWestVest",
        P38PartRole::PilotFigure,
        LIFE_VEST,
        vest,
    ));
}

/// Representative flying kit for an external view. The USAF Museum's
/// "WWII USAAF Aircrews" fighter exhibit shows the helmet receivers,
/// oxygen mask and life jacket. Fit, colours and dimensions are estimates,
/// not a claim about any individual pilot.
fn add_flying_kit(prims: &mut Vec<P38MeshPrim>, eye: Vec3) {
    let mut rubber = MeshBuilder::new();
    let mut glass = MeshBuilder::new();
    let mut collar = MeshBuilder::new();
    let mut strap = MeshBuilder::new();
    collar.tube(
        eye - Vec3::new(0.0, 0.078, 0.26),
        eye - Vec3::new(0.0, 0.078, 0.10),
        0.088,
        0.065,
        20,
    );
    rubber.ellipsoid(
        eye + Vec3::new(0.0, 0.007, -0.08),
        Vec3::new(0.062, 0.052, 0.067),
        24,
        12,
    );
    for side in [-1.0, 1.0] {
        let ear = eye + Vec3::new(side * 0.092, -0.092, -0.038);
        rubber.ellipsoid(ear, Vec3::new(0.023, 0.049, 0.052), 20, 12);
        strap.ellipsoid(
            ear + Vec3::X * side * 0.017,
            Vec3::new(0.012, 0.035, 0.038),
            20,
            12,
        );
        let lens = eye + Vec3::new(side * 0.041, 0.012, 0.0);
        rubber.ellipsoid(lens, Vec3::new(0.049, 0.022, 0.035), 20, 12);
        glass.ellipsoid(
            lens + Vec3::Y * 0.012,
            Vec3::new(0.041, 0.015, 0.028),
            20,
            12,
        );
        let shoulder = eye + Vec3::new(side * 0.135, -0.055, -0.29);
        collar.ellipsoid(shoulder, Vec3::new(0.079, 0.123, 0.092), 20, 12);
    }
    let band: Vec<Vec<Vec3>> = [-0.010, 0.010]
        .into_iter()
        .map(|dz| {
            (0..=28)
                .map(|i| {
                    let (s, c) = (0.79 * std::f32::consts::PI * (i as f32 / 14.0 - 1.0)).sin_cos();
                    eye + Vec3::new(0.098 * s, -0.085 - 0.11 * c, dz - 0.012 * (1.0 + c))
                })
                .collect()
        })
        .collect();
    strap.loft_open(&band, Inside::Point(eye - 0.085 * Vec3::Y));
    let lenses = crate::mesh::mat([0.035, 0.048, 0.055], 0.05, 0.16);
    for (name, material, mesh) in [
        ("HelmetReceiversAndMask", PANEL_BLACK, rubber),
        ("GoggleLenses", lenses, glass),
        ("GoggleStrap", PILOT_HELMET, strap),
        ("PilotCollar", PILOT_SUIT, collar),
    ] {
        prims.push(fixed(
            &format!("/P38g/CockpitInterior/{name}"),
            P38PartRole::PilotFigure,
            material,
            mesh,
        ));
    }
}
