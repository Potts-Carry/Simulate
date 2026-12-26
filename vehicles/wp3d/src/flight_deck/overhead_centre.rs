//! Switches of the broad centre overhead panel, group by group as `cockpit_03` (N42RF, 2006)
//! shows them: electrical to port under four clear boxes and a tan card, engine starting on
//! black plates in the middle, and ice protection to starboard, with the white lines that tie
//! the electrical switches together.
//!
//! The groups, their finish, and their order are read from that photograph. Its lettering is
//! not legible, so none is given, and places within a group are good to about an inch.

use glam::Vec3;

use super::{BRUSHED_STEEL, OVERHEAD_BLUE_GREY, SWITCH_COVER, interior};
use crate::drawing::INCH_M;
use crate::faceplate::{FACEPLATE_BLACK, Face, PanelKit};
use crate::mesh::{MeshBuilder, Wp3dMaterial, Wp3dMeshPrim, centroid_glass_prim, glass};

/// Yellowed clear plastic of the four large boxes.
const BOX_PLASTIC: Wp3dMaterial = glass([0.74, 0.66, 0.50], 0.16, 0.34);
/// Middles of the four boxes, inches: `x` on the face, and their common `y`.
const BOX_X_IN: [f32; 4] = [-21.4, -16.9, -12.4, -7.9];
const BOX_Y_IN: f32 = 9.9;

/// One row of like controls: the first one's place, the pitch, and what stands in it, a letter
/// each: `t` toggle, `g` red guard, `k` selector, `s` small selector, `a` amber and `n` green
/// lamp, `m` meter, `-` nothing.
type Row = ([f32; 2], f32, &'static str);

const PORT_ROWS: [Row; 7] = [
    ([-22.6, 4.3], 1.75, "ttktgttktt"),
    ([-22.6, 2.3], 1.75, "atttk-tatt"),
    ([-22.4, 0.0], 2.55, "m-tktm-"),
    ([-22.6, -2.3], 1.75, "tkttt-gtkt"),
    ([-22.4, -4.7], 2.55, "ktm-mtk"),
    ([-22.6, -7.2], 1.75, "ttsttkttst"),
    ([-22.6, -9.4], 1.75, "nttattttna"),
];
const MIDDLE_ROWS: [Row; 6] = [
    ([-3.0, 9.6], 1.5, "tstst"),
    ([-3.2, 7.0], 1.6, "g-k-g"),
    ([-3.0, 3.1], 1.5, "tttgt"),
    ([-3.0, -1.9], 1.5, "ttttt"),
    ([-3.0, -4.3], 1.5, "gtstg"),
    ([-3.0, -8.4], 1.5, "akska"),
];
const STARBOARD_ROWS: [Row; 7] = [
    ([7.0, 9.8], 1.75, "ttttgtgttt"),
    ([7.0, 7.5], 1.75, "ttt-gtgsgt"),
    ([7.0, 4.6], 1.75, "gtgtgtttkt"),
    ([7.0, 2.2], 1.75, "gtgt-tgatt"),
    ([7.2, -0.9], 2.55, "gtgmtk-"),
    ([7.2, -4.0], 2.55, "gmmmgtt"),
    ([7.0, -8.0], 1.75, "tktt-ttktn"),
];

fn put(kit: &mut PanelKit, f: Face, rows: &[Row]) {
    for &([x0, y], pitch, controls) in rows {
        for (i, what) in (0_u8..).zip(controls.bytes()) {
            let at = [x0 + pitch * f32::from(i), y];
            match what {
                b't' => kit.toggle(f, at),
                b'g' => kit.guard(f, at),
                b'k' => kit.knob(f, at, 0.40),
                b's' => kit.knob(f, at, 0.26),
                b'a' | b'n' => kit.lamp(f, at, what == b'a'),
                b'm' => kit.meter(f, at, 0.88, -1.4 + 0.35 * f32::from(i)),
                _ => {}
            }
        }
    }
}

/// White lines from supply to bus on the electrical panels.
fn bus_lines(kit: &mut PanelKit, f: Face) {
    const LINES: [&[[f32; 2]]; 9] = [
        &[[-23.4, 5.75], [-6.0, 5.75]],
        &[[-20.9, 5.75], [-20.9, 3.4], [-15.6, 3.4], [-15.6, 5.75]],
        &[[-12.1, 5.75], [-12.1, 3.4], [-8.6, 3.4]],
        &[[-23.4, 1.35], [-17.6, 1.35], [-17.6, -1.25]],
        &[[-14.8, 1.35], [-6.0, 1.35]],
        &[[-23.4, -3.4], [-10.0, -3.4], [-10.0, -1.25], [-6.0, -1.25]],
        &[[-17.3, -3.4], [-17.3, -6.1], [-22.4, -6.1]],
        &[[-13.6, -6.1], [-6.0, -6.1], [-6.0, -3.4]],
        &[[-23.4, -8.3], [-6.0, -8.3]],
    ];
    for line in LINES {
        for pair in line.windows(2) {
            if let &[from, to] = pair {
                kit.rule(f, from, to);
            }
        }
    }
}

/// Bent-wire rail that keeps hands off the start switches.
fn guard_rail(f: Face) -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let n = f.normal();
    let rail = [
        ([-4.0_f32, 5.7_f32], 0.002_f32),
        ([-4.0, 5.6], 0.026),
        ([-3.8, 1.5], 0.030),
        ([-3.2, 1.2], 0.030),
        ([4.0, 1.2], 0.030),
        ([4.6, 1.5], 0.030),
        ([4.8, 5.6], 0.026),
        ([4.8, 5.7], 0.002),
    ]
    .map(|(xy, lift)| f.on_plate(xy) + n * lift);
    mesh.conduit(&rail, 0.0028, 8);
    mesh
}

