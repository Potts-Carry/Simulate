//! Rolled panel binding and fittings outside the dial cutouts.
//! Positions use the plate plane. Heights are estimated from parallax
//! between the sockets and the tops of the lights on 43-2285.

use glam::{DMat4, Vec3};

use super::{FRONT_Y_M, Opening, cases::WARNING_LAMPS};
use crate::mesh::{Inside, MeshBuilder, P38Material, P38MeshPrim, P38PartRole, mat, part};

pub(crate) const RING_FINISH: P38Material = mat([0.011, 0.011, 0.012], 0.17, 0.39);
pub(crate) const PLATE_FINISH: P38Material = mat([0.027, 0.027, 0.029], 0.11, 0.405);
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
    super::binding::bind(&mut f.paint, openings);
    for lamp in WARNING_LAMPS {
        let [x, z] = lamp.centre;
        socket(&mut f, Vec3::new(x, FRONT_Y_M, z), lamp.stand_off);
    }
    for z in [0.0958, 0.0849] {
        f.white.slab(
            Vec3::new(-0.1238, FRONT_Y_M - 0.0004, z),
            X * 0.03745,
            Z * 0.00028,
            N * 0.00011,
        );
    }
    tank_plates(&mut f);
    selector(&mut f);
    [
        ("Binding", PLATE_FINISH, f.paint),
        ("Mounts", RING_FINISH, f.black),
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

// A fastener at each end of the FRONT and REAR plates is visible
// on the detached board. The thickness is inferred.
pub(crate) const TANK_PLATES: [(&str, &str, f64, f64); 2] = [
    ("FrontFuel", "FRONT", -99.2, 175.),
    ("RearFuel", "REAR", -37.5, 182.),
];

fn tank_plates(f: &mut Finish) {
    for (_, _, x, z) in TANK_PLATES {
        let base = Vec3::new(x as f32 * 0.001, FRONT_Y_M, z as f32 * 0.001);
        f.paint.casting(
            base + N * 0.0003,
            X * 0.0185,
            Z * 0.0053,
            N * 0.0003,
            0.0013,
        );
        for sign in [-1., 1.] {
            let at = base + X * (sign * 0.01585) + N * 0.0006;
            f.nickel.revolve(
                at,
                N,
                &[
                    [0., 0.],
                    [0., 0.0011],
                    [0.00029, 0.0011],
                    [0.00057, 0.00087],
                    [0.00075, 0.],
                ],
                12,
            );
        }
    }
}

fn socket(f: &mut Finish, c: Vec3, d: f32) {
    let u = (X + Z).normalize();
    let v = (Z - X).normalize();
    f.black
        .casting(c + N * 0.0011, u * 0.0122, v * 0.0122, N * 0.0011, 0.0031);
    for s in [-1., 1.] {
        let p = c + X * (s * 0.0121) + N * 0.0022;
        f.nickel.screw(p, N, 0.0022, s * 0.78);
    }
    let tip = d * 1000.;
    fluted(
        &mut f.black,
        c,
        24,
        &[
            [2.2, 11.3, 0.],
            [3.1, 11.3, 0.],
            [4., 10.5, 0.],
            [4., 9.7, 0.],
            [7., 9.4, 0.],
            [8., 8.8, 0.],
            [8.45, 8.64, 0.64],
            [tip - 3.2, 8.64, 0.64],
            [tip - 2.8, 8.8, 0.],
            [tip - 2.55, 8.43, 0.],
            [tip - 2.55, 7.76, 0.],
            [tip - 2.925, 7.43, 0.],
        ],
    );
    f.nickel.revolve(
        c,
        N,
        &[
            [d - 0.00280, 0.00883],
            [d - 0.00060, 0.00892],
            [d + 0.00050, 0.0085],
            [d + 0.00070, 0.00736],
            [d + 0.00030, 0.00688],
            [d - 0.00120, 0.00692],
            [d - 0.00255, 0.00713],
            [d - 0.00255, 0.00845],
            [d - 0.00280, 0.00883],
        ],
        40,
    );
}

// T.O. 01-75FB-1, instrument panel illustration, item 1.
fn selector(f: &mut Finish) {
    let [x, z] = super::SELECTOR_MM.map(|a| a as f32 * 0.001);
    let c = Vec3::new(x, FRONT_Y_M, z);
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
            [0.0016, 0.029],
            [0.0004, 0.02929],
            [0.0004, 0.02965],
        ],
        64,
    );
    for sign in [-1., 1.] {
        f.nickel
            .screw(c + X * 0.0156 * sign + N * 0.0016, N, 0.00189, sign * 0.85);
        let index = c + Z * 0.01565 * sign + N * 0.0016;
        f.nickel
            .tube(index, index + N * 0.00148, 0.00263, 0.00255, 24);
        f.white.tube(
            index + N * 0.00148,
            index + N * 0.00174,
            0.00218,
            0.0021,
            24,
        );
        arrow(&mut f.white, c, sign);
    }
    handle(f, c);
}

