//! Fixed structure and faceplates of the Lockheed P-3 centre pedestal (`FS 207..231`): fuel
//! management deck under the instrument board, control display unit, AFCS shelf with its large
//! turn knob, radio stacks falling away on both flanks, and the chamfered aft trim face.
//!
//! Stations and heights were traced from `cockpit_01` by casting its pixels onto the pedestal
//! from a camera solved on the instrument board; panel contents follow `cockpit_04` and
//! `cockpit_05`.

use glam::Vec3;

use super::{
    CONSOLE_SLATE, DIAL_BLANK, LAMP_GREEN, MACHINED_ALU, PLACARD_BLUE_GLASS, control_bezel,
    interior,
};
use crate::cabin_contract::FLIGHT_DECK_FLOOR_WL_IN;
use crate::drawing::{INCH_M, station_to_m};
use crate::faceplate::{Bank, FACEPLATE_BLACK, Face, PanelKit};
use crate::mesh::{MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed};
use crate::stations::PEDESTAL_GREY;

/// Forward and aft edges of the fuel deck `(FS, WL)`, inches.
const FUEL_DECK: ((f32, f32), (f32, f32)) = ((207.6, 162.1), (222.0, 156.4));
/// Forward and aft edges of the AFCS shelf `(FS, WL)`, inches.
const SHELF: ((f32, f32), (f32, f32)) = ((222.0, 156.4), (229.2, 153.7));
/// Forward and aft edges of the falling radio stacks `(FS, WL)`, inches.
const RADIO_DECK: ((f32, f32), (f32, f32)) = ((222.4, 155.4), (229.6, 150.1));
/// Station of the vertical aft trim face, inches.
pub(super) const AFT_FACE_FS_IN: f32 = 230.6;

/// Waterline of the AFCS shelf at station `fs`, inches.
pub(super) fn shelf_wl(fs: f32) -> f32 {
    let ((f0, w0), (f1, w1)) = SHELF;
    w0 + (w1 - w0) * (fs - f0) / (f1 - f0)
}

/// Face lying on the line between two `(FS, WL)` points at buttline `bl`, facing up and aft.
fn deck_face(bl: f32, (fore, aft): ((f32, f32), (f32, f32))) -> Face {
    let (a, b) = (
        station_to_m(fore.0, bl, fore.1),
        station_to_m(aft.0, bl, aft.1),
    );
    Face::new((a + b) * 0.5, Vec3::X, a - b)
}

/// Builds the pedestal casting and all of its fixed panels.
pub(super) fn prims() -> Vec<Wp3dMeshPrim> {
    let mut kit = PanelKit::default();
    add_fuel_deck(&mut kit);
    add_display_unit_and_selectors(&mut kit);
    add_shelf(&mut kit);
    add_radio_stacks(&mut kit);
    add_aft_face(&mut kit);
    let mut foot = MeshBuilder::new();
    extrude(
        &mut foot,
        &[
            (209.0, FLIGHT_DECK_FLOOR_WL_IN),
            (209.0, 147.0),
            (223.0, 147.0),
            (223.0, FLIGHT_DECK_FLOOR_WL_IN),
        ],
        -11.0,
        11.0,
    );

    let mut out = vec![
        interior("CenterPedestal/Housing", PEDESTAL_GREY, casting()),
        interior("CenterPedestal/Foot", CONSOLE_SLATE, foot),
    ];
    out.extend(autopilot_and_display());
    out.extend(kit.into_prims("/Wp3d/FlightDeck/CenterPedestal/", FACEPLATE_BLACK));
    out
}

