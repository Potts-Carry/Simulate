//! Bound cover between the instrument board and the windscreen.
//! The wing negatives constrain the rolled aft edge through stereo. The
//! crown is almost parallel to the epipolar lines, so the support below
//! the glazing and smoothness constrain its depth. Thickness, fasteners
//! and the forward blend are estimates. The hood is a separate assembly
//! since the top of the board is exposed in Z-4986.

mod drape;
mod eyelets;
mod skirt;

use glam::Vec3;

use crate::gondola::gondola_half_width_at;
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fair_curve, fixed, mat};

// Radial height on each side is constrained by the binding in the
// opposing view. Keep the small port/starboard differences in drape.
const LIP_MM: [[f32; 3]; 27] = [
    [-390., 332., 312.],
    [-389., 344., 353.],
    [-379., 368., 402.],
    [-360., 392., 442.],
    [-335., 412., 471.],
    [-307., 429., 500.],
    [-272., 448., 537.],
    [-237., 465., 570.],
    [-203., 477., 602.],
    [-179., 483., 619.],
    [-155., 489., 631.],
    [-130., 491., 637.],
    [-90., 483., 644.],
    [0., 477., 646.],
    [89., 483., 641.],
    [129., 491., 634.],
    [154., 489., 629.],
    [181., 483., 621.],
    [208., 477., 609.],
    [244., 465., 577.],
    [278., 448., 542.],
    [314., 429., 505.],
    [341., 412., 474.],
    [364., 392., 443.],
    [379., 368., 402.],
    [389., 344., 353.],
    [390., 332., 312.],
];

fn return_path() -> Vec<Vec3> {
    fair_curve(&LIP_MM.map(|p| Vec3::from(p) * 0.001), 5)
}

fn flange() -> Vec<Vec3> {
    let frame = crate::instrument_panel::panel_frame().as_mat4();
    let board = crate::cockpit_reservation::p38g_cockpit_contract();
    board
        .main_instrument_panel_outline_m
        .iter()
        .filter(|p| p[1] >= -0.064)
        .map(|&[x, h]| {
            let offset = Vec3::new(x, 0., h).normalize_or(Vec3::Z) * 0.003;
            frame.transform_point3(Vec3::new(x, -0.006, h) + offset)
        })
        .collect()
}

fn sample(pts: &[Vec3], t: f32) -> Vec3 {
    let scale: f32 = pts
        .windows(2)
        .filter_map(|p| match p {
            &[a, b] => Some(a.distance(b)),
            _ => None,
        })
        .sum();
    let mut target = t * scale;
    for pair in pts.windows(2) {
        if let &[a, b] = pair {
            let span = a.distance(b);
            if target <= span {
                return a.lerp(b, target / span.max(0.000001));
            }
            target -= span;
        }
    }
    pts.last().copied().unwrap_or_default()
}

fn rad(p: Vec3) -> Vec3 {
    Vec3::new(p.x, 0., p.z - 0.306).normalize_or(Vec3::Z)
}

fn between(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    let p = a.lerp(b, t);
    let mut q = p + rad(p) * (0.017 * t * (1. - t));
    let x = (gondola_half_width_at(q.y, q.z) - 0.008).max(0.);
    // The return is relieved over the outer governor and flap stops.
    // Preserve the stereo lip and the flange, widening only the side wall.
    let low = ((0.424 - q.z) / 0.094).clamp(0., 1.);
    let fade = (t * 13.).min(1.).min((1. - t) * 4.);
    q.x += q.x.signum() * 0.030 * low * fade;
    q.x = q.x.clamp(-x, x);
    crate::canopy_frames::under_bead(super::demister::relief(q))
}

fn sheet(
    mesh: &mut MeshBuilder,
    hem: &mut MeshBuilder,
    seam: &mut MeshBuilder,
    metal: &mut MeshBuilder,
    lip: &[Vec3],
    board: &[Vec3],
) {
    let edges = [skirt::path(false), skirt::path(true)];
    let row = |t| {
        let mut row: Vec<_> = lip
            .iter()
            .enumerate()
            .map(|(i, &a)| {
                let u = i as f32 / lip.len().saturating_sub(1) as f32;
                between(a, sample(board, u), t)
            })
            .collect();
        skirt::adjust(&mut row, &edges, t);
        row
    };
    let mut skin: Vec<_> = (0..=128).map(|i| row(i as f32 / 128.)).collect();
    drape::fair(&mut skin);
    drape::folds(&mut skin);
    eyelets::tension(&mut skin);
    mesh.loft_open(&skin, Inside::Point(Vec3::new(0., 0.62, 0.29)));
    skirt::binding(hem, seam, &skin);
    eyelets::set(metal, hem, seam, &skin);
}

fn attachments(backing: &mut MeshBuilder, rolled: &mut MeshBuilder, lip: &[Vec3]) {
    rolled.conduit(lip, 0.0034, 16);
    let fold: Vec<_> = lip
        .iter()
        .map(|&p| p + Vec3::Y * 0.005 - rad(p) * 0.001)
        .collect();
    backing.conduit(&fold, 0.00115, 10);
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut cover = MeshBuilder::new();
    let mut folded = MeshBuilder::new();
    let mut metal = MeshBuilder::new();
    let lip = return_path();
    let board = flange();
    let mut trim = MeshBuilder::new();
    let mut seam = MeshBuilder::new();
    sheet(&mut cover, &mut trim, &mut seam, &mut metal, &lip, &board);
    attachments(&mut seam, &mut folded, &lip);
    [
        ("Sheet", mat([0.058, 0.060, 0.049], 0.025, 0.72), cover),
        ("Binding", mat([0.605, 0.584, 0.511], 0.06, 0.52), trim),
        ("Seam", mat([0.021, 0.021, 0.016], 0.02, 0.81), seam),
        ("Hem", mat([0.53, 0.51, 0.46], 0.22, 0.42), folded),
        ("SnapHeads", mat([0.56, 0.55, 0.52], 0.77, 0.23), metal),
    ]
    .into_iter()
    .map(|(name, material, mesh)| {
        let mut prim = fixed(
            &format!("/P38g/CockpitInterior/InstrumentHood/{name}"),
            P38PartRole::CabinInterior,
            material,
            mesh,
        );
        prim.double_sided = true;
        prim
    })
    .collect()
}
