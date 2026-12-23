//! Engine oil gauges of the starboard overhead wing: five rows of four small round dials behind
//! a staggered group of larger pale-rimmed ones, as `cockpit_01` shows them.
//!
//! The photograph shows round gauges but no legible scale. The order of the rows follows the
//! coloured arcs of the screen that later took their place (`cockpit_02`); which quantity each
//! row reads, and the hands' settings, are assumed. The hands do not move.

use std::f32::consts::TAU;

use glam::Vec2;

use super::{COVER_GLASS, DECK_GREY, DIAL_BLANK, interior};
use crate::drawing::INCH_M;
use crate::faceplate::{FACEPLATE_BLACK, Face, PanelKit};
use crate::mesh::{MeshBuilder, Wp3dMaterial, Wp3dMeshPrim, Wp3dPartRole, fixed};

/// Pack drawing with all twenty faces: four engines across, five quantities down.
const DRAWING: &str = "overhead_engine_gauges";
/// Pitch of the dials `[across, aft]`, inches.
const PITCH_IN: [f32; 2] = [2.90, 2.75];
/// Middle of the foremost inboard dial, inches from the middle of the wing panel.
const FIRST_IN: [f32; 2] = [-4.35, -4.35];
/// Radius of a dial's case, inches.
const CASE_IN: f32 = 1.16;
/// Radius of a dial's printed face, inches.
const FACE_IN: f32 = 0.99;
/// Radius of one face in the drawing, which spans two units.
const FACE_IN_DRAWING: f32 = 0.195;
/// Hand angles by row from the foremost, clockwise from the top, degrees: oil temperature,
/// power section pressure, gearbox pressure, cooler flaps, and oil quantity.
const HANDS_DEG: [f32; 5] = [203.0, 211.0, 236.0, 150.0, 263.0];

/// Builds the gauges on the starboard wing `f`.
pub(super) fn prims(f: Face) -> Vec<Wp3dMeshPrim> {
    let mut kit = PanelKit::default();
    let mut faces = MeshBuilder::new();
    let mut glass = MeshBuilder::new();
    let mut rims = MeshBuilder::new();
    let n = f.normal();
    for (row, hand) in (0_u8..).zip(HANDS_DEG) {
        for engine in 0..4_u8 {
            let (across, aft) = (f32::from(engine), f32::from(row));
            let [x, y] = FIRST_IN;
            let xy = [x + PITCH_IN[0] * across, y + PITCH_IN[1] * aft];
            // No two engines run quite alike.
            let spread = 5.0 * (across * 2.3 + aft * 1.1).sin();
            kit.gauge_case(f, xy, CASE_IN);
            kit.hand(f, xy, FACE_IN, (hand + spread).to_radians());
            let middle = Vec2::new(-0.75 + 0.5 * across, 0.8 - 0.4 * aft);
            print_face(&mut faces, f, xy, middle);
            let c = f.on_plate(xy);
            glass.tube(c + n * 0.0036, c + n * 0.0040, 0.0262, 0.0262, 28);
        }
    }
    // Larger gauges ahead of the rows, with small selectors between them.
    for (xy, r) in [
        ([-3.5_f32, -7.5_f32], 1.30_f32),
        ([0.45, -7.8], 1.30),
        ([4.05, -7.45], 1.30),
        ([-2.9, -10.2], 1.05),
    ] {
        pale_rim(&mut rims, f, xy, r);
        kit.meter(f, xy, 0.86 * r, -1.1 + 0.3 * xy[0]);
    }
    for xy in [
        [-1.55_f32, -8.4_f32],
        [2.25, -8.5],
        [0.2, -10.3],
        [4.6, -10.3],
    ] {
        kit.knob(f, xy, 0.24);
    }
    let mut cover = fixed(
        "/Wp3d/FlightDeck/InstrumentPanel/OverheadCoverGlass",
        Wp3dPartRole::CabinGlass,
        Wp3dMaterial {
            opacity: 1.0 - (1.0 - COVER_GLASS.opacity).sqrt(),
            ..COVER_GLASS
        },
        glass,
    );
    cover.double_sided = true;
    let mut out = vec![
        cover,
        interior("Overhead/GaugeRims", DECK_GREY, rims),
        fixed(
            &format!("/Wp3d/FlightDeck/Overhead/{DRAWING}/print"),
            Wp3dPartRole::DisplaySurface,
            DIAL_BLANK,
            faces,
        ),
    ];
    out.extend(kit.into_prims("/Wp3d/FlightDeck/Overhead/Gauges", FACEPLATE_BLACK));
    out
}

/// Round face at `xy` showing the drawing about `middle`, in the drawing's own units.
fn print_face(mesh: &mut MeshBuilder, f: Face, xy: [f32; 2], middle: Vec2) {
    const SIDES: u32 = 32;
    let n = f.normal();
    let centre = f.on_plate(xy) + n * 0.0014;
    let uv = |p: Vec2| (p + Vec2::ONE) * 0.5;
    let hub = mesh.push_vertex(centre, n, uv(middle));
    let rim: Vec<u32> = (0..SIDES)
        .map(|i| {
            let (sin, cos) = (TAU * i as f32 / SIDES as f32).sin_cos();
            let at = centre + (f.right_axis() * sin + f.up_axis() * cos) * (FACE_IN * INCH_M);
            let print = middle + Vec2::new(sin, -cos) * FACE_IN_DRAWING;
            mesh.push_vertex(at, n, uv(print))
        })
        .collect();
    for (&a, &b) in rim.iter().zip(rim.iter().cycle().skip(1)) {
        mesh.push_oriented([hub, a, b], n);
    }
}

/// Pale raised rim of radius `r` inches round a larger gauge.
fn pale_rim(mesh: &mut MeshBuilder, f: Face, xy: [f32; 2], r: f32) {
    let radius = r * INCH_M;
    mesh.revolve(
        f.on_plate(xy),
        f.normal(),
        &[
            [0.0, radius],
            [0.0050, radius],
            [0.0064, 0.97 * radius],
            [0.0064, 0.91 * radius],
            [0.0046, 0.86 * radius],
            [0.0, 0.86 * radius],
        ],
        36,
    );
}