/// Extrudes the convex side profile `(FS, WL)` between two buttlines.
fn extrude(mesh: &mut MeshBuilder, profile: &[(f32, f32)], bl0: f32, bl1: f32) {
    let row = |bl: f32| -> Vec<Vec3> {
        profile
            .iter()
            .map(|&(fs, wl)| station_to_m(fs, bl, wl))
            .collect()
    };
    let (left, right) = (row(bl0), row(bl1));
    let middle =
        left.iter().chain(&right).copied().sum::<Vec3>() / (2 * profile.len()).max(1) as f32;
    mesh.polygon(&left, Vec3::NEG_X);
    mesh.polygon(&right, Vec3::X);
    let next = |ring: &[Vec3], i: usize| ring.get((i + 1) % ring.len().max(1)).copied();
    for (i, (&a, &b)) in left.iter().zip(&right).enumerate() {
        if let (Some(c), Some(d)) = (next(&right, i), next(&left, i)) {
            mesh.polygon(&[a, b, c, d], (a + b + c + d) * 0.25 - middle);
        }
    }
}

fn casting() -> MeshBuilder {
    let mut body = MeshBuilder::new();
    let (deck_fore, deck_aft) = FUEL_DECK;
    extrude(
        &mut body,
        &[(207.4, 146.0), deck_fore, deck_aft, (222.0, 146.0)],
        -9.2,
        9.6,
    );
    let (radio_fore, radio_aft) = RADIO_DECK;
    for side in [-1.0_f32, 1.0] {
        let (a, b) = (side * 9.2, side * 14.5);
        extrude(
            &mut body,
            &[
                (207.4, 145.4),
                (207.4, 156.6),
                (210.5, 157.0),
                (221.8, 155.6),
                (222.4, 145.4),
            ],
            a.min(b),
            a.max(b),
        );
        let (a, b) = (side * 8.5, side * 14.6);
        extrude(
            &mut body,
            &[
                (221.8, 145.4),
                radio_fore,
                radio_aft,
                (229.9, 149.6),
                (229.9, 145.4),
            ],
            a.min(b),
            a.max(b),
        );
    }
    add_shelf_box(&mut body);
    body
}

/// Centre box carrying the AFCS shelf, its aft corners cut back as on the real casting.
fn add_shelf_box(body: &mut MeshBuilder) {
    let (_, (edge_fs, edge_wl)) = SHELF;
    let top = [
        station_to_m(222.0, -8.5, 156.4),
        station_to_m(222.0, 8.5, 156.4),
        station_to_m(226.6, 8.5, shelf_wl(226.6)),
        station_to_m(edge_fs, 5.4, edge_wl),
        station_to_m(edge_fs, -5.4, edge_wl),
        station_to_m(226.6, -8.5, shelf_wl(226.6)),
    ];
    body.polygon(&top, Vec3::Z);
    let face = |bl: f32, wl: f32| station_to_m(AFT_FACE_FS_IN, bl, wl);
    body.polygon(
        &[
            station_to_m(edge_fs, -5.4, edge_wl),
            station_to_m(edge_fs, 5.4, edge_wl),
            face(5.4, 152.4),
            face(-5.4, 152.4),
        ],
        Vec3::new(0.0, -1.0, 1.0),
    );
    body.polygon(
        &[
            face(-5.4, 152.4),
            face(5.4, 152.4),
            face(8.5, 149.6),
            face(8.5, 145.4),
            face(-8.5, 145.4),
            face(-8.5, 149.6),
        ],
        Vec3::NEG_Y,
    );
    for side in [-1.0_f32, 1.0] {
        body.polygon(
            &[
                station_to_m(226.6, side * 8.5, shelf_wl(226.6)),
                station_to_m(edge_fs, side * 5.4, edge_wl),
                face(side * 5.4, 152.4),
                face(side * 8.5, 149.6),
            ],
            Vec3::new(side, -1.0, 0.6),
        );
        body.polygon(
            &[
                station_to_m(222.0, side * 8.5, 156.4),
                station_to_m(226.6, side * 8.5, shelf_wl(226.6)),
                face(side * 8.5, 149.6),
                face(side * 8.5, 145.4),
                station_to_m(222.0, side * 8.5, 145.4),
            ],
            Vec3::X * side,
        );
    }
    body.polygon(
        &[
            face(-8.5, 145.4),
            face(8.5, 145.4),
            station_to_m(222.0, 8.5, 145.4),
            station_to_m(222.0, -8.5, 145.4),
        ],
        Vec3::NEG_Z,
    );
}

