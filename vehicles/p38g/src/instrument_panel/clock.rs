//! The knob projects to (1516,608) on the oblique 43-2285 board.
//! The A-11 clock at <https://aeroantique.com/products/aircraft-clock-8-day-type-a-11-an-5743-tia-for-parts-or-repair>
//! supplies the stem, recessed end and worn brass edge. Depth and
//! pitch of the diamond cut are inferred.

use super::Opening;
use crate::mesh::MeshBuilder;
use glam::Vec3;

const N: Vec3 = Vec3::NEG_Y;
const MM: f32 = 0.001;

pub(super) fn winder(
    brass: &mut MeshBuilder,
    grip: &mut MeshBuilder,
    black: &mut MeshBuilder,
    o: &Opening,
) {
    let p = o.at(0.) + MM * Vec3::new(-15.13, 0., -21.47);
    let lathe = |m: &mut MeshBuilder, path: &[[f32; 2]]| {
        let section = path.iter().map(|q| q.map(|v| v * MM)).collect::<Vec<_>>();
        m.revolve(p, N, &section, 48);
    };
    lathe(
        black,
        &[
            [3.91, 0.],
            [3.91, 3.52],
            [4.32, 3.84],
            [4.8, 3.84],
            [5.54, 3.21],
            [5.7, 2.56],
            [5.7, 0.],
        ],
    );
    lathe(
        grip,
        &[
            [5.58, 0.],
            [5.58, 2.51],
            [6.36, 2.33],
            [6.65, 1.87],
            [9.33, 1.87],
            [9.53, 2.82],
            [10., 2.91],
            [10., 0.],
        ],
    );
    lathe(
        brass,
        &[
            [9.87, 0.],
            [9.87, 3.31],
            [10.33, 4.94],
            [10.72, 5.41],
            [11.31, 5.41],
            [11.31, 0.],
        ],
    );
    super::fittings::knurl(grip, p + N * 0.01105, 5.38, 0.48, 36, 6);
    lathe(
        brass,
        &[
            [16.59, 5.29],
            [16.8, 5.48],
            [17.47, 5.48],
            [18.11, 5.17],
            [18.28, 4.61],
            [18.1, 4.25],
            [17.55, 4.19],
            [16.59, 4.19],
            [16.59, 5.29],
        ],
    );
    lathe(
        black,
        &[
            [16.77, 0.],
            [16.77, 4.28],
            [17.7, 4.27],
            [17.96, 3.92],
            [17.96, 0.],
        ],
    );
}
