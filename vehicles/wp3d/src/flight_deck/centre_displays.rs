//! Boxed units on the board left of the engine instruments, as N42RF carried them in 2013
//! (`cockpit_01`): a dark upper display, the pale-framed multi-function display below it with
//! keys down its port side and along its foot, a small square display under the boxed standby
//! horizon, the climb indicator's square case, and two narrow control heads.
//!
//! Outlines were cast from that photograph onto the board, good to about 0.3 in. What the lower
//! display shows there cannot be made out; that it carries the weather radar is read from the
//! same unit of N43RF (`cockpit_16`). The heads' keys are drawn without lettering.

use glam::{DMat4, Quat, Vec2, Vec3};

use super::panel::panel_part;
use super::panel_bezels::FRONT_Y_M;
use super::panel_layout::{CLIMB_BL_WL_IN, STANDBY_BL_WL_IN, board_xz};
use super::{BEZEL_BLACK, CADMIUM, COVER_GLASS, DIAL_BLANK};
use crate::drawing::INCH_M;
use crate::mesh::{MeshBuilder, Wp3dMaterial, Wp3dMeshPrim, Wp3dPartRole, mat, part, plate};

/// Pale grey enamel of the lower display and of the square instrument cases.
const CASE_GREY: Wp3dMaterial = mat([0.21, 0.22, 0.22], 0.05, 0.50);
/// Unlit glass of the upper display, which looks a dull dark red.
const GLASS_RED: Wp3dMaterial = mat([0.028, 0.012, 0.011], 0.0, 0.14);
/// Unlit glass of the small displays.
const GLASS_BLUE: Wp3dMaterial = mat([0.010, 0.013, 0.030], 0.0, 0.14);
/// Worn pale caps of the keys.
const KEY_GREY: Wp3dMaterial = mat([0.105, 0.108, 0.105], 0.0, 0.62);

/// A unit's outline on the board: opposite corners `[BL, WL]`, inches, and how proud it stands.
#[derive(Clone, Copy)]
struct Unit {
    low: [f32; 2],
    high: [f32; 2],
    window: [[f32; 2]; 2],
    proud_m: f32,
}

const UPPER: Unit = Unit {
    low: [-11.4, 168.75],
    high: [-5.5, 174.2],
    window: [[-10.75, 169.9], [-6.1, 173.45]],
    proud_m: 0.009,
};
const LOWER: Unit = Unit {
    low: [-17.2, 162.5],
    high: [-10.1, 167.85],
    window: [[-16.1, 163.3], [-10.65, 167.0]],
    proud_m: 0.014,
};
const SMALL: Unit = Unit {
    low: [-15.5, 168.95],
    high: [-12.8, 171.45],
    window: [[-15.2, 169.2], [-13.15, 171.15]],
    proud_m: 0.006,
};

#[derive(Default)]
struct Boxes {
    pale: MeshBuilder,
    black: MeshBuilder,
    keys: MeshBuilder,
    screws: MeshBuilder,
    glass: MeshBuilder,
}

fn rounded([x0, z0]: [f32; 2], [x1, z1]: [f32; 2], r: f32) -> Vec<Vec2> {
    let corners = [
        [x0 + r, z1 - r, 0.75],
        [x1 - r, z1 - r, 0.0],
        [x1 - r, z0 + r, 0.25],
        [x0 + r, z0 + r, 0.5],
    ];
    corners
        .into_iter()
        .flat_map(|[x, z, turn]| {
            (0..=4_u8).map(move |i| {
                let (s, c) = (std::f32::consts::TAU * (turn + f32::from(i) / 16.0)).sin_cos();
                Vec2::new(x + r * s, z + r * c)
            })
        })
        .collect()
}

