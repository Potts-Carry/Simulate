//! Bound cover between the instrument board and the windscreen.
//! The wing negatives constrain the rolled aft edge through stereo. The
//! crown is almost parallel to the epipolar lines, so the support below
//! the glazing and smoothness constrain its depth. Thickness, fasteners
//! and the forward blend are estimates. The hood is a separate assembly
//! since the top of the board is exposed in Z-4986.

mod canvas;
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
    [-388.1, 345.9, 351.7],
    [-377.4, 370.3, 399.6],
    [-358.7, 391.6, 439.9],
    [-334.2, 407.2, 469.5],
    [-305.8, 418.4, 498.],
    [-269.7, 429.5, 533.7],
    [-234., 440.1, 566.6],
    [-199.7, 449., 599.1],
    [-176.3, 455., 618.7],
    [-153., 462.1, 633.3],
    [-128.8, 469.3, 641.2],
    [-89.6, 467., 648.2],
    [0., 462.7, 649.1],
    [88.8, 469., 645.6],
    [128.5, 472.9, 638.2],
    [153.3, 466.5, 633.5],
    [179.9, 458.8, 624.3],
    [205.9, 453.5, 608.4],
    [242., 445., 574.8],
    [276.9, 433.1, 540.4],
    [313.4, 419.4, 503.6],
    [340.7, 406.3, 472.9],
    [364.1, 388.4, 442.4],
    [380.3, 363.9, 403.1],
    [390.1, 341.1, 354.2],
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
            // The lower cords turn outside the board. At the shoulders
            // the windscreen channel instead pinches the cloth over
            // the raised lip. Draw it just aft of the roll there.
            let foot = ((-h - 0.022) / 0.034).clamp(0., 1.);
            let width = 0.003 + foot * 0.005;
            let offset = Vec3::new(x, 0., h).normalize_or(Vec3::Z) * width;
            let shoulder = ((0.070 - (x.abs() - 0.25).abs()) / 0.034).clamp(0., 1.);
            let depth = crate::instrument_panel::FRONT_Y_M - 0.0038 * shoulder;
            frame.transform_point3(Vec3::new(x, depth, h) + offset)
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
) -> Vec<Vec3> {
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
    canvas::cover(mesh, &skin);
    let port = skirt::binding(hem, seam, &skin);
    eyelets::set(metal, hem, seam, &skin);
    port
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
    let port = sheet(&mut cover, &mut trim, &mut seam, &mut metal, &lip, &board);
    attachments(&mut seam, &mut folded, &lip);
    [
        ("Sheet", mat([0.026, 0.026, 0.022], 0.05, 0.79), cover),
        // Matte unbleached cotton twill / ecru binding tape edging the glare-shield
        // canvas: keeps Z-4986's pale contrast without reading as glossy white PVC.
        ("Binding", mat([0.40, 0.37, 0.30], 0.0, 0.86), trim),
        ("Seam", mat([0.021, 0.021, 0.016], 0.02, 0.81), seam),
        ("Hem", mat([0.36, 0.33, 0.27], 0.0, 0.84), folded),
        ("SnapHeads", mat([0.56, 0.55, 0.52], 0.77, 0.23), metal),
    ]
    .into_iter()
    .map(|(name, material, mesh)| {
        fixed(
            &format!("/P38g/CockpitInterior/InstrumentHood/{name}"),
            P38PartRole::CabinInterior,
            material,
            mesh,
        )
    })
    .chain([super::sidewalls::port_liner::upper_fold(&port)])
    .collect()
}
