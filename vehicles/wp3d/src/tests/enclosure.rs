//! Looks in every direction from each seat and along the cabin aisle, and checks that the lining
//! hides the outer skin and leaves no opening to the sky.

use std::collections::BTreeMap;

use glam::{DVec3, Vec3};

use super::super::wp3d_mesh_prims;
use crate::mesh::{Wp3dMeshPrim, Wp3dPartRole};

use super::{station_to_m, x_to_bl, y_to_fs, z_to_wl};

/// Rays across one face of the cube of directions.
const FACE: usize = 96;
/// Cube faces: forward, right, and up axes.
const FACES: [[Vec3; 3]; 6] = [
    [Vec3::Y, Vec3::X, Vec3::Z],
    [Vec3::NEG_Y, Vec3::NEG_X, Vec3::Z],
    [Vec3::X, Vec3::NEG_Y, Vec3::Z],
    [Vec3::NEG_X, Vec3::Y, Vec3::Z],
    [Vec3::Z, Vec3::X, Vec3::NEG_Y],
    [Vec3::NEG_Z, Vec3::X, Vec3::Y],
];

struct Triangle {
    corners: [Vec3; 3],
    prim: usize,
    /// Drawn from its front only, so that from behind one looks straight through it.
    one_sided: bool,
}

/// Nearest surface along a ray: its distance and prim.
type Nearest = (f32, Option<usize>);
/// For each ray the nearest surface drawn, and the nearest one that shows only its undrawn back.
type View = Vec<[Nearest; 2]>;

fn ray([forward, right, up]: [Vec3; 3], column: usize, row: usize) -> Vec3 {
    let at = |i: usize| (i as f32 + 0.5) / FACE as f32 * 2.0 - 1.0;
    forward + right * at(column) + up * at(row)
}

/// Distance along `dir` from the origin to the triangle, if it is hit.
fn hit(dir: Vec3, [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let (e1, e2) = (b - a, c - a);
    let p = dir.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-14 {
        return None;
    }
    let u = -a.dot(p) / det;
    let q = (-a).cross(e1);
    let v = dir.dot(q) / det;
    let t = e2.dot(q) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 1e-3).then_some(t)
}

/// Rays of one face that the triangle might cover, as column and row ranges.
fn covered(corners: [Vec3; 3], [forward, right, up]: [Vec3; 3]) -> Option<[usize; 4]> {
    let depths = corners.map(|c| c.dot(forward));
    if depths.iter().all(|&d| d <= 1e-3) {
        return None;
    }
    if depths.iter().any(|&d| d <= 1e-3) {
        return Some([0, FACE, 0, FACE]);
    }
    let range = |axis: Vec3| {
        let ratios = corners.map(|c| c.dot(axis) / c.dot(forward));
        let low = ratios.iter().copied().fold(f32::INFINITY, f32::min);
        let high = ratios.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let cell = |v: f32| (v + 1.0) * 0.5 * FACE as f32 - 0.5;
        let (first, last) = (cell(low).ceil().max(0.0), cell(high).floor());
        (first <= last && first < FACE as f32)
            .then(|| (first as usize, (last as usize + 1).min(FACE)))
    };
    let ((c0, c1), (r0, r1)) = (range(right)?, range(up)?);
    Some([c0, c1, r0, r1])
}

fn look_around(eye: Vec3, triangles: &[Triangle]) -> View {
    let mut view: View = vec![[(f32::INFINITY, None); 2]; FACES.len() * FACE * FACE];
    for triangle in triangles {
        let corners = triangle.corners.map(|c| c - eye);
        let [a, b, c] = corners;
        let undrawn = triangle.one_sided && (b - a).cross(c - a).dot(a) >= 0.0;
        for (f, &axes) in FACES.iter().enumerate() {
            let Some([c0, c1, r0, r1]) = covered(corners, axes) else {
                continue;
            };
            for row in r0..r1 {
                for column in c0..c1 {
                    if let Some(t) = hit(ray(axes, column, row), corners) {
                        let seen =
                            &mut view[(f * FACE + row) * FACE + column][usize::from(undrawn)];
                        if t < seen.0 {
                            *seen = (t, Some(triangle.prim));
                        }
                    }
                }
            }
        }
    }
    view
}