/// Frame standing `proud` metres off the board round a window whose rim is rounded by `r`.
fn frame(mesh: &mut MeshBuilder, outer: [[f32; 2]; 2], window: Vec<Vec2>, proud: f32, r: f32) {
    let [low, high] = outer;
    let outline: Vec<[f32; 2]> = rounded(low, high, r)
        .into_iter()
        .map(|p| p.to_array())
        .collect();
    let sheet = plate::pierced_sheet(&outline, 0.5 * proud, [window]);
    mesh.join(sheet.placed(Vec3::Y * (FRONT_Y_M - 0.5 * proud), Quat::IDENTITY));
}

fn corners(unit: Unit) -> ([[f32; 2]; 2], [[f32; 2]; 2]) {
    let on = |[bl, wl]: [f32; 2]| board_xz(bl, wl);
    ([on(unit.low), on(unit.high)], unit.window.map(on))
}

/// Middle and half-size of a window, metres.
fn middle([[x0, z0], [x1, z1]]: [[f32; 2]; 2]) -> ([f32; 2], [f32; 2]) {
    (
        [0.5 * (x0 + x1), 0.5 * (z0 + z1)],
        [0.5 * (x1 - x0), 0.5 * (z1 - z0)],
    )
}

/// The frame, screws, and glass of a unit, and its dark screen.
fn add_unit(m: &mut Boxes, unit: Unit, pale: bool, screen: &mut MeshBuilder) {
    let (outer, window) = corners(unit);
    let [low, high] = window;
    let body = if pale { &mut m.pale } else { &mut m.black };
    frame(
        body,
        outer,
        rounded(low, high, 0.0022),
        unit.proud_m,
        0.0035,
    );
    let ([x, z], [hw, hh]) = middle(window);
    let back = FRONT_Y_M - 0.0012;
    screen.label_quad(Vec3::new(x, back, z), Vec3::X * hw, Vec3::Z * hh);
    let front = FRONT_Y_M - unit.proud_m;
    m.glass
        .label_quad(Vec3::new(x, front + 0.0015, z), Vec3::X * hw, Vec3::Z * hh);
    let [[x0, z0], [x1, z1]] = outer;
    for (k, (sx, sz)) in [(x0, z0), (x1, z0), (x0, z1), (x1, z1)]
        .into_iter()
        .enumerate()
    {
        let at = Vec3::new(
            sx + (x - sx).signum() * 0.0045,
            front,
            sz + (z - sz).signum() * 0.0045,
        );
        m.screws.screw(at, Vec3::NEG_Y, 0.0020, 0.8 * k as f32);
    }
}

/// Key `half` metres in size at `[BL, WL]` on a face `proud` metres off the board.
fn key(mesh: &mut MeshBuilder, [bl, wl]: [f32; 2], half: [f32; 2], proud: f32) {
    let [x, z] = board_xz(bl, wl);
    mesh.casting(
        Vec3::new(x, FRONT_Y_M - proud - 0.0012, z),
        Vec3::X * half[0],
        Vec3::Z * half[1],
        Vec3::NEG_Y * 0.0014,
        0.0010,
    );
}

/// Square pale case with a round opening, over the round instrument at `at`.
fn square_case(m: &mut Boxes, at: [f32; 2], half_in: f32, opening_m: f32) {
    let [x, z] = board_xz(at[0], at[1]);
    let h = half_in * INCH_M;
    let bore: Vec<Vec2> = (0..48_u8)
        .map(|i| {
            let (s, c) = (std::f32::consts::TAU * f32::from(i) / 48.0).sin_cos();
            Vec2::new(x + opening_m * s, z + opening_m * c)
        })
        .collect();
    let outer = [[x - h, z - h], [x + h, z + h]];
    frame(&mut m.pale, outer, bore, 0.0052, 0.0055);
}