/// Fuel boost, crossfeed, and transfer panel under the instrument board (`cockpit_04`).
fn add_fuel_deck(kit: &mut PanelKit) {
    let f = deck_face(0.0, FUEL_DECK);
    kit.plate(f, [3.3, 2.7], [12.4, 10.0]);
    kit.meter(f, [3.2, 6.2], 0.78, 0.7);
    for (i, x) in [-1.7_f32, 0.8, 3.2, 5.6, 8.0].into_iter().enumerate() {
        kit.meter(f, [x, 0.6], 0.98, -1.4 + 0.45 * i as f32);
        kit.toggle(f, [x, -1.5]);
    }
    for x in [-2.3_f32, 8.8] {
        for y in [6.6_f32, 4.9, 3.2] {
            kit.toggle(f, [x, y]);
        }
    }
    for x in [2.0_f32, 4.4] {
        kit.guard(f, [x, 3.6]);
    }
    for (i, x) in [-0.9_f32, 0.7, 5.7, 7.3].into_iter().enumerate() {
        kit.legend(f, [x, 7.2], 0.9);
        kit.lamp(f, [x, 2.4], i % 2 == 0);
    }
    kit.legend(f, [3.2, 2.2], 1.8);
}

/// Control display unit keyboard, course knobs, and the selector rows aft of the fuel panel.
fn add_display_unit_and_selectors(kit: &mut PanelKit) {
    let f = deck_face(0.0, FUEL_DECK);
    kit.bank(f, [-6.4, 4.8], [6.4, 5.6], Bank::Switches);
    kit.plate(f, [-6.4, -0.4], [6.4, 4.6]);
    kit.bank(f, [-6.4, -4.0], [6.4, 2.5], Bank::Keys);
    kit.plate(f, [-6.4, -6.5], [6.4, 2.3]);
    for (x, r) in [(-8.5_f32, 0.40_f32), (-6.6, 0.32), (-4.4, 0.40)] {
        kit.knob(f, [x, -6.5], r);
    }
    kit.bank(f, [3.3, -3.7], [12.4, 2.4], Bank::Selectors);
    kit.plate(f, [0.1, -6.3], [6.0, 2.5]);
    for y in [-5.7_f32, -6.3, -6.9] {
        kit.legend(f, [0.1, y], 5.0);
    }
    kit.bank(f, [6.5, -6.3], [6.0, 2.5], Bank::Switches);
}

/// Push-light column panel, turn knob plate, and flap detent plate on the shelf.
fn add_shelf(kit: &mut PanelKit) {
    let f = deck_face(0.0, SHELF);
    kit.plate(f, [-5.6, 0.2], [5.4, 6.4]);
    for x in [-7.3_f32, -5.6, -3.9] {
        kit.toggle(f, [x, 1.9]);
        kit.readout(f, [x, -0.2], [0.9, 0.62]);
        kit.legend(f, [x, 2.9], 0.9);
        kit.legend(f, [x, -0.9], 0.8);
        kit.toggle(f, [x, -2.0]);
    }
    kit.plate(f, [5.6, 0.6], [5.0, 5.8]);
    for y in [2.4_f32, 0.9, -0.6] {
        kit.legend(f, [6.9, y], 1.4);
    }
}