// The two arrows are enamel on the same flat ring as the markings.
fn arrow(mesh: &mut MeshBuilder, c: Vec3, side: f32) {
    let row = |angle: f32, half: f32| {
        let (s, k) = angle.sin_cos();
        let across = X * (side * s) + Z * k;
        let a = c + across * (0.02345 - half);
        let b = c + across * (0.02345 + half);
        vec![
            a + N * 0.0016,
            a + N * 0.00186,
            b + N * 0.00186,
            b + N * 0.0016,
        ]
    };
    let mut rows = vec![row(1.98, 0.00024), row(2.15, 0.00185)];
    rows.extend((0..=12).map(|i| row(2.158 + i as f32 * 0.035, 0.00085)));
    mesh.loft(&rows, true, Inside::Axis);
}

fn handle(f: &mut Finish, c: Vec3) {
    // Z-4986 constrains the projection of the flat end relative to the
    // mount. The detached board shows the broader skirt behind the cap.
    f.paint
        .tube(c + N * 0.0016, c + N * 0.00368, 0.01276, 0.01218, 12);
    fluted(
        &mut f.nickel,
        c,
        54,
        &[
            [3.68, 10.6, 0.],
            [4., 11.8, 0.],
            [5., 12.17, 0.],
            [6.6, 12.17, 0.],
            [7.5, 11.4, 0.],
            [8., 9.35, 0.],
            [8.2, 8.6, 0.],
            [8.6, 8.5, 0.],
            [9.4, 10.1, 0.],
            [10.3, 10.4, 0.],
            [10.8, 10.15, 0.58],
            [16.15, 10.15, 0.58],
            [16.6, 10.4, 0.],
            [17.5, 10.1, 0.],
            [18.4, 9.38, 0.],
            [18.75, 8.68, 0.],
            [18.75, 7.6, 0.],
            [18.49, 7.45, 0.],
            [18.49, 6.55, 0.],
        ],
    );
}

// The flutes share a wall with the shoulders. Separate cylindrical
// ribs would leave open ends or bury the cut under a second skin.
// Each row gives axial position, root radius and tooth height, mm.
fn fluted(mesh: &mut MeshBuilder, c: Vec3, teeth: u32, profile: &[[f32; 3]]) {
    let slices = teeth * 2;
    let rows = profile
        .iter()
        .map(|&[d, r, tooth]| {
            (0..slices)
                .map(|i| {
                    let (s, k) = (std::f32::consts::TAU * i as f32 / slices as f32).sin_cos();
                    let radius = if i % 2 == 0 { r } else { r + tooth };
                    c + 0.001 * (N * d + (X * k + Z * s) * radius)
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    mesh.loft(&rows, false, Inside::Winding);
    for (row, sign) in [(rows.first(), -1.), (rows.last(), 1.)] {
        if let Some(rim) = row
            && let Some(p) = rim.first()
        {
            mesh.cast_face(rim, c + N * (*p - c).dot(N), N * sign);
        }
    }
}