/// Two narrow control heads under the upper display.
fn control_heads(m: &mut Boxes) {
    for (low, high, keys) in [
        ([-8.4_f32, 166.35_f32], [-5.0_f32, 167.65_f32], 3_u8),
        ([-7.9, 164.5], [-5.6, 165.75], 2),
    ] {
        let ([x0, z0], [x1, z1]) = (board_xz(low[0], low[1]), board_xz(high[0], high[1]));
        let c = Vec3::new(0.5 * (x0 + x1), FRONT_Y_M - 0.0035, 0.5 * (z0 + z1));
        m.black.casting(
            c,
            Vec3::X * (0.5 * (x1 - x0)),
            Vec3::Z * (0.5 * (z1 - z0)),
            Vec3::NEG_Y * 0.0035,
            0.0030,
        );
        let span = high[0] - low[0];
        let row = low[1] + 0.33;
        for i in 0..keys {
            let bl = low[0] + span * (f32::from(i) + 0.5) / f32::from(keys);
            key(&mut m.keys, [bl, row], [0.0052, 0.0028], 0.0070);
        }
        // Slot of the readout, in the case's own pale edging.
        m.pale.slab(
            c + Vec3::new(0.0, -0.0037, 0.0055),
            Vec3::X * (0.36 * (x1 - x0)),
            Vec3::Z * 0.0062,
            Vec3::Y * 0.0004,
        );
        m.black.slab(
            c + Vec3::new(0.0, -0.0042, 0.0055),
            Vec3::X * (0.33 * (x1 - x0)),
            Vec3::Z * 0.0050,
            Vec3::Y * 0.0004,
        );
    }
}

/// Builds every boxed unit, and the live picture of the lower display.
pub(super) fn prims(frame: DMat4) -> Vec<Wp3dMeshPrim> {
    let mut m = Boxes::default();
    let [mut red, mut dark, mut blue] = [(); 3].map(|()| MeshBuilder::new());
    add_unit(&mut m, UPPER, false, &mut red);
    add_unit(&mut m, LOWER, true, &mut dark);
    add_unit(&mut m, SMALL, false, &mut blue);
    for i in 0..4_u8 {
        let bl = -9.95 + 1.0 * f32::from(i);
        key(&mut m.keys, [bl, 169.3], [0.0058, 0.0030], UPPER.proud_m);
    }
    for i in 0..5_u8 {
        let step = f32::from(i);
        let down = [-16.68, 166.6 - 0.72 * step];
        key(&mut m.black, down, [0.0058, 0.0046], LOWER.proud_m);
        let along = [-15.4 + 1.02 * step, 162.9];
        key(&mut m.black, along, [0.0070, 0.0040], LOWER.proud_m);
    }
    square_case(&mut m, STANDBY_BL_WL_IN, 1.42, 0.0305);
    square_case(&mut m, CLIMB_BL_WL_IN, 1.72, 0.0412);
    control_heads(&mut m);

    // The radar picture is square; dark margins fill the rest of the wide screen.
    let ([x, z], [_, half]) = middle(corners(LOWER).1);
    let mut radar = MeshBuilder::new();
    let at = Vec3::new(x, FRONT_Y_M - 0.0026, z);
    radar.label_quad(at, Vec3::X * half, Vec3::Z * half);

    let mut cover = part(
        "/Wp3d/FlightDeck/InstrumentPanel/CentreCoverGlass",
        Wp3dPartRole::CabinGlass,
        Wp3dMaterial {
            opacity: 1.0 - (1.0 - COVER_GLASS.opacity).sqrt(),
            ..COVER_GLASS
        },
        frame,
        m.glass,
    );
    cover.double_sided = true;
    vec![
        panel_part("CentreCasesGrey", CASE_GREY, frame, m.pale),
        panel_part("CentreCasesBlack", BEZEL_BLACK, frame, m.black),
        panel_part("CentreKeys", KEY_GREY, frame, m.keys),
        panel_part("CentreScrews", CADMIUM, frame, m.screws),
        panel_part("UpperDisplayGlass", GLASS_RED, frame, red),
        panel_part("LowerDisplayMargins", DIAL_BLANK, frame, dark),
        panel_part("SmallDisplayGlass", GLASS_BLUE, frame, blue),
        part(
            "/Wp3d/FlightDeck/InstrumentPanel/weather_radar_ppi/empty",
            Wp3dPartRole::DisplaySurface,
            DIAL_BLANK,
            frame,
            radar,
        ),
        cover,
    ]
}
