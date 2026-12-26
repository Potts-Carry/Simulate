//! Loose grey vinyl hung under the flight deck's roof (`cockpit_03`, N42RF 2006): pulled into
//! folds by sewn buttons, bound where its sheets meet, and held up by press studs, with the
//! port escape window left clear.
//!
//! The buttons, studs, and bindings are placed by eye from that one photograph, whose camera is
//! not solved: good to about 3 in. The depth of the folds is judged from their shading.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};

use super::shell::{POST_DEPTH_M, POST_HALF_THICK_M, lining, post_inward};
use super::{BRUSHED_STEEL, CONSOLE_SLATE, DECK_GREY, HEADLINER_VINYL, interior};
use crate::cabin_contract::{COCKPIT_AFT_BULKHEAD_FS_IN, SIDE_WINDOW_SILL_WL_IN};
use crate::drawing::INCH_M;
use crate::fuselage::{fuselage_theta_for_wl, windshield_pillar_ends};
use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim};
use crate::stations::PORT_CABIN_WINDOWS;
use crate::upholstery::{Opening, QuiltSpan, quilt};

/// Nominal radius used to measure round the headliner arch, inches.
const LINING_RADIUS_IN: f32 = 64.0;
/// Forward edge of the sheet, behind the overhead panel, and the edges of the full arch, inches.
const FRONT_FS_IN: f32 = 232.0;
const ARCH_FS_IN: f32 = 241.5;
/// Seam between the front sheet, which falls to the overhead panel, and the one behind it.
const SEAM_FS_IN: f32 = 258.0;
/// Side of the squares the sheet behind that seam is quilted in, inches (`cockpit_09`, a NOAA
/// WP-3D in 2009; judged against the crew beside it).
const QUILT_IN: f32 = 12.0;
/// Half-width of the front sheet between the eyebrow windows, inches round the arch.
const FRONT_HALF_IN: f32 = 27.5;

/// Buttons sewn through the front sheet `(FS, inches round the arch)`: a cross over the
/// flight engineer's seat, and one well out on each side.
const BUTTONS_IN: [Vec2; 7] = [
    Vec2::new(249.0, 0.0),
    Vec2::new(244.5, -4.2),
    Vec2::new(244.5, 4.2),
    Vec2::new(245.8, 0.6),
    Vec2::new(240.0, 0.2),
    Vec2::new(247.5, -27.0),
    Vec2::new(247.0, 26.0),
];

/// Builds the headliner, its bindings, and its studs.
pub(super) fn prims() -> Vec<Wp3dMeshPrim> {
    let mut liner = MeshBuilder::new();
    let mut trim = MeshBuilder::new();
    let mut binding = MeshBuilder::new();
    let mut studs = MeshBuilder::new();
    build_sheets(&mut liner, &mut trim);
    build_bindings(&mut binding, &mut studs);
    for row in 1..=2_i8 {
        for column in -4..=4_i8 {
            let at = Vec2::new(
                SEAM_FS_IN + QUILT_IN * f32::from(row),
                QUILT_IN * f32::from(column),
            );
            let (p, n) = surface(at);
            studs.tube(p, p + n * 0.0045, 0.0075, 0.0060, 12);
        }
    }
    for button in BUTTONS_IN {
        let (p, n) = surface(button);
        binding.ellipsoid(p + n * 0.002, Vec3::splat(0.0085), 12, 6);
    }
    [
        ("Shell/HeadlinerUpholstery", HEADLINER_VINYL, liner),
        ("Shell/WindowTrim", CONSOLE_SLATE, trim),
        ("Shell/HeadlinerBinding", DECK_GREY, binding),
        ("Shell/HeadlinerStuds", BRUSHED_STEEL, studs),
    ]
    .into_iter()
    .map(|(name, material, mesh)| {
        let mut prim = interior(name, material, mesh);
        prim.double_sided = true;
        prim
    })
    .collect()
}

/// How far the front sheet hangs below the frames before it is creased, inches.
fn arch_sag_in(fs: f32, arch_in: f32) -> f32 {
    let along = ((SEAM_FS_IN - fs) / 26.0).clamp(0.0, 1.0);
    let across = 1.0 - (arch_in / 62.0).powi(2).min(1.0);
    (5.6 * along * along + 1.6 * (along * PI).sin()) * across
}

