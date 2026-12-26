//! Fixed structure and faceplates of the Lockheed P-3 centre pedestal (`FS 207..231`): fuel
//! management deck under the instrument board, control display unit, AFCS shelf with its large
//! turn knob, radio stacks falling away on both flanks, and the chamfered aft trim face.
//!
//! Stations and heights were traced from `cockpit_01` by casting its pixels onto the pedestal
//! from a camera solved on the instrument board; panel contents follow `cockpit_04` and
//! `cockpit_05`.

use glam::{DMat4, Mat3, Quat, Vec3};

use super::panel_bezels::{
    FACE_RECESS_M, FRONT_Y_M, add_cover_glass, add_stepped_bezel, dial_face,
};
use super::panel_layout::fuel_dials;
use super::pedestal_details::{
    EDGE_RADIUS_IN, add_fuel_lines, add_selector_heads, add_shelf_details, add_trim_plate,
    round_end,
};
use super::{
    CADMIUM, CONSOLE_SLATE, COVER_GLASS, DECK_GREY, DIAL_BLANK, LAMP_GREEN, MACHINED_ALU,
    PLACARD_BLUE_GLASS, control_bezel, interior,
};
use crate::cabin_contract::FLIGHT_DECK_FLOOR_WL_IN;
use crate::drawing::{INCH_M, station_to_m};
use crate::faceplate::{Bank, FACEPLATE_BLACK, Face, PanelKit};
use crate::mesh::{
    MeshBuilder, Wp3dMaterial, Wp3dMeshPrim, Wp3dPartRole, centroid_glass_prim, fixed, mat,
};
use crate::stations::PEDESTAL_GREY;

