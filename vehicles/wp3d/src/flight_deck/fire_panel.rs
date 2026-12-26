//! Engine fire panel under the centre arch of the glareshield: four stepped pull handles, their
//! unlit warning lenses, and the two extinguisher selectors, which are not mirror images. Outlines
//! and places were read off `cockpit_01` on the pitch of the handles, good to about 0.1 in; the
//! small lettering beside the selectors is not legible there and is drawn as marks.

use glam::Vec3;

use super::{
    BRUSHED_STEEL, COAMING_VINYL, GUARD_DULL, HAZARD_YELLOW, LENS_UNLIT, POINTER_WHITE, interior,
};
use crate::drawing::{INCH_M, station_to_m};
use crate::faceplate::{FACEPLATE_BLACK, Face, PanelKit};
use crate::mesh::{MeshBuilder, Wp3dMeshPrim, fair_curve};

/// Buttlines of the four fire handles, engine 1 to engine 4.
const HANDLE_BL_IN: [f32; 4] = [-6.05, -2.43, 1.19, 4.8];

/// Station of the handles' front faces.
const HANDLE_FS: f32 = 204.35;

/// Waterline of the handles' lower ends, and their length in inches.
const HANDLE_FOOT_WL: f32 = 175.5;
const HANDLE_LENGTH_IN: f32 = 3.6;

/// Outline of a handle: inches to starboard of its middle, and the share of its length above the
/// foot. The starboard edge steps in halfway down, the port edge runs straight.
const HANDLE_OUTLINE: [[f32; 2]; 7] = [
    [-0.40, 0.0],
    [0.22, 0.0],
    [0.33, 0.33],
    [0.58, 0.54],
    [0.62, 0.86],
    [0.60, 1.0],
    [-0.62, 1.0],
];

#[derive(Default)]
struct Sheets {
    yellow: MeshBuilder,
    black: MeshBuilder,
    white: MeshBuilder,
    lenses: MeshBuilder,
    guards: MeshBuilder,
    loops: MeshBuilder,
}

/// Builds the fire panel prims.
pub(super) fn prims() -> Vec<Wp3dMeshPrim> {
    let mut kit = PanelKit::default();
    let mut s = Sheets::default();
    let face = Face::new(station_to_m(203.7, 0.0, 176.95), Vec3::X, Vec3::Z);
    // The upper corners fall with the shoulders of the hood.
    let plate = [
        [14.8, -2.0],
        [14.8, -0.3],
        [12.7, 1.2],
        [10.0, 2.3],
        [-10.0, 2.3],
        [-12.7, 1.2],
        [-14.8, -0.3],
        [-14.8, -2.0],
    ];
    kit.plate_outline(face, &plate);
    for (i, bl) in HANDLE_BL_IN.into_iter().enumerate() {
        add_handle(&mut s, bl);
        add_numeral(&mut s.white, i, bl);
        for (dx, dz) in [
            (-1.15_f32, 0.95_f32),
            (1.15, 0.95),
            (-1.15, -0.55),
            (1.15, -0.55),
        ] {
            s.lenses.tube(
                face.at([bl + dx, dz]) + Vec3::NEG_Y * 0.002,
                face.at([bl + dx, dz]) + Vec3::NEG_Y * 0.005,
                0.0056,
                0.0046,
                14,
            );
        }
    }
    add_selector(&mut kit, &mut s, face, -10.4);
    add_selector(&mut kit, &mut s, face, 9.0);
    for bl in [-8.3_f32, 7.2, 13.3] {
        s.guards.casting(
            face.at([bl, -0.35]) + face.normal() * 0.008,
            Vec3::X * 0.0092,
            Vec3::Z * 0.0220,
            face.normal() * 0.007,
            0.002,
        );
    }
    for (bl, z) in [(11.6_f32, -0.9_f32), (11.6, -1.35), (-12.6, -0.9)] {
        kit.legend(face, [bl, z], 1.1);
    }
    let named = |leaf: &str, finish, mesh| interior(&format!("Glareshield/{leaf}"), finish, mesh);
    let mut out = vec![
        named("FireHandlesYellow", HAZARD_YELLOW, s.yellow),
        named("FireHandlesStripe", COAMING_VINYL, s.black),
        named("FireHandleNumerals", POINTER_WHITE, s.white),
        named("FireHandleLoops", BRUSHED_STEEL, s.loops),
        named("FireWarningLenses", LENS_UNLIT, s.lenses),
        named("FireGuards", GUARD_DULL, s.guards),
    ];
    out.extend(kit.into_prims("/Wp3d/FlightDeck/Glareshield/FirePanel", FACEPLATE_BLACK));
    out
}

/// Point on the front of the handle at `bl`: inches to starboard, and share of the length.
fn on_handle(bl: f32, x: f32, share: f32) -> Vec3 {
    station_to_m(HANDLE_FS, bl + x, HANDLE_FOOT_WL + HANDLE_LENGTH_IN * share)
}