/// Eyes at each crew seat, leaning forward, and standing along the cabin.
fn viewpoints() -> Vec<(&'static str, Vec3)> {
    vec![
        ("captain", station_to_m(237.0, -24.0, 184.0)),
        ("captain leaning forward", station_to_m(222.0, -20.0, 180.0)),
        ("copilot", station_to_m(237.0, 24.0, 184.0)),
        ("engineer", station_to_m(252.0, 0.0, 178.5)),
        ("flight deck door", station_to_m(285.0, 0.0, 186.0)),
        ("forward cabin", station_to_m(330.0, 0.0, 184.0)),
        ("mid cabin", station_to_m(520.0, 0.0, 184.0)),
        ("dropsonde station", station_to_m(700.0, 0.0, 184.0)),
        ("entry door", station_to_m(843.0, 0.0, 184.0)),
        ("aft cabin", station_to_m(910.0, 0.0, 184.0)),
    ]
}

/// Counts the rays from `eye` that reach the outer skin or the sky, by where they end.
fn leaks_from(
    name: &str,
    eye: Vec3,
    triangles: &[Triangle],
    prims: &[Wp3dMeshPrim],
) -> BTreeMap<String, usize> {
    let mut leaks = BTreeMap::new();
    let path = |prim: Option<usize>| prim.map_or("sky", |p| prims[p].prim_path.as_str());
    for (i, &[(t, prim), (back_t, back)]) in look_around(eye, triangles).iter().enumerate() {
        let skin = ["/Wp3d/Fuselage/UpperWhite", "/Wp3d/Fuselage/LowerGrey"];
        if prim.is_some() && !skin.contains(&path(prim)) {
            continue;
        }
        let axes = FACES[i / (FACE * FACE)];
        let dir = ray(axes, i % FACE, (i / FACE) % FACE);
        let p = eye + dir * if t.is_finite() { t } else { back_t.min(9.0) };
        let key = format!(
            "{name}: {} through {} FS {:.0} BL {:.0} WL {:.0}",
            path(prim),
            path(back),
            (y_to_fs(p.y) / 8.0).round() * 8.0,
            (x_to_bl(p.x) / 12.0).round() * 12.0,
            (z_to_wl(p.z) / 8.0).round() * 8.0,
        );
        *leaks.entry(key).or_default() += 1;
    }
    leaks
}

#[test]
fn the_lining_hides_the_outer_skin_from_every_seat() {
    let prims = wp3d_mesh_prims();
    let mut triangles = Vec::new();
    for (index, prim) in prims.iter().enumerate() {
        // The app hides the pilot figure from anyone sitting inside it.
        if prim.role == Wp3dPartRole::PilotFigure {
            continue;
        }
        let place = |i: u32| {
            let p = prim.vertices[i as usize].position;
            prim.rest_to_aircraft
                .transform_point3(DVec3::from(p.map(f64::from)))
                .as_vec3()
        };
        for ids in prim.indices.as_chunks::<3>().0 {
            triangles.push(Triangle {
                corners: [place(ids[0]), place(ids[1]), place(ids[2])],
                prim: index,
                one_sided: !prim.double_sided && prim.role != Wp3dPartRole::CabinGlass,
            });
        }
    }
    // Only the hull itself can hide or show anything here.
    let hull = |c: &Vec3| x_to_bl(c.x).abs() < 80.0 && (150.0..1240.0).contains(&y_to_fs(c.y));
    triangles.retain(|t: &Triangle| t.corners.iter().any(hull));
    let (triangles, prims) = (&triangles, &prims);
    let leaks: BTreeMap<String, usize> = std::thread::scope(|scope| {
        let looks: Vec<_> = viewpoints()
            .into_iter()
            .map(|(name, eye)| scope.spawn(move || leaks_from(name, eye, triangles, prims)))
            .collect();
        looks.into_iter().flat_map(|l| l.join().unwrap()).collect()
    });
    let total: usize = leaks.values().sum();
    let mut worst: Vec<_> = leaks.into_iter().collect();
    worst.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    worst.truncate(60);
    // Of 553,000 rays, a few graze the hairline between a window's rim and its reveal.
    assert!(total <= 12, "{total} rays see past the lining: {worst:#?}");
}