/// One crease: a soft-shouldered ridge, sharper than a sine.
fn crease(phase: f32) -> f32 {
    let ridge = 1.0 - (0.5 * phase).sin().abs();
    ridge * ridge
}

/// Depth of the creases at `p`, inches, outward of the smooth sheet where negative.
fn folds_in(p: Vec2) -> f32 {
    let (fs, v) = (p.x, p.y);
    let front = ((SEAM_FS_IN + 1.0 - fs) / 4.0).clamp(0.0, 1.0);
    // The sheet is drawn tight along its bound edges.
    let slack = ((fs - FRONT_FS_IN) / 4.0).clamp(0.0, 1.0) * front;
    let mut depth = 0.0;
    for (k, button) in (0_u8..).zip(BUTTONS_IN) {
        let away = p - button;
        let r = away.length();
        let turn = away.y.atan2(away.x);
        let seed = f32::from(k) * 1.7;
        let rays = crease(5.0 * turn + seed) + 0.6 * crease(8.0 * turn - 2.0 * seed);
        let near = (r / 2.5).min(1.0);
        depth += 0.85 * rays * near * (-r / 7.0).exp() - 1.05 * (-(r / 1.9).powi(2)).exp();
    }
    // Long folds fall from the seam to the overhead panel, uneven in width and lean.
    let lean = v + 0.16 * (SEAM_FS_IN - fs) * (v * 0.07).sin() + 1.3 * (fs * 0.31).sin();
    let long = crease(lean * 0.61 + 1.1 * (v * 0.13).sin()) + 0.5 * crease(lean * 1.27 + 0.8);
    let outboard = 0.25 + 0.75 * (v.abs() / 24.0).min(1.0);
    // Behind the seam the sheet is sewn to its backing in squares, a stud at every crossing.
    let cell = |x: f32| (PI * x / QUILT_IN).sin().abs().sqrt();
    let quilted = 0.55 * cell(fs - SEAM_FS_IN) * cell(v) - 0.25;
    let taut = 0.16 * (v * 0.24 + 0.05 * fs).sin() + 0.12 * (fs * 0.33 + v * 0.05).sin();
    (depth + 1.05 * long * outboard) * slack + (taut + quilted) * (1.0 - front)
}

/// Surface of the headliner at `(fs, inches round the arch)`: point and inward normal.
fn surface(p: Vec2) -> (Vec3, Vec3) {
    let (at, inward) = lining(p.x, p.y / LINING_RADIUS_IN);
    let hang = arch_sag_in(p.x, p.y) + folds_in(p).max(-1.6);
    (at + inward * (hang * INCH_M), inward)
}

fn build_sheets(liner: &mut MeshBuilder, trim: &mut MeshBuilder) {
    let openings: Vec<Opening> = PORT_CABIN_WINDOWS
        .iter()
        .filter(|w| w.fs_in < COCKPIT_AFT_BULKHEAD_FS_IN)
        .map(|w| Opening {
            centre: Vec2::new(
                w.fs_in,
                LINING_RADIUS_IN * fuselage_theta_for_wl(w.fs_in, w.wl_in, -1.0),
            ),
            half: Vec2::new(0.5 * w.width_in + 0.6, 0.5 * w.height_in + 0.8),
            oval: true,
        })
        .collect();
    let edge = arch_edge_in();
    let mut hang = |from: Vec2, to: Vec2, step: f32, holes: &[Opening]| {
        let span = QuiltSpan {
            from,
            to,
            step,
            pitch_m: 0.34,
            relief: 0.0,
        };
        quilt(liner, span, holes, surface);
    };
    // Between the eyebrow windows, then the full arch aft of the side windows.
    let front = Vec2::new(FRONT_FS_IN, -FRONT_HALF_IN);
    hang(front, Vec2::new(ARCH_FS_IN, FRONT_HALF_IN), 0.55, &[]);
    let arch = Vec2::new(ARCH_FS_IN, -edge);
    hang(arch, Vec2::new(SEAM_FS_IN, edge), 0.65, &openings);
    let aft = Vec2::new(SEAM_FS_IN, -edge);
    hang(aft, Vec2::new(295.0, edge), 1.3, &openings);
    for hole in openings {
        let rim: Vec<Vec3> = (0..=40_u32)
            .map(|i| {
                let (s, c) = (TAU * i as f32 / 40.0).sin_cos();
                let (p, n) = surface(hole.centre + Vec2::new(c, s) * hole.half);
                p + n * 0.004
            })
            .collect();
        trim.conduit(&rim, 0.011, 10);
    }
    for side in [-1.0_f32, 1.0] {
        trim.conduit(&arch_moulding(side), 0.013, 10);
    }
}