/// NAV, UHF, and flight director heads on the falling flanks (`cockpit_05`).
fn add_radio_stacks(kit: &mut PanelKit) {
    for side in [-1.0_f32, 1.0] {
        let f = deck_face(side * 11.55, RADIO_DECK);
        kit.plate(f, [0.0, 3.4], [5.8, 1.8]);
        kit.knob(f, [-1.6, 3.4], 0.40);
        kit.knob(f, [0.6, 3.4], 0.28);
        kit.legend(f, [2.0, 3.4], 1.1);
        for x in [-1.46_f32, 1.46] {
            kit.plate(f, [x, 1.3], [2.85, 2.3]);
            kit.readout(f, [x, 1.75], [2.0, 0.72]);
            kit.knob(f, [x - 0.6, 0.65], 0.26);
            kit.knob(f, [x + 0.6, 0.65], 0.26);
        }
        kit.bank(f, [-0.85, -2.2], [4.1, 4.3], Bank::Keys);
        kit.plate(f, [2.1, -2.2], [1.6, 4.3]);
        kit.knob(f, [2.1, -1.1], 0.44);
        kit.knob(f, [2.1, -3.1], 0.36);
    }
}

fn add_aft_face(kit: &mut PanelKit) {
    let f = Face::new(station_to_m(AFT_FACE_FS_IN, 0.0, 148.6), Vec3::X, Vec3::Z);
    kit.plate(f, [-1.9, 0.0], [4.2, 4.6]);
    kit.plate(f, [2.9, 0.0], [4.8, 4.6]);
    kit.legend(f, [-1.9, 1.9], 2.4);
    kit.toggle(f, [4.4, 1.1]);
    kit.knob(f, [3.4, -0.7], 0.40);
    kit.knob(f, [4.6, -0.8], 0.28);
}

/// AFCS artwork, the iconic turn control knob, and the lit control display unit screen.
fn autopilot_and_display() -> Vec<Wp3dMeshPrim> {
    let shelf = deck_face(0.0, SHELF);
    let deck = deck_face(0.0, FUEL_DECK);
    let up = shelf.normal();
    let mut artwork = MeshBuilder::new();
    artwork.label_quad(
        shelf.at([0.1, 0.1]) + up * 0.0012,
        shelf.right_axis() * (2.55 * INCH_M),
        shelf.up_axis() * (3.17 * INCH_M),
    );
    let mut knob = MeshBuilder::new();
    let turn = shelf.at([0.1, -0.7]) + up * 0.0016;
    knob.tube(turn, turn + up * 0.006, 0.046, 0.046, 40);
    knob.fluted(turn + up * 0.006, up, 1.62 * INCH_M, 0.022, 20);
    knob.slab(
        turn + up * 0.033,
        (shelf.right_axis() * 0.94 + shelf.up_axis() * 0.34) * (1.46 * INCH_M),
        (shelf.up_axis() * 0.94 - shelf.right_axis() * 0.34) * 0.0055,
        up * 0.006,
    );
    let mut bezel = MeshBuilder::new();
    let mut screen = MeshBuilder::new();
    let mut text = MeshBuilder::new();
    let (n, right, rise) = (deck.normal(), deck.right_axis(), deck.up_axis());
    let centre = deck.at([-6.4, -0.4]) + n * 0.0032;
    bezel.casting(
        centre + n * 0.004,
        right * 0.074,
        rise * 0.054,
        n * 0.004,
        0.004,
    );
    screen.slab(centre + n * 0.0082, right * 0.056, rise * 0.042, n * 0.0004);
    for row in 0..7_u32 {
        for col in 0..9_u32 {
            if (row * 5 + col * 3) % 7 < 3 {
                continue;
            }
            text.slab(
                centre
                    + n * 0.0088
                    + right * (-0.044 + 0.011 * col as f32)
                    + rise * (0.033 - 0.011 * row as f32),
                right * 0.0040,
                rise * 0.0015,
                n * 0.0001,
            );
        }
    }
    vec![
        fixed(
            "/Wp3d/FlightDeck/CenterPedestal/afcs_autopilot_panel/empty",
            Wp3dPartRole::DisplaySurface,
            DIAL_BLANK,
            artwork,
        ),
        interior("CenterPedestal/AfcsTurnKnob", MACHINED_ALU, knob),
        control_bezel("CenterPedestal/CduBezel", bezel),
        interior("CenterPedestal/CduScreen", PLACARD_BLUE_GLASS, screen),
        interior("CenterPedestal/CduText", LAMP_GREEN, text),
    ]
}