/// Builds the plates and controls of the centre panel on `f`.
pub(super) fn prims(f: Face) -> Vec<Wp3dMeshPrim> {
    let mut grey = PanelKit::default();
    let mut black = PanelKit::default();
    let mut boxes = MeshBuilder::new();
    let mut card = MeshBuilder::new();
    let n = f.normal();
    // Two grey sheets to port and two to starboard, joined under the black middle.
    for (x, w) in [(-15.0_f32, 20.8_f32), (15.6, 20.6)] {
        for (y, h) in [(5.85_f32, 11.5_f32), (-5.7, 11.6)] {
            grey.plate(f, [x, y], [w, h]);
        }
    }
    grey.plate(f, [0.35, -6.6], [9.9, 9.8]);
    for (y, h) in [(8.45_f32, 6.2_f32), (2.9, 4.9), (-0.7, 2.3)] {
        black.plate(f, [0.35, y], [9.7, h]);
    }
    put(&mut grey, f, &PORT_ROWS);
    put(&mut grey, f, &STARBOARD_ROWS);
    let split = MIDDLE_ROWS.split_at(4);
    put(&mut black, f, split.0);
    put(&mut grey, f, split.1);
    bus_lines(&mut grey, f);
    for x in BOX_X_IN {
        grey.guard(f, [x, BOX_Y_IN]);
        boxes.casting(
            f.on_plate([x, BOX_Y_IN]) + n * 0.014,
            f.right_axis() * 0.040,
            f.up_axis() * 0.036,
            n * 0.0135,
            0.004,
        );
    }
    card.slab(
        f.on_plate([-16.0, 7.0]) + n * 0.0012,
        f.right_axis() * (6.2 * INCH_M),
        f.up_axis() * (0.62 * INCH_M),
        n * 0.0010,
    );
    let mut out = vec![
        interior("Overhead/TanCard", SWITCH_COVER, card),
        interior("Overhead/StartGuardRail", BRUSHED_STEEL, guard_rail(f)),
        centroid_glass_prim(
            "/Wp3d/FlightDeck/Overhead/SwitchBoxCoverGlass",
            BOX_PLASTIC,
            boxes,
        ),
    ];
    out.extend(grey.into_prims("/Wp3d/FlightDeck/Overhead/Centre", OVERHEAD_BLUE_GREY));
    out.extend(black.into_prims("/Wp3d/FlightDeck/Overhead/Start", FACEPLATE_BLACK));
    out
}

/// Four riveted sheet-metal gussets, drilled for lightness, that carry the roof frames either
/// side of the ditching hatch (`cockpit_03`).
pub(super) fn hatch_gussets(plates: &mut MeshBuilder, holes: &mut MeshBuilder, at: [Vec3; 3]) {
    let [corner, along, down] = at;
    let n = along.cross(down).normalize_or(Vec3::X);
    let outline = [
        corner,
        corner + along,
        corner + along * 0.30 + down,
        corner + down,
    ];
    for side in [-1.0_f32, 1.0] {
        let sheet: Vec<Vec3> = outline.iter().map(|&p| p + n * (0.0012 * side)).collect();
        plates.polygon(&sheet, n * side);
        for (u, v) in [
            (0.14_f32, 0.2_f32),
            (0.40, 0.2),
            (0.66, 0.2),
            (0.14, 0.5),
            (0.38, 0.5),
            (0.14, 0.8),
        ] {
            let c = corner + along * u + down * v + n * (0.0014 * side);
            holes.tube(c, c + n * (0.0003 * side), 0.0085, 0.0085, 16);
        }
    }
}