/// Bound strips `half` inches either side of the line from `a` to `b`, studded every `pitch`.
fn bind(strip: &mut MeshBuilder, studs: &mut MeshBuilder, [a, b]: [Vec2; 2], half: f32) {
    const STUD_PITCH_IN: f32 = 6.5;
    let length = a.distance(b);
    let across = (b - a).perp().normalize_or(Vec2::Y);
    let steps = (length / 0.8).ceil().clamp(1.0, 400.0) as u32;
    let raised = |p: Vec2, lift: f32| {
        let (at, n) = surface(p);
        at + n * lift
    };
    let rows: Vec<Vec<Vec3>> = (0..=steps)
        .map(|i| {
            let p = a.lerp(b, i as f32 / steps as f32);
            [
                (-1.0_f32, 0.0_f32),
                (-0.8, 0.0045),
                (0.8, 0.0045),
                (1.0, 0.0),
            ]
            .map(|(s, lift)| raised(p + across * (s * half), lift))
            .to_vec()
        })
        .collect();
    strip.loft_open(&rows, Inside::ReverseWinding);
    let count = (length / STUD_PITCH_IN).floor().max(1.0) as u32;
    for i in 0..count {
        let p = a.lerp(b, (i as f32 + 0.5) / count as f32);
        let (at, n) = surface(p);
        studs.tube(at + n * 0.003, at + n * 0.0075, 0.0070, 0.0056, 12);
    }
}

/// Bindings along the seam, down the front sheet's two sides, and across the sheet behind.
fn build_bindings(strip: &mut MeshBuilder, studs: &mut MeshBuilder) {
    let edge = arch_edge_in() - 3.0;
    let line = |fs: f32, v0: f32, v1: f32| [Vec2::new(fs, v0), Vec2::new(fs, v1)];
    // The port half stops short of the escape window.
    bind(strip, studs, line(SEAM_FS_IN, -34.0, 34.0), 0.75);
    bind(strip, studs, line(SEAM_FS_IN, 34.0, edge), 0.75);
    bind(strip, studs, line(FRONT_FS_IN + 1.6, -26.5, 26.5), 0.55);
    for side in [-1.0_f32, 1.0] {
        let along = [
            Vec2::new(SEAM_FS_IN, side * 34.0),
            Vec2::new(294.0, side * 30.0),
        ];
        bind(strip, studs, along, 0.65);
    }
}

/// Lower edge of the headliner round the arch, inches: it hides behind the sidewall pads.
fn arch_edge_in() -> f32 {
    LINING_RADIUS_IN * fuselage_theta_for_wl(262.0, SIDE_WINDOW_SILL_WL_IN - 5.0, 1.0)
}

/// Edge moulding of the headliner down the aft post of one side window, proud of its face.
fn arch_moulding(side: f32) -> Vec<Vec3> {
    let ends = windshield_pillar_ends();
    let post = if side < 0.0 {
        ends.first()
    } else {
        ends.last()
    };
    let face = post.map(|&(sill, header)| {
        let mid = (sill + header) * 0.5;
        let depth = post_inward(mid) * (POST_DEPTH_M + POST_HALF_THICK_M);
        // The post leans in with the hull, and so does its face.
        let along = (header - sill).normalize_or(Vec3::Z);
        let n = depth.reject_from_normalized(along).normalize_or(Vec3::X);
        (mid + depth, n)
    });
    (0..=24_u32)
        .map(|i| {
            let v = FRONT_HALF_IN + (arch_edge_in() - FRONT_HALF_IN) * i as f32 / 24.0;
            let (p, n) = surface(Vec2::new(ARCH_FS_IN, side * v));
            let p = p + n * 0.006;
            face.map_or(p, |(at, n)| p + n * (0.004 - (p - at).dot(n)).max(0.0))
        })
        .collect()
}
