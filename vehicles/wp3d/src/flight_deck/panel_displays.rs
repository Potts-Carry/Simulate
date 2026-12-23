//! The pilots' square electronic compass and attitude displays (`cockpit_01`, `cockpit_02`):
//! a black frame with cut lower corners, a pale worn edge round the glass, and the picture
//! set back behind it.

use glam::{DMat4, Quat, Vec2, Vec3};

use super::panel::panel_part;
use super::panel_bezels::FRONT_Y_M;
use super::{BEZEL_BLACK, COVER_GLASS, DECK_GREY, DIAL_BLANK};
use crate::drawing::INCH_M;
use crate::mesh::{MeshBuilder, Wp3dMaterial, Wp3dMeshPrim, Wp3dPartRole, part, plate};

/// Half the side of the frame, from the 5 in between the displays' outer edges.
const FRAME_HALF_M: f32 = 2.5 * INCH_M;
/// Half the side of the window.
pub(super) const WINDOW_HALF_M: f32 = 2.1 * INCH_M;
/// How far the frame stands proud of the board.
const PROUD_M: f32 = 0.0045;

/// One square display on the board.
#[derive(Clone, Copy, Debug)]
pub(super) struct ElectronicDisplay {
    /// Path of its picture, which ends in the layout slot and the instrument.
    pub(super) path: &'static str,
    /// Panel-local `[right_m, up_m]` centre.
    pub(super) centre: [f32; 2],
    /// Depth of the picture behind the back of the board, metres.
    pub(super) depth_m: f32,
}

/// A square of half side `half` with its lower corners cut by `low` and its upper by `high`,
/// clockwise from the top left as the crew sees it.
fn cut_square([x, z]: [f32; 2], half: f32, low: f32, high: f32) -> Vec<Vec2> {
    [
        [-half, half - high],
        [high - half, half],
        [half - high, half],
        [half, half - high],
        [half, low - half],
        [half - low, -half],
        [low - half, -half],
        [-half, low - half],
    ]
    .map(|[u, v]| Vec2::new(x + u, z + v))
    .to_vec()
}

fn ring(mesh: &mut MeshBuilder, outer: &[Vec2], inner: Vec<Vec2>, back: f32, front: f32) {
    let outline: Vec<[f32; 2]> = outer.iter().map(|p| p.to_array()).collect();
    let sheet = plate::pierced_sheet(&outline, 0.5 * (back - front), [inner]);
    mesh.join(sheet.placed(Vec3::Y * (0.5 * (back + front)), Quat::IDENTITY));
}

/// The frames, sleeves, knobs and glass of `displays`, and a picture for each.
pub(super) fn prims(frame: DMat4, displays: &[ElectronicDisplay]) -> Vec<Wp3dMeshPrim> {
    let mut black = MeshBuilder::new();
    let mut worn = MeshBuilder::new();
    let mut glass = MeshBuilder::new();
    let mut out = Vec::with_capacity(displays.len() + 3);
    for d in displays {
        let [x, z] = d.centre;
        let window = |grow: f32| cut_square(d.centre, WINDOW_HALF_M + grow, 0.0090, 0.0032);
        let case = cut_square(d.centre, FRAME_HALF_M, 0.0125, 0.0015);
        let front = FRONT_Y_M - PROUD_M;
        ring(&mut black, &case, window(0.0016), FRONT_Y_M, front);
        ring(
            &mut worn,
            &window(0.0016),
            window(0.0),
            FRONT_Y_M,
            front + 0.0006,
        );
        add_sleeve(&mut black, d);
        for side in [-1.0_f32, 1.0] {
            let at = Vec3::new(x + side * 1.45 * INCH_M, front, z - 2.31 * INCH_M);
            black.fluted(at, Vec3::NEG_Y, 0.0042, 0.0075, 10);
            for up in [-1.0_f32, 1.0] {
                let lug = Vec3::new(x + side * 2.33 * INCH_M, front, z + up * 1.9 * INCH_M);
                worn.screw(lug, Vec3::NEG_Y, 0.0021, 0.7 * side + up);
            }
        }
        let half = Vec3::X * WINDOW_HALF_M;
        glass.label_quad(
            Vec3::new(x, FRONT_Y_M - 0.0015, z),
            half,
            Vec3::Z * WINDOW_HALF_M,
        );
        let mut picture = MeshBuilder::new();
        picture.label_quad(Vec3::new(x, d.depth_m, z), half, Vec3::Z * WINDOW_HALF_M);
        out.push(part(
            d.path,
            Wp3dPartRole::DisplaySurface,
            DIAL_BLANK,
            frame,
            picture,
        ));
    }
    out.push(panel_part("DisplayFrames", BEZEL_BLACK, frame, black));
    out.push(panel_part("DisplayEdges", DECK_GREY, frame, worn));
    let mut cover = part(
        "/Wp3d/FlightDeck/InstrumentPanel/DisplayCoverGlass",
        Wp3dPartRole::CabinGlass,
        Wp3dMaterial {
            opacity: 1.0 - (1.0 - COVER_GLASS.opacity).sqrt(),
            ..COVER_GLASS
        },
        frame,
        glass,
    );
    cover.double_sided = true;
    out.push(cover);
    out
}

/// Four walls from the board back to the picture.
fn add_sleeve(mesh: &mut MeshBuilder, d: &ElectronicDisplay) {
    let [x, z] = d.centre;
    let (near, far) = (WINDOW_HALF_M, WINDOW_HALF_M + 0.0008);
    let (front, back) = (FRONT_Y_M, d.depth_m + 0.0004);
    for side in [-1.0_f32, 1.0] {
        let (a, b) = (side * near, side * far);
        mesh.cuboid(
            Vec3::new(x + a.min(b), front, z - far),
            Vec3::new(x + a.max(b), back, z + far),
        );
        mesh.cuboid(
            Vec3::new(x - far, front, z + a.min(b)),
            Vec3::new(x + far, back, z + a.max(b)),
        );
    }
}
