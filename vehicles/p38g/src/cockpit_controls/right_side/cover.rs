//! Flap control plate below the quadrant. Use the edge, screw line
//! and lower seam in Z-4972 and T.O. 01-75FB-1, fig. 8. The chamfers,
//! lettering and two-link crank follow the closer view in the H/J/L
//! Pilot's Flight Operating Instructions, fig. 6. Details of the return
//! and shaft depths are inferred.
//! <https://stephentaylorhistorian.com/wp-content/uploads/2020/04/lockheed-p-38-lightning-pilot-flight-operation.pdf#page=7>

use super::{MeshBuilder, Vec3, X};
use crate::cockpit_placards::P38Placard;

const RIGHT: Vec3 = Vec3::new(0., -0.994522, 0.104528);
const UP: Vec3 = Vec3::new(0., 0.104528, 0.994522);
const TOE: Vec3 = Vec3::new(0.350, 0.556, 0.086);

// Millimetres from the lower forward corner, depth towards the pilot.
fn at(u: f32, v: f32, d: f32) -> Vec3 {
    TOE + (RIGHT * u + UP * v - X * d) * 0.001
}

fn sheet(mesh: &mut MeshBuilder, outline: &[(f32, f32)], back: f32, face: f32) {
    let rows = [back, face].map(|d| outline.iter().map(|&(u, v)| at(u, v, d)).collect());
    mesh.folded_channel(&rows);
}

pub(super) fn build(
    body: &mut MeshBuilder,
    cover: &mut MeshBuilder,
    trim: &mut MeshBuilder,
    dark: &mut MeshBuilder,
) {
    let outline = [
        (0., 1.2),
        (1.2, 0.),
        (112., 0.),
        (114.3, 2.3),
        (114.3, 164.),
        (112., 169.),
        (98., 181.),
        (93., 183.),
        (22., 183.),
        (17., 181.),
        (2., 170.),
        (0., 166.),
    ];
    sheet(cover, &outline, -0.8, 0.);
    sheet(body, &outline, -6., -0.8);
    let rail = [
        (0., 166.),
        (2., 170.),
        (17., 181.),
        (22., 183.),
        (93., 183.),
        (98., 181.),
        (112., 169.),
        (114.3, 164.),
    ];
    let rim = rail.map(|(u, v)| {
        vec![
            at(u, v, -1.),
            at(u, v, -16.5),
            at(u, v - 2.4, -16.5),
            at(u, v - 2.4, -1.),
        ]
    });
    dark.loft(&rim, true, crate::mesh::Inside::Axis);
    for u in [25., 58., 91.] {
        trim.screw(at(u, 183., -10.), UP, 0.0026, u);
    }
    nameplate(dark, trim);
    crank(cover, trim);
    for (u, v) in [
        (12., 106.),
        (20., 106.),
        (106., 142.),
        (106., 133.),
        (107., 110.),
        (97., 111.),
        (106., 102.),
        (26., 51.),
        (103., 17.),
    ] {
        let origin = at(u, v, 0.);
        cover.revolve(
            origin,
            -X,
            &[
                [-0.0001, 0.],
                [-0.0001, 0.0029],
                [0.0006, 0.0029],
                [0.00125, 0.00225],
                [0.0015, 0.00145],
                [0.0016, 0.],
            ],
            16,
        );
    }
    trim.screw(at(57., 6., 0.), -X, 0.00396, 0.34);
}

fn nameplate(dark: &mut MeshBuilder, trim: &mut MeshBuilder) {
    let rim = [
        (5., 160.),
        (22., 148.),
        (96., 148.),
        (111., 160.),
        (111., 165.),
        (95., 176.),
        (19., 176.),
        (5., 165.),
    ];
    sheet(dark, &rim, 0., 1.45);
    for side in [18., 98.] {
        trim.screw(at(side, 162., 1.45), -X, 0.00322, side);
    }
}

fn crank(cover: &mut MeshBuilder, trim: &mut MeshBuilder) {
    let hinge = at(58., 131., 0.);
    trim.revolve(
        hinge,
        -X,
        &[
            [0., 0.],
            [0., 0.0081],
            [0.0013, 0.0081],
            [0.0024, 0.0076],
            [0.0037, 0.0075],
            [0.0037, 0.],
        ],
        24,
    );
    let a = at(58., 131., 5.);
    let b = at(42., 87., 5.);
    link(cover, a, b, 0.00715);
    trim.screw(a - X * 0.0019, -X, 0.00575, 0.418);
    let c = at(42., 87., 12.);
    let d = at(73., 50., 12.);
    link(cover, c, d, 0.00565);
    trim.screw(d - X * 0.0019, -X, 0.00435, 0.24);
    cover.revolve(
        b,
        -X,
        &[
            [-0.001, 0.],
            [-0.001, 0.0099],
            [0.003, 0.012],
            [0.006, 0.012],
            [0.0095, 0.0108],
            [0.0107, 0.008],
            [0.0113, 0.004],
            [0.0113, 0.],
        ],
        36,
    );
}

fn link(panel: &mut MeshBuilder, a: Vec3, b: Vec3, r: f32) {
    let along = (b - a).normalize();
    let across = along.cross(X);
    panel.casting(
        (a + b) * 0.5,
        along * ((b - a).length() * 0.5 + r),
        across * r,
        X * 0.002,
        r,
    );
}

pub(crate) fn legends(plates: &mut Vec<P38Placard>) {
    let mut add = |name, text, u, v, w: f32, h: f32, degrees: f32| {
        let (s, c) = degrees.to_radians().sin_cos();
        plates.push(P38Placard {
            name,
            text,
            centre_m: at(u, v, 1.68).to_array(),
            right_m: ((RIGHT * c + UP * s) * (w * 0.001)).to_array(),
            up_m: ((UP * c - RIGHT * s) * (h * 0.001)).to_array(),
        });
    };
    add("FlapControlGate", "FLAP CONTROL", 58., 153.5, 31., 3.35, 0.);
    add("FlapUp", "UP", 15.5, 169.2, 3.5, 1.84, 44.);
    add("FlapClosed", "CLOSED", 56.2, 171.8, 11.1, 2.6, 0.);
    add("FlapMan", "MANEU", 82.3, 168.1, 7.65, 1.9, 48.);
    add("FlapDown", "DOWN", 98.4, 170.3, 6.7, 1.9, -35.);
}