/// Forward and aft edges of the fuel deck `(FS, WL)`, inches.
const FUEL_DECK: ((f32, f32), (f32, f32)) = ((207.6, 162.1), (222.0, 156.4));
/// Forward and aft edges of the AFCS shelf `(FS, WL)`, inches.
const SHELF: ((f32, f32), (f32, f32)) = ((222.0, 156.4), (229.2, 153.7));
/// Forward and aft edges of the falling radio stacks `(FS, WL)`, inches.
const RADIO_DECK: ((f32, f32), (f32, f32)) = ((222.4, 155.4), (229.6, 150.1));
/// Worn pale plastic of the radio keys and course knobs (`cockpit_01`).
const CAP_GREY: Wp3dMaterial = mat([0.36, 0.36, 0.33], 0.0, 0.55);
/// White face of the port radio head (`cockpit_01`).
const HEAD_WHITE: Wp3dMaterial = mat([0.52, 0.52, 0.49], 0.0, 0.50);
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
    let [mut pale, mut white, mut grey] = [(); 3].map(|()| MeshBuilder::new());
    add_shelf(&mut kit, &mut pale, &mut grey);
    add_radio_stacks(&mut kit, &mut pale, &mut white);
    add_course_knobs(&mut pale, &mut grey);
    add_aft_face(&mut kit, &mut pale);
    let mut foot = MeshBuilder::new();
    extrude(
        &mut foot,
        &[
            (209.0, FLIGHT_DECK_FLOOR_WL_IN),
            (209.0, 147.0),
            (219.0, 147.0),
            (219.0, FLIGHT_DECK_FLOOR_WL_IN),
        ],
        -11.0,
        11.0,
    );
    // Dark bar across the floor behind the pedestal, and the post that holds it.
    let bar = |bl: f32| station_to_m(222.6, bl, 135.4);
    foot.tube(bar(-17.4), bar(17.4), 0.016, 0.016, 18);
    foot.cuboid(
        station_to_m(223.4, -3.6, FLIGHT_DECK_FLOOR_WL_IN),
        station_to_m(221.0, -0.6, 145.6),
    );

    let mut out = vec![
        interior("CenterPedestal/Housing", PEDESTAL_GREY, casting()),
        interior("CenterPedestal/Foot", CONSOLE_SLATE, foot),
        interior("CenterPedestal/PaleKeys", CAP_GREY, pale),
        interior("CenterPedestal/WhiteRadioHead", HEAD_WHITE, white),
        interior("CenterPedestal/EmbossedPlate", DECK_GREY, grey),
    ];
    out.extend(fuel_gauges());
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
    let ahead = [
        (207.4, 145.4),
        (207.4, 156.6),
        (210.5, 157.0),
        (221.8, 155.6),
        (222.4, 145.4),
    ];
    let behind = [
        (221.8, 145.4),
        radio_fore,
        radio_aft,
        (229.9, 149.6),
        (229.9, 145.4),
    ];
    for side in [-1.0_f32, 1.0] {
        for (profile, inboard) in [(ahead, 9.2_f32), (behind, 8.5)] {
            let (a, b) = (side * inboard, side * (15.3 - EDGE_RADIUS_IN));
            extrude(&mut body, &profile, a.min(b), a.max(b));
            round_end(&mut body, &profile, b, side);
        }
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
            face(5.4, 153.4),
            face(-5.4, 153.4),
        ],
        Vec3::new(0.0, -1.0, 1.0),
    );
    body.polygon(
        &[
            face(-5.4, 153.4),
            face(5.4, 153.4),
            face(8.5, 150.8),
            face(8.5, 145.4),
            face(-8.5, 145.4),
            face(-8.5, 150.8),
        ],
        Vec3::NEG_Y,
    );
    for side in [-1.0_f32, 1.0] {
        body.polygon(
            &[
                station_to_m(226.6, side * 8.5, shelf_wl(226.6)),
                station_to_m(edge_fs, side * 5.4, edge_wl),
                face(side * 5.4, 153.4),
                face(side * 8.5, 150.8),
            ],
            Vec3::new(side, -1.0, 0.6),
        );
        body.polygon(
            &[
                station_to_m(222.0, side * 8.5, 156.4),
                station_to_m(226.6, side * 8.5, shelf_wl(226.6)),
                face(side * 8.5, 150.8),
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
        // The second and fourth are the live gauges (`fuel_gauges`).
        if i % 2 == 0 {
            kit.meter(f, [x, 0.6], 0.98, -1.4 + 0.45 * i as f32);
        }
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
    add_fuel_lines(kit, f);
}

/// The two live fuel gauges in the fuel panel's row of five.
fn fuel_gauges() -> Vec<Wp3dMeshPrim> {
    let f = deck_face(0.0, FUEL_DECK);
    let (right, up, n) = (f.right_axis(), f.up_axis(), f.normal());
    let [mut bezels, mut screws, mut glass] = [(); 3].map(|()| MeshBuilder::new());
    let turn = Quat::from_mat3(&Mat3::from_cols(right, -n, up));
    let mut out = Vec::with_capacity(5);
    for (dial, xy) in fuel_dials() {
        // Raised so that the whole case, face included, stands on the unpierced plate.
        let seat = f.on_plate(xy) + n * (FRONT_Y_M + FACE_RECESS_M);
        let place = DMat4::from_rotation_translation(turn.as_dquat(), seat.as_dvec3());
        let [mut b, mut s, mut g] = [(); 3].map(|()| MeshBuilder::new());
        add_stepped_bezel(&mut b, &mut s, dial);
        add_cover_glass(&mut g, dial);
        // The case between the plate and the bezel's flange.
        let (r, rise) = (dial.hole_radius(), FACE_RECESS_M + 0.0002);
        let wall = [
            [0.0, r],
            [rise, r],
            [rise, r - 0.0006],
            [0.0, r - 0.0006],
            [0.0, r],
        ];
        bezels.revolve(f.on_plate(xy), n, &wall, 48);
        bezels.join(b.placed(seat, turn));
        screws.join(s.placed(seat, turn));
        glass.join(g.placed(seat, turn));
        out.push(dial_face(place, dial));
    }
    out.push(control_bezel("CenterPedestal/FuelGaugeBezels", bezels));
    out.push(interior("CenterPedestal/FuelGaugeScrews", CADMIUM, screws));
    let pane = Wp3dMaterial {
        opacity: 1.0 - (1.0 - COVER_GLASS.opacity).sqrt(),
        ..COVER_GLASS
    };
    let path = "/Wp3d/FlightDeck/CenterPedestal/FuelGaugeCoverGlass";
    out.push(centroid_glass_prim(path, pane, glass));
    out
}

/// Control display unit keyboard, course knobs, and the selector rows aft of the fuel panel.
fn add_display_unit_and_selectors(kit: &mut PanelKit) {
    let f = deck_face(0.0, FUEL_DECK);
    kit.bank(f, [-6.4, 4.8], [6.4, 5.6], Bank::Switches);
    kit.plate(f, [-6.4, -0.4], [6.4, 4.6]);
    kit.bank(f, [-6.4, -4.0], [6.4, 2.5], Bank::Keys);
    kit.plate(f, [-6.4, -6.5], [6.4, 2.3]);
    add_selector_heads(kit, f);
    kit.bank(f, [6.5, -6.3], [6.0, 2.5], Bank::Switches);
}

/// Three pale stacked knobs, and the grey plate beside them with its three embossed rows.
fn add_course_knobs(pale: &mut MeshBuilder, grey: &mut MeshBuilder) {
    let f = deck_face(0.0, FUEL_DECK);
    let n = f.normal();
    for x in [-8.4_f32, -6.4, -4.5] {
        let base = f.on_plate([x, -6.7]);
        pale.fluted(base, n, 0.0115, 0.011, 12);
        pale.fluted(base + n * 0.011, n, 0.0080, 0.014, 10);
    }
    grey.casting(
        f.at([0.1, -6.4]) + n * 0.0016,
        f.right_axis() * (3.0 * INCH_M),
        f.up_axis() * (1.2 * INCH_M),
        n * 0.0016,
        0.004,
    );
    for y in [-5.7_f32, -6.4, -7.1] {
        for i in 0..9_u8 {
            let at = f.at([-2.3 + 0.6 * f32::from(i), y]) + n * 0.0032;
            grey.casting(
                at,
                f.right_axis() * 0.0056,
                f.up_axis() * 0.0034,
                n * 0.0008,
                0.0012,
            );
        }
    }
}

/// Push-cap column panel, turn knob plate, and flap detent plate on the shelf.
fn add_shelf(kit: &mut PanelKit, pale: &mut MeshBuilder, grey: &mut MeshBuilder) {
    let f = deck_face(0.0, SHELF);
    kit.plate(f, [-5.6, 0.2], [5.4, 6.4]);
    for x in [-7.3_f32, -5.6, -3.9] {
        kit.toggle(f, [x, 1.9]);
        kit.legend(f, [x, 2.9], 0.9);
        kit.legend(f, [x, -0.9], 0.8);
        kit.toggle(f, [x, -2.0]);
    }
    kit.plate(f, [5.6, 0.6], [5.0, 5.8]);
    for y in [2.4_f32, 0.9, -0.6] {
        kit.legend(f, [6.9, y], 1.4);
    }
    add_shelf_details(kit, pale, f);
    add_trim_plate(grey, f);
}

/// Radio heads on the falling flanks, a different set on each (`cockpit_01`): to port a white
/// one with a dark window, over two rows of pale keys; to starboard six pale keys over two knobs.
fn add_radio_stacks(kit: &mut PanelKit, pale: &mut MeshBuilder, white: &mut MeshBuilder) {
    let mut keys = |f: Face, xs: &[f32], ys: &[f32]| {
        for &x in xs {
            for &y in ys {
                pale.casting(
                    f.on_plate([x, y]) + f.normal() * 0.0022,
                    f.right_axis() * 0.0098,
                    f.up_axis() * 0.0086,
                    f.normal() * 0.0022,
                    0.0018,
                );
            }
        }
    };
    let port = deck_face(-11.9, RADIO_DECK);
    white.casting(
        port.at([0.0, 0.2]) + port.normal() * 0.0016,
        port.right_axis() * (3.0 * INCH_M),
        port.up_axis() * (1.2 * INCH_M),
        port.normal() * 0.0016,
        0.002,
    );
    kit.readout(port, [0.0, 0.55], [2.0, 0.72]);
    for x in [-2.2_f32, 2.2] {
        kit.knob(port, [x, 0.2], 0.34);
    }
    kit.plate(port, [0.0, -2.75], [6.2, 3.5]);
    keys(port, &[-2.3, -1.25, -0.2, 0.85], &[-1.9, -3.1]);
    kit.knob(port, [2.2, -2.7], 0.40);
    let starboard = deck_face(11.9, RADIO_DECK);
    kit.plate(starboard, [0.0, 0.1], [6.2, 4.3]);
    keys(starboard, &[-1.3, 0.0, 1.3], &[1.3, -0.5]);
    kit.legend(starboard, [0.0, -1.5], 3.4);
    kit.plate(starboard, [0.0, -3.3], [6.2, 2.4]);
    for x in [-2.1_f32, 1.7] {
        kit.knob(starboard, [x, -3.0], 0.46);
    }
    for f in [port, starboard] {
        kit.plate(f, [0.0, 3.1], [6.2, 1.6]);
        kit.knob(f, [-1.6, 3.0], 0.36);
        kit.knob(f, [0.6, 3.0], 0.28);
        kit.legend(f, [2.0, 3.0], 1.1);
    }
}

/// Plates of the two trim knobs. The starboard one also carries a black selector and a white
/// rocker (`cockpit_01`).
fn add_aft_face(kit: &mut PanelKit, pale: &mut MeshBuilder) {
    let f = Face::new(station_to_m(AFT_FACE_FS_IN, 0.0, 148.6), Vec3::X, Vec3::Z);
    kit.plate(f, [-1.9, 0.0], [4.2, 4.6]);
    kit.plate(f, [2.9, 0.0], [4.8, 4.6]);
    kit.legend(f, [-1.9, 1.9], 2.4);
    kit.knob(f, [3.35, -0.95], 0.50);
    pale.casting(
        f.on_plate([4.25, 0.6]) + f.normal() * 0.0024,
        f.right_axis() * 0.0115,
        f.up_axis() * 0.0160,
        f.normal() * 0.0024,
        0.0018,
    );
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
