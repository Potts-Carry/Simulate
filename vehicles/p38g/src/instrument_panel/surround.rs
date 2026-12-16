//! Rolled panel binding and fittings outside the dial cutouts.
//! Positions use the plate plane. Heights are estimated from parallax
//! between the sockets and the tops of the lights on 43-2285.

use glam::{DMat4, Vec3};

use super::{BOARD_HALF_M, Opening, cases::WARNING_LAMPS};
use crate::cockpit_reservation::p38g_cockpit_contract;
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, mat, part};

const N: Vec3 = Vec3::NEG_Y;
const X: Vec3 = Vec3::X;
const Z: Vec3 = Vec3::Z;

#[derive(Default)]
struct Finish {
    paint: MeshBuilder,
    black: MeshBuilder,
    nickel: MeshBuilder,
    white: MeshBuilder,
}

pub(super) fn hardware(frame: DMat4, openings: &[Opening]) -> Vec<P38MeshPrim> {
    let mut f = Finish::default();
    rolled_edge(&mut f.paint, openings);
    for lamp in WARNING_LAMPS {
        let [x, z] = lamp.centre;
        socket(&mut f, Vec3::new(x, -BOARD_HALF_M, z), lamp.stand_off);
    }
    for z in [0.0958, 0.0849] {
        f.white.slab(
            Vec3::new(-0.1238, -BOARD_HALF_M - 0.0004, z),
            X * 0.03745,
            Z * 0.00028,
            N * 0.00011,
        );
    }
    selector(&mut f);
    [
        ("Binding", mat([0.029, 0.029, 0.033], 0.28, 0.38), f.paint),
        ("Mounts", mat([0.011, 0.011, 0.012], 0.17, 0.39), f.black),
        ("Ferrules", mat([0.48, 0.456, 0.418], 0.84, 0.26), f.nickel),
        ("SelectorIndex", mat([0.61, 0.59, 0.51], 0., 0.47), f.white),
    ]
    .into_iter()
    .map(|(name, material, mesh)| {
        part(
            &format!("/P38g/CockpitInterior/InstrumentPanel/{name}"),
            P38PartRole::CabinInterior,
            material,
            frame,
            mesh,
        )
    })
    .collect()
}

// Narrow the half-round extrusion where the central scallop approaches
// the lower dual instrument. Its bore is less than a bead width away.
fn rolled_edge(mesh: &mut MeshBuilder, openings: &[Opening]) {
    let outline = p38g_cockpit_contract().main_instrument_panel_outline_m;
    let contour: Vec<_> = outline
        .iter()
        .map(|&[x, z]| Vec3::new(x, -BOARD_HALF_M, z))
        .collect();
    let sections: Vec<_> = contour
        .iter()
        .cycle()
        .take(contour.len() + 3)
        .copied()
        .collect();
    let mut rows = Vec::new();
    for triple in sections.windows(3) {
        let &[a, b, c] = triple else {
            continue;
        };
        let across = |dir: Vec3| dir.normalize_or(X).cross(N);
        let mid = (across(b - a) + across(c - b)).normalize_or(Z);
        let miter = mid / mid.dot(across(b - a)).max(0.69);
        let clearance = openings
            .iter()
            .map(|o| o.at(0.).distance(b) - o.hole_radius() - super::FLANGE_M)
            .fold(0.0075, f32::min)
            .clamp(0.00085, 0.0075);
        let profile = [
            (0.0, 0.),
            (0.025, 0.24),
            (0.11, 0.42),
            (0.28, 0.57),
            (0.5, 0.62),
            (0.72, 0.57),
            (0.89, 0.42),
            (0.97, 0.22),
            (1., 0.),
        ];
        rows.push(
            profile
                .into_iter()
                .map(|(u, d)| b + (miter * u + N * d) * clearance)
                .collect(),
        );
    }
    mesh.loft_open(&rows, Inside::Axis);
}

