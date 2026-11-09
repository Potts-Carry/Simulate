//! The panel board: a slab whose pilot-side face is cut with round instrument
//! holes. Each hole sits in a square tile meshed from the square's edge in to
//! the circle; the board around the tiles is the grid of rectangles their edges
//! cut it into, so the face needs no general polygon triangulation.

use std::f32::consts::TAU;

use glam::Vec3;

use crate::mesh::MeshBuilder;

/// Margin from a hole to the edge of its tile.
const TILE_MARGIN_M: f32 = 0.002;
const HOLE_SEGMENTS: usize = 48;

/// A board `[half width, half height]` and `half_thickness` deep about the
/// panel-local origin, its `-Y` face cut with `holes` (`([right, up], radius)`).
/// Tiles must not overlap; the pack's layout keeps them apart.
pub(super) fn board_with_holes(
    [half_w, half_h]: [f32; 2],
    half_thickness: f32,
    holes: &[([f32; 2], f32)],
) -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let front = -half_thickness;
    let tiles: Vec<[f32; 4]> = holes
        .iter()
        .map(|&([x, z], r)| {
            let t = r + TILE_MARGIN_M;
            [x - t, x + t, z - t, z + t]
        })
        .collect();
    let mut xs = vec![-half_w, half_w];
    let mut zs = vec![-half_h, half_h];
    for [x0, x1, z0, z1] in &tiles {
        xs.extend([x0, x1].map(|v| v.clamp(-half_w, half_w)));
        zs.extend([z0, z1].map(|v| v.clamp(-half_h, half_h)));
    }
    for axis in [&mut xs, &mut zs] {
        axis.sort_by(f32::total_cmp);
        axis.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    }
    for xw in xs.windows(2) {
        for zw in zs.windows(2) {
            let (&[x0, x1], &[z0, z1]) = (xw, zw) else {
                continue;
            };
            let (cx, cz) = (0.5 * (x0 + x1), 0.5 * (z0 + z1));
            let in_tile = tiles
                .iter()
                .any(|[a, b, c, d]| cx > *a && cx < *b && cz > *c && cz < *d);
            if !in_tile {
                mesh.polygon(
                    &[
                        Vec3::new(x0, front, z0),
                        Vec3::new(x1, front, z0),
                        Vec3::new(x1, front, z1),
                        Vec3::new(x0, front, z1),
                    ],
                    Vec3::NEG_Y,
                );
            }
        }
    }
    for &(centre, r) in holes {
        holed_tile(&mut mesh, centre, r, front);
    }
    back_and_edges(&mut mesh, half_w, half_h, half_thickness);
    mesh
}

/// The square around one hole, as quads from each square-edge point in to the
/// circle point on the same ray.
fn holed_tile(mesh: &mut MeshBuilder, [x, z]: [f32; 2], r: f32, front: f32) {
    let t = r + TILE_MARGIN_M;
    let centre = Vec3::new(x, front, z);
    let ray = |i: usize| {
        let a = TAU * i as f32 / HOLE_SEGMENTS as f32;
        Vec3::new(a.sin(), 0.0, a.cos())
    };
    for i in 0..HOLE_SEGMENTS {
        let (d0, d1) = (ray(i), ray(i + 1));
        let to_square = |d: Vec3| d * (t / d.x.abs().max(d.z.abs()));
        mesh.polygon(
            &[
                centre + d0 * r,
                centre + to_square(d0),
                centre + to_square(d1),
                centre + d1 * r,
            ],
            Vec3::NEG_Y,
        );
    }
}

fn back_and_edges(mesh: &mut MeshBuilder, half_w: f32, half_h: f32, half_t: f32) {
    let p = |x: f32, y: f32, z: f32| Vec3::new(x * half_w, y * half_t, z * half_h);
    mesh.polygon(
        &[
            p(-1.0, 1.0, -1.0),
            p(1.0, 1.0, -1.0),
            p(1.0, 1.0, 1.0),
            p(-1.0, 1.0, 1.0),
        ],
        Vec3::Y,
    );
    for (a, b, out) in [
        ((-1.0, -1.0), (1.0, -1.0), Vec3::NEG_Z),
        ((1.0, -1.0), (1.0, 1.0), Vec3::X),
        ((1.0, 1.0), (-1.0, 1.0), Vec3::Z),
        ((-1.0, 1.0), (-1.0, -1.0), Vec3::NEG_X),
    ] {
        mesh.polygon(
            &[
                p(a.0, -1.0, a.1),
                p(b.0, -1.0, b.1),
                p(b.0, 1.0, b.1),
                p(a.0, 1.0, a.1),
            ],
            out,
        );
    }
}
