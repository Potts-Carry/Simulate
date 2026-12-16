//! Sheet-metal return between the instrument board and the windscreen.
//! The wing negatives constrain the rolled aft edge through stereo. The
//! crown is almost parallel to the epipolar lines, so the support below
//! the glazing and smoothness constrain its depth. Thickness, fasteners
//! and the forward blend are estimates. The hood is a separate assembly
//! since the top of the board is exposed in Z-4986.

use glam::Vec3;

use crate::gondola::gondola_half_width_at;
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fair_curve, fixed, mat};

const LIP_MM: [[f32; 3]; 14] = [
    [0., 477., 648.],
    [90., 483., 645.],
    [130., 491., 637.],
    [155., 489., 631.],
    [180., 483., 620.],
    [207., 477., 608.],
    [241., 465., 574.],
    [275., 448., 540.],
    [311., 429., 503.],
    [340., 412., 474.],
    [363., 392., 443.],
    [379., 368., 402.],
    [389., 344., 353.],
    [390., 332., 312.],
];

fn return_path() -> Vec<Vec3> {
    let half = LIP_MM.map(|p| Vec3::from(p) * 0.001);
    let left = half.iter().skip(1).rev().map(|p| Vec3::new(-p.x, p.y, p.z));
    fair_curve(&left.chain(half.iter().copied()).collect::<Vec<_>>(), 5)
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

fn sheet(mesh: &mut MeshBuilder, lip: &[Vec3], board: &[Vec3]) {
    let row = |t| {
        lip.iter()
            .enumerate()
            .map(|(i, &a)| {
                let u = i as f32 / lip.len().saturating_sub(1) as f32;
                between(a, sample(board, u), t)
            })
            .collect::<Vec<_>>()
    };
    let skin: Vec<_> = (0..=32).map(|i| row(i as f32 / 32.)).collect();
    mesh.loft_open(&skin, Inside::Point(Vec3::new(0., 0.62, 0.29)));
    for side in [-1., 1.] {
        let foot = side * Vec3::X;
        let edge: Vec<_> = skin
            .iter()
            .filter_map(|row| if side < 0. { row.first() } else { row.last() })
            .map(|&p| p - foot * 0.003)
            .collect();
        let bottom = edge.iter().map(|&p| p - Vec3::Z * 0.012).collect();
        mesh.loft_open(&[edge, bottom], Inside::Point(Vec3::new(0., 0.6, 0.3)));
    }
}

fn attachments(metal: &mut MeshBuilder, rolled: &mut MeshBuilder, lip: &[Vec3], flange: &[Vec3]) {
    rolled.conduit(lip, 0.0034, 16);
    let fold: Vec<_> = lip
        .iter()
        .map(|&p| p + Vec3::Y * 0.005 - rad(p) * 0.001)
        .collect();
    metal.conduit(&fold, 0.00115, 10);
    for side in [-1., 1.] {
        for t in [0.169, 0.239, 0.309, 0.379, 0.45, 0.485] {
            let u = 0.5 + side * t;
            let a = sample(lip, u);
            let b = sample(flange, u);
            let p = between(a, b, 0.043);
            let n = -rad(p);
            metal.tube(p, p + n * 0.0015, 0.0065, 0.0058, 20);
            metal.screw(p + n * 0.0015, n, 0.0042, side * 89. * t);
        }
    }
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut cover = MeshBuilder::new();
    let mut folded = MeshBuilder::new();
    let mut metal = MeshBuilder::new();
    let lip = return_path();
    let board = flange();
    sheet(&mut cover, &lip, &board);
    attachments(&mut metal, &mut folded, &lip, &board);
    [
        ("Sheet", mat([0.037, 0.041, 0.035], 0.16, 0.63), cover),
        ("Hem", mat([0.34, 0.33, 0.27], 0.39, 0.39), folded),
        ("SnapHeads", mat([0.32, 0.31, 0.28], 0.84, 0.32), metal),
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