fn socket(f: &mut Finish, c: Vec3, d: f32) {
    let u = (X + Z).normalize();
    let v = (Z - X).normalize();
    f.black
        .casting(c + N * 0.001, u * 0.0122, v * 0.0122, N * 0.0011, 0.0031);
    for s in [-1., 1.] {
        let p = c + X * (s * 0.0121) + N * 0.002;
        f.nickel.screw(p, N, 0.0022, s * 0.78);
    }
    f.black.revolve(
        c,
        N,
        &[
            [0.002, 0.0113],
            [0.0031, 0.0113],
            [0.004, 0.0105],
            [0.004, 0.0097],
            [0.007, 0.0094],
            [0.008, 0.0088],
            [d - 0.00180, 0.0088],
            [d - 0.00030, 0.0071],
        ],
        36,
    );
    f.nickel.revolve(
        c,
        N,
        &[
            [d - 0.00280, 0.00883],
            [d - 0.00060, 0.00892],
            [d + 0.00050, 0.0085],
            [d + 0.00070, 0.00736],
            [d + 0.00030, 0.00685],
            [d - 0.00120, 0.00676],
        ],
        40,
    );
    for i in 0..24 {
        let (s, co) = (std::f32::consts::TAU * i as f32 / 24.).sin_cos();
        let at = c + (X * s + Z * co) * 0.00882;
        f.black
            .tube(at + N * 0.0084, at + N * (d - 0.00260), 0.00045, 0.00048, 6);
    }
}

// T.O. 01-75FB-1, instrument panel illustration, item 1.
fn selector(f: &mut Finish) {
    let [x, z] = super::SELECTOR_MM.map(|a| a as f32 * 0.001);
    let c = Vec3::new(x, -BOARD_HALF_M, z);
    f.black.tube(c, c + N * 0.0016, 0.0293, 0.029, 64);
    f.paint.revolve(
        c,
        N,
        &[
            [0.0004, 0.02965],
            [0.00155, 0.0296],
            [0.0019, 0.02917],
            [0.00182, 0.0284],
            [0.0016, 0.0283],
        ],
        64,
    );
    for sign in [-1., 1.] {
        f.nickel
            .screw(c + X * 0.0156 * sign + N * 0.00161, N, 0.00189, sign * 0.85);
        let index = c + Z * 0.01565 * sign + N * 0.00161;
        f.nickel
            .tube(index, index + N * 0.00148, 0.00263, 0.00255, 24);
        f.white.tube(
            index + N * 0.00148,
            index + N * 0.00163,
            0.00218,
            0.0021,
            24,
        );
        let radial = |a: f32| (X * (sign * a.sin()) + Z * a.cos()) * 0.02345;
        let line = (0..=20)
            .map(|i| c + radial(2.135 + i as f32 * 0.022) + N * 0.00194)
            .collect::<Vec<_>>();
        crate::cockpit_controls::sweep(&mut f.white, &line, 0.00085, N, 8);
        let tail = c + radial(2.152) + N * 0.00191;
        let tip = c + radial(1.98) + N * 0.00191;
        let side = N.cross(tip - tail).normalize() * 0.00185;
        f.white.polygon(&[tail + side, tip, tail - side], N);
    }
    handle(f, c);
}

fn handle(f: &mut Finish, c: Vec3) {
    // Z-4986 constrains the projection of the flat end relative to the
    // mount. The detached board shows the broader skirt behind the cap.
    f.paint
        .tube(c + N * 0.0016, c + N * 0.00368, 0.01276, 0.01218, 12);
    f.nickel.revolve(
        c,
        N,
        &[
            [0.0036, 0.0106],
            [0.004, 0.0118],
            [0.005, 0.01217],
            [0.0066, 0.01217],
            [0.0075, 0.0114],
            [0.008, 0.00935],
            [0.0082, 0.0086],
            [0.0086, 0.0085],
            [0.0094, 0.0101],
            [0.0103, 0.0104],
            [0.0166, 0.0104],
            [0.0175, 0.0101],
            [0.0184, 0.00938],
            [0.01875, 0.00868],
            [0.01875, 0.0076],
            [0.01849, 0.00745],
        ],
        64,
    );
    f.nickel
        .tube(c + N * 0.01748, c + N * 0.01852, 0.00762, 0.00746, 56);
    for i in 0..54 {
        let (s, k) = (std::f32::consts::TAU * i as f32 / 54.).sin_cos();
        let a = c + (X * s + Z * k) * 0.0104;
        f.nickel
            .tube(a + N * 0.0103, a + N * 0.01652, 0.00031, 0.00031, 7);
    }
}