/// One yellow handle with two slanted stripes and a black number tab, on its dark slot and inside
/// a wire loop round the lower end.
fn add_handle(s: &mut Sheets, bl: f32) {
    let outline = HANDLE_OUTLINE.map(|[x, share]| on_handle(bl, x, share));
    s.yellow.polygon(&outline, Vec3::NEG_Y);
    let depth = Vec3::Y * (0.5 * INCH_M);
    let middle = on_handle(bl, 0.0, 0.5);
    for (a, b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
        s.yellow
            .polygon(&[*a, *b, *b + depth, *a + depth], (*a + *b) * 0.5 - middle);
    }
    let lift = Vec3::NEG_Y * 0.0004;
    for [port, starboard, low] in [[-0.42_f32, 0.28_f32, 0.20_f32], [-0.47, 0.56, 0.52]] {
        s.black.polygon(
            &[
                on_handle(bl, port, low) + lift,
                on_handle(bl, starboard, low + 0.08) + lift,
                on_handle(bl, starboard, low + 0.17) + lift,
                on_handle(bl, port, low + 0.09) + lift,
            ],
            Vec3::NEG_Y,
        );
    }
    let tab = [
        [-0.30_f32, 0.76_f32],
        [0.30, 0.76],
        [0.30, 0.985],
        [-0.30, 0.985],
    ];
    s.black.polygon(
        &tab.map(|[x, share]| on_handle(bl, x, share) + lift),
        Vec3::NEG_Y,
    );
    // The slot behind, drawn a little larger than the handle and rounded below.
    let back = Vec3::Y * (0.55 * INCH_M);
    let round = |half: f32, foot: f32, top: f32| -> Vec<Vec3> {
        let turn = (0..=8_u8).map(|i| {
            let (sin, cos) = (std::f32::consts::PI * f32::from(i) / 8.0).sin_cos();
            [-half * cos - 0.05, foot - 0.16 * sin]
        });
        std::iter::once([-half - 0.05, top])
            .chain(turn)
            .chain(std::iter::once([half - 0.05, top]))
            .map(|[x, share]| on_handle(bl, x, share))
            .collect()
    };
    let slot: Vec<Vec3> = round(0.55, 0.05, 0.98).iter().map(|p| *p + back).collect();
    s.black.polygon(&slot, Vec3::NEG_Y);
    let wire: Vec<Vec3> = round(0.60, 0.02, 0.36)
        .iter()
        .map(|p| *p + depth * 0.5)
        .collect();
    s.loops.conduit(&fair_curve(&wire, 2), 0.0011, 8);
}

/// Strokes of the numerals 1 to 4 on a unit cell, as `(x0, y0, x1, y1)`.
fn numeral_strokes(index: usize) -> &'static [[f32; 4]] {
    match index {
        0 => &[[0.5, 0.0, 0.5, 1.0]],
        1 => &[
            [0.0, 1.0, 1.0, 1.0],
            [1.0, 1.0, 1.0, 0.5],
            [1.0, 0.5, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ],
        2 => &[
            [0.0, 1.0, 1.0, 1.0],
            [1.0, 1.0, 1.0, 0.0],
            [0.2, 0.5, 1.0, 0.5],
            [1.0, 0.0, 0.0, 0.0],
        ],
        _ => &[
            [0.0, 1.0, 0.0, 0.4],
            [0.0, 0.4, 1.0, 0.4],
            [0.8, 1.0, 0.8, 0.0],
        ],
    }
}

fn add_numeral(white: &mut MeshBuilder, index: usize, bl: f32) {
    let at =
        |x: f32, y: f32| on_handle(bl, -0.15 + 0.30 * x, 0.80 + 0.145 * y) + Vec3::NEG_Y * 0.0009;
    for &[x0, y0, x1, y1] in numeral_strokes(index) {
        let (a, b) = (at(x0, y0), at(x1, y1));
        let along = (b - a) * 0.5;
        let side = along.cross(Vec3::Y).normalize_or(Vec3::X);
        white.slab((a + b) * 0.5, along, side * 0.0012, Vec3::Y * 0.0003);
    }
}

/// Yellow extinguisher plate at buttline `bl` with thin slanted lines. Its lower port corner is
/// black behind the round selector and carries the lettering.
fn add_selector(kit: &mut PanelKit, s: &mut Sheets, face: Face, bl: f32) {
    let n = face.normal();
    let at = |x: f32, z: f32, out_m: f32| face.at([bl + x, z]) + n * out_m;
    s.yellow.slab(
        at(0.0, 0.1, 0.0032),
        Vec3::X * 0.0325,
        Vec3::Z * 0.0290,
        n * 0.0008,
    );
    s.black.polygon(
        &[
            at(-1.28, -1.04, 0.0043),
            at(0.10, -1.04, 0.0043),
            at(0.10, 0.45, 0.0043),
            at(-1.28, 0.45, 0.0043),
        ],
        n,
    );
    for (x0, x1) in [(-1.05_f32, 0.35_f32), (0.05, 1.27)] {
        let run = x1 - x0;
        s.black.polygon(
            &[
                at(x0, 1.23, 0.0043),
                at(x1, 1.23 - run * 1.25, 0.0043),
                at(x1, 1.33 - run * 1.25, 0.0043),
                at(x0 + 0.08, 1.23, 0.0043),
            ],
            n,
        );
    }
    s.black.fluted(at(0.18, -0.15, 0.0044), n, 0.0125, 0.014, 8);
    for (row, width) in [
        (0.20_f32, 0.8_f32),
        (-0.10, 0.7),
        (-0.40, 0.8),
        (-0.70, 0.9),
    ] {
        kit.legend(face, [bl - 0.80, row], width);
    }
    kit.legend(face, [bl - 0.55, -1.30], 1.5);
}
