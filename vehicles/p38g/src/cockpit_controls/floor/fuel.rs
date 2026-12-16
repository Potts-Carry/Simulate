//! Port shelf in T.O. 01-75FB-1 figs. 9 and 10. The lamp and the
//! oxygen indicator locate the two discs. Their spacing, the height
//! over the seat runners and the concealed returns are estimates.
//! Both pointers show the exposure in fig. 9.

mod boost;
mod dial;

use super::{
    CADMIUM, ENAMEL_BLACK, GRIP_WORN, MeshBuilder, P38MeshPrim, P38PartRole, Vec3, X, Y, Z, fixed,
    mat,
};
use crate::cockpit_placards::P38Placard;
use crate::mesh::{Inside, P38Material};
use std::f32::consts::FRAC_PI_2;

const TOP: f32 = -0.1164;
const SEAT_EDGE: f32 = -0.2425;
const OUTER: f32 = -0.3916;
const FINISH: P38Material = mat([0.201, 0.225, 0.159], 0.18, 0.466);
pub(crate) const BLACK: P38Material = mat([0.014, 0.013, 0.013], 0.16, 0.38);
const PIVOTS: [Vec3; 2] = [
    Vec3::new(-0.28675, 0.10165, TOP),
    Vec3::new(-0.28675, 0.223, TOP),
];

#[derive(Default)]
struct Shelf {
    paint: MeshBuilder,
    plate: MeshBuilder,
    scale: MeshBuilder,
    cast: MeshBuilder,
    collars: MeshBuilder,
    heads: MeshBuilder,
    controls: MeshBuilder,
    conduit: MeshBuilder,
    underside: MeshBuilder,
}

pub(super) fn selectors() -> Vec<P38MeshPrim> {
    let mut shelf = Shelf::default();
    tray(&mut shelf);
    dial::valves(&mut shelf);
    boost::box_and_conduit(&mut shelf);
    [
        ("", FINISH, shelf.paint),
        ("/Plates", BLACK, shelf.plate),
        (
            "/Scales",
            mat([0.655, 0.64, 0.595], 0.13, 0.428),
            shelf.scale,
        ),
        (
            "/Pointers",
            mat([0.475, 0.436, 0.352], 0.63, 0.322),
            shelf.cast,
        ),
        ("/Collars", CADMIUM, shelf.collars),
        (
            "/Fasteners",
            mat([0.422, 0.397, 0.332], 0.8, 0.317),
            shelf.heads,
        ),
        ("/Boost", GRIP_WORN, shelf.controls),
        (
            "/Hoses",
            mat([0.196, 0.17, 0.124], 0.45, 0.486),
            shelf.conduit,
        ),
        ("/Returns", ENAMEL_BLACK, shelf.underside),
    ]
    .into_iter()
    .map(|(suffix, material, mesh)| {
        fixed(
            &format!("/P38g/CockpitInterior/FuelSelectors{suffix}"),
            P38PartRole::CabinInterior,
            material,
            mesh,
        )
    })
    .collect()
}

fn return_edge(s: &mut Shelf) {
    let a = Vec3::new((OUTER + SEAT_EDGE) * 0.5, 0.0525, TOP);
    let w = (SEAT_EDGE - OUTER) * 0.5;
    let corners = [(1., 1.), (-1., 1.), (-1., -1.), (1., -1.)];
    let rows = [
        (18.5, 2.9),
        (18.1, 1.8),
        (17.25, 1.2),
        (2.9, 1.2),
        (2.3, 0.9),
        (2., 0.24),
        (1.6, 0.),
        (0.75, 0.),
        (0.27, 0.2),
        (0., 0.78),
    ]
    .map(|(depth, inset)| {
        let r = 0.0178 - inset * 0.001;
        let mut row = Vec::with_capacity(36);
        for (i, (sx, sy)) in corners.into_iter().enumerate() {
            let o =
                a - Z * (depth * 0.001) + X * (sx * (w - 0.0178)) + Y * (sy * (0.2425 - 0.0178));
            for j in 0..=8 {
                let (sn, cs) = ((i as f32 + j as f32 / 8.) * FRAC_PI_2).sin_cos();
                row.push(o + (X * cs + Y * sn) * r);
            }
        }
        row
    });
    s.paint.loft(&rows, true, Inside::Axis);
}

fn tray(s: &mut Shelf) {
    return_edge(s);
    for y in [0.135, 0.263] {
        let mount = Vec3::new(OUTER - 0.0004, y, TOP - 0.011);
        s.paint.casting(
            mount + X * 0.0008,
            Y * 0.012,
            Z * 0.0058,
            X * 0.0008,
            0.0025,
        );
    }
    for y in [-0.175, 0.277] {
        for x in [-0.378, -0.263] {
            s.heads.screw(Vec3::new(x, y, TOP), Z, 0.00255, y * 8. + x);
        }
    }
    // Outline of the notice is resolved, individual lines are illegible.
    let card = Vec3::new(-0.2837, -0.0148, TOP);
    s.plate.casting(
        card + Z * 0.00035,
        X * 0.0315,
        Y * 0.055,
        Z * 0.00035,
        0.0034,
    );
    for i in [-1., 1.] {
        for j in [-1., 1.] {
            s.heads.screw(
                card + Y * i * 0.051 + X * j * 0.0275 + Z * 0.0007,
                Z,
                0.00205,
                i - j * 0.65,
            );
        }
    }
}

pub(crate) fn legends(labels: &mut Vec<P38Placard>) {
    dial::legends(labels);
}
